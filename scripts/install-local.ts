#!/usr/bin/env bun
/**
 * install-local — build, sign and install a release SpecForge on this Mac.
 *
 * Builds the main checkout's `master` in release mode, signs it with the
 * team's Apple Development certificate, replaces /Applications/SpecForge.app
 * and starts it again if SpecForge was running. The signature is what lets
 * macOS treat successive builds as one program, so keychain approvals last.
 *
 * Everything slow or fallible happens while the old app still runs. The old
 * copy is kept until the new one verifies in place, and comes back if it does
 * not.
 *
 * Like worktree-slot.ts, the version, the commit and the identity reach Tauri
 * through an inline `--config` and the environment, so no tracked file changes.
 *
 * Usage:
 *   bun run install:local [--print] [--build-only] [--force]
 *
 *   --print       report the plan, then exit without changing anything
 *                 (also accepts --dry-run).
 *   --build-only  build, sign and verify in any checkout; install nothing.
 *   --force       build even when the installed app is already current.
 */
import { execFileSync, spawnSync } from "node:child_process";
import { X509Certificate } from "node:crypto";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  statfsSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { get } from "node:http";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

export const TEAM = "9GZEWFDWZ3";
export const APP_NAME = "SpecForge.app";
export const APP_IDENTIFIER = "com.avantmedia.specforge";
export const COMMIT_KEY = "SpecForgeCommit";
export const DEFAULT_WEB_PORT = 4317;
const DEFAULT_BRANCH = "master";
const APPLICATIONS = "/Applications";
const EXPIRY_WARNING_DAYS = 30;
const DAY_MS = 24 * 60 * 60 * 1000;
const GB = 1_000_000_000;

// ---------------------------------------------------------------------------
// Options and preflight
// ---------------------------------------------------------------------------

export interface Options {
  print: boolean;
  buildOnly: boolean;
  force: boolean;
}

/** An unknown argument is an error: a misspelt `--print` must not install. */
export function parseOptions(args: string[]): Options {
  const options: Options = { print: false, buildOnly: false, force: false };
  for (const arg of args) {
    if (arg === "--print" || arg === "--dry-run") { options.print = true; }
    else if (arg === "--build-only") { options.buildOnly = true; }
    else if (arg === "--force") { options.force = true; }
    else { throw new Error(`unknown option ${arg}`); }
  }
  return options;
}

export interface CheckoutState {
  thisPath: string;
  mainPath: string;
  branch: string;
  dirty: boolean;
  head: string;
  originHead: string;
}

/** Every reason this checkout may not be installed; empty when it may. */
export function checkoutRefusals(state: CheckoutState): string[] {
  const refusals: string[] = [];
  if (state.thisPath !== state.mainPath) {
    refusals.push(`this is a linked worktree; run it from the main checkout, ${state.mainPath}`);
  }
  if (state.branch !== DEFAULT_BRANCH) {
    refusals.push(`the checkout is on ${state.branch || "a detached HEAD"}, not ${DEFAULT_BRANCH}`);
  }
  if (state.dirty) {
    refusals.push("the checkout has uncommitted changes");
  }
  if (state.head !== state.originHead) {
    refusals.push(
      `HEAD (${shortCommit(state.head)}) is not origin/${DEFAULT_BRANCH} (${shortCommit(state.originHead)})`,
    );
  }
  return refusals;
}

/**
 * A first release build compiles every dependency, so it needs more room. It
 * left 1.4 GB in target/release when measured; the rest is margin.
 */
export function diskRefusals(freeBytes: number, builtBefore: boolean): string[] {
  const needed = builtBefore ? 2 * GB : 4 * GB;
  if (freeBytes >= needed) { return []; }
  return [`${(freeBytes / GB).toFixed(1)} GB of disk is free; the build needs ${needed / GB} GB`];
}

/** Shortens the hash and keeps a `-dirty` suffix. */
export function shortCommit(commit: string): string {
  return commit.replace(/^([0-9a-f]{9})[0-9a-f]+/, "$1");
}

// ---------------------------------------------------------------------------
// Signing identity
// ---------------------------------------------------------------------------

export interface Certificate {
  sha1: string;
  team: string;
  expires: Date;
}

export interface Identity {
  sha1: string;
  name: string;
  expires: Date;
}

/** `sha1 -> name` from `security find-identity -v`, which lists only valid ones. */
export function parseIdentities(output: string): Map<string, string> {
  const identities = new Map<string, string>();
  for (const [, sha1, name] of output.matchAll(/^\s*\d+\)\s+([0-9A-F]{40})\s+"(.*)"/gm)) {
    identities.set(sha1, name);
  }
  return identities;
}

/** Split `security find-certificate -a -p` output into its certificates. */
export function splitPem(output: string): string[] {
  return output.match(/-----BEGIN CERTIFICATE-----[\s\S]*?-----END CERTIFICATE-----/g) ?? [];
}

/**
 * The team's one valid Apple Development identity. Certificates are matched by
 * SHA-1 because an expired one keeps the name of its replacement, and the code
 * in a certificate's name is not the team.
 */
export function chooseIdentity(
  identities: Map<string, string>,
  certificates: Certificate[],
): Identity {
  const chosen = new Map<string, Identity>();
  for (const { sha1, team, expires } of certificates) {
    const name = identities.get(sha1);
    if (team === TEAM && name?.startsWith("Apple Development:")) {
      chosen.set(sha1, { sha1, name, expires });
    }
  }
  const found = [...chosen.values()];
  if (found.length === 0) {
    throw new Error(
      `the keychain holds no valid Apple Development certificate for team ${TEAM}; ` +
        "create or renew it in Xcode, Settings, Accounts, Manage Certificates",
    );
  }
  if (found.length > 1) {
    const list = found.map((identity) => `${identity.name} ${identity.sha1}`).join(", ");
    throw new Error(`the keychain holds more than one valid certificate for team ${TEAM}: ${list}`);
  }
  return found[0];
}

export function expiryWarning(expires: Date, now: Date): string | null {
  const days = Math.floor((expires.getTime() - now.getTime()) / DAY_MS);
  if (days >= EXPIRY_WARNING_DAYS) { return null; }
  return `the signing certificate expires in ${days} days, on ${expires.toISOString().slice(0, 10)}`;
}

/** What is wrong with a signature, from the output of `codesign -dvv`. */
export function signatureProblems(output: string): string[] {
  const field = (name: string) => new RegExp(`^${name}=(.*)$`, "m").exec(output)?.[1];
  const problems: string[] = [];
  if (field("Identifier") !== APP_IDENTIFIER) {
    problems.push(`its identifier is ${field("Identifier") ?? "missing"}, not ${APP_IDENTIFIER}`);
  }
  if (field("TeamIdentifier") !== TEAM) {
    problems.push(`its team is ${field("TeamIdentifier") ?? "missing"}, not ${TEAM}`);
  }
  if (!field("Authority")?.startsWith("Apple Development:")) {
    problems.push("it is not signed with an Apple Development certificate");
  }
  if (!/^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*\bruntime\b/m.test(output)) {
    problems.push("it does not use the hardened runtime");
  }
  return problems;
}

// ---------------------------------------------------------------------------
// Skip decision
// ---------------------------------------------------------------------------

/** Paths known not to reach the app. Anything not listed here means a build. */
const OUTSIDE_THE_APP = [
  /^(openspec|site|docs|releases|npm|\.github|\.agents|\.claude|\.storybook)\//,
  /^crates\/specforge-tui\//,
  /^crates\/[^/]+\/tests\//,
  /^src\/.*\.(test|stories)\.tsx?$/,
  /^scripts\/(?!install-local\.ts$)/,
  /^[^/]+\.md$/,
  /(^|\/)CLAUDE\.md$/,
  /^(LICENSE|\.gitignore|\.oxlintrc\.json|\.cargo\/mutants\.toml)$/,
];

/**
 * Whether the installed app already holds everything in this checkout.
 * `changedPaths` is null when the installed commit is unknown.
 */
export function isCurrent(changedPaths: string[] | null): boolean {
  return changedPaths !== null &&
    changedPaths.every((path) => OUTSIDE_THE_APP.some((pattern) => pattern.test(path)));
}

// ---------------------------------------------------------------------------
// Build
// ---------------------------------------------------------------------------

/** The highest `vX.Y.Z` among `tags`, without its `v`. Prereleases don't count. */
export function latestFinalVersion(tags: string[]): string | null {
  const versions = tags
    .filter((tag) => /^v\d+\.\d+\.\d+$/.test(tag))
    .map((tag) => tag.slice(1).split(".").map(Number))
    .sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]);
  return versions.at(-1)?.join(".") ?? null;
}

/** Merged by Tauri into the app's Info.plist, so the signature covers it. */
export function buildInfoPlist(commit: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>${COMMIT_KEY}</key>
  <string>${commit}</string>
</dict>
</plist>
`;
}

/** The inline Tauri `--config` override: the version and the extra Info.plist. */
export function buildTauriConfig(version: string, infoPlist: string): string {
  return JSON.stringify({ version, bundle: { macOS: { infoPlist } } });
}

/**
 * The caller's environment with the signer set. Every other APPLE_* variable
 * goes: notarization credentials would make Tauri submit the build to Apple.
 * So do the cargo variables that would put the app somewhere else.
 */
export function buildEnvironment(env: NodeJS.ProcessEnv, sha1: string): NodeJS.ProcessEnv {
  const kept = Object.entries(env).filter(
    ([name]) =>
      !name.startsWith("APPLE_") &&
      !["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_BUILD_TARGET"].includes(name),
  );
  return { ...Object.fromEntries(kept), APPLE_SIGNING_IDENTITY: sha1 };
}

// ---------------------------------------------------------------------------
// Processes
// ---------------------------------------------------------------------------

export interface Process {
  pid: number;
  ppid: number;
  command: string;
}

/** Parse `ps -axo pid=,ppid=,command=`. */
export function parseProcesses(output: string): Process[] {
  return [...output.matchAll(/^\s*(\d+)\s+(\d+)\s+(.*)$/gm)].map(([, pid, ppid, command]) => ({
    pid: Number(pid),
    ppid: Number(ppid),
    command,
  }));
}

export function isRunning(process: Process, executable: string): boolean {
  return process.command === executable || process.command.startsWith(`${executable} `);
}

/** The processes above `pid`, nearest first. */
export function ancestors(processes: Process[], pid: number): Process[] {
  const byPid = new Map(processes.map((process) => [process.pid, process]));
  const found: Process[] = [];
  let next = byPid.get(byPid.get(pid)?.ppid ?? 0);
  while (next && !found.includes(next)) {
    found.push(next);
    next = byPid.get(next.ppid);
  }
  return found;
}

export interface StopPlan {
  /** The installed app. */
  installed: Process[];
  /** The main checkout's debug app. */
  dev: Process[];
  /** The `tauri dev` that rebuilds and restarts the debug app. */
  watchers: Process[];
  /** What `tauri dev` started besides the app: vite, or a compile under way. */
  helpers: Process[];
}

/**
 * Pick out what an install replaces, by exact executable path. An app from
 * another worktree, and another project's vite, never match.
 */
export function planStop(
  processes: Process[],
  mainPath: string,
  installedExecutable: string,
  workingDirectory: (pid: number) => string | null,
): StopPlan {
  const installed = processes.filter((process) => isRunning(process, installedExecutable));
  const dev = processes.filter((process) =>
    isRunning(process, `${mainPath}/target/debug/specforge`)
  );
  // Tauri itself, not a wrapper or a command line that mentions it.
  const isTauriDev = ({ command }: Process) =>
    /^(\S*\/)?((node|bun) \S*\/tauri(\.js)?|cargo-tauri( tauri)?) dev(\s|$)/.test(command);
  const below = (watcher: Process) =>
    processes.filter((process) => ancestors(processes, process.pid).includes(watcher));
  const isOtherDevApp = (process: Process) =>
    /^\/.*\/target\/debug\/specforge(\s|$)/.test(process.command) && !dev.includes(process);

  // The working directory finds a `tauri dev` whose app is not running, after a
  // failed build. The path of its launcher would not do: a worktree without
  // node_modules runs the main checkout's. Tauri moves into its crate.
  const homes = [mainPath, `${mainPath}/crates/specforge`];
  const found = new Set(
    processes.filter(
      (process) => isTauriDev(process) && homes.includes(workingDirectory(process.pid) ?? ""),
    ),
  );
  for (const app of dev) {
    const above = ancestors(processes, app.pid).find(isTauriDev);
    if (above) { found.add(above); }
  }
  // Whatever the checks above say, never one that runs another checkout's app.
  const watchers = [...found].filter((watcher) => !below(watcher).some(isOtherDevApp));
  const helpers = processes.filter(
    (process) =>
      !dev.includes(process) &&
      !watchers.includes(process) &&
      ancestors(processes, process.pid).some((above) => watchers.includes(above)),
  );
  return { installed, dev, watchers, helpers };
}

/** Whether carrying out `plan` would stop a process `pid` runs under. */
export function wouldStopItself(plan: StopPlan, processes: Process[], pid: number): boolean {
  const own = new Set([pid, ...ancestors(processes, pid).map((process) => process.pid)]);
  return Object.values(plan).flat().some((process: Process) => own.has(process.pid));
}

// ---------------------------------------------------------------------------
// Launch
// ---------------------------------------------------------------------------

/**
 * What an app started from the Dock would see. `open` hands its own
 * environment to the app, so the caller's must not reach it.
 */
export function launchEnvironment(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const kept: NodeJS.ProcessEnv = { PATH: "/usr/bin:/bin:/usr/sbin:/sbin" };
  for (const name of ["HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG"]) {
    if (env[name]) { kept[name] = env[name]; }
  }
  return kept;
}

export interface WebSettings {
  enabled: boolean;
  port: number;
}

/** The web UI's part of settings.json, defaulted as `WebServerConfig` does. */
export function parseWebSettings(settings: string): WebSettings {
  let web: { enabled?: unknown; port?: unknown } | undefined;
  try {
    web = (JSON.parse(settings) as { web?: typeof web } | null)?.web;
  } catch {
    // The app falls back to its defaults on a broken file, and so does this.
  }
  return {
    enabled: web?.enabled === true,
    port: typeof web?.port === "number" ? web.port : DEFAULT_WEB_PORT,
  };
}

// ---------------------------------------------------------------------------
// Swap
// ---------------------------------------------------------------------------

/**
 * Move `builtApp` into `applicationsDir`, keeping the app it replaces until
 * `verify` finds no problem with the new one in place. On any failure the
 * previous app is put back and this throws. The previous copy sits beside the
 * app, so every step is a rename on one volume.
 */
export function swapApp(args: {
  builtApp: string;
  applicationsDir: string;
  verify: (app: string) => string[];
}): void {
  const app = join(args.applicationsDir, APP_NAME);
  const previous = join(args.applicationsDir, `.${APP_NAME}.previous`);

  // Left by a run that was cut short: the only copy if the app is missing.
  if (existsSync(previous)) {
    if (existsSync(app)) { rmSync(previous, { recursive: true }); }
    else { renameSync(previous, app); }
  }

  const replacing = existsSync(app);
  if (replacing) { renameSync(app, previous); }
  try {
    renameSync(args.builtApp, app);
    const problems = args.verify(app);
    if (problems.length > 0) {
      throw new Error(`the app did not verify in ${args.applicationsDir}: ${problems.join("; ")}`);
    }
  } catch (err) {
    try {
      rmSync(app, { recursive: true, force: true });
      if (replacing) { renameSync(previous, app); }
    } catch (restoreErr) {
      throw new Error(
        `${(err as Error).message}; restoring failed too (${(restoreErr as Error).message}), ` +
          `the previous app is at ${previous}`,
        { cause: err },
      );
    }
    throw err;
  }
  try {
    rmSync(previous, { recursive: true, force: true });
  } catch {
    // The install stands; the next one clears this copy or says why it can't.
  }
}

// ---------------------------------------------------------------------------
// I/O (the impure shell around the pure core above; the unit tests cover the
// core and the swap, and call no macOS tool).
// ---------------------------------------------------------------------------

function run(command: string, args: string[]): string {
  return execFileSync(command, args, {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  }).trim();
}

function tryRun(command: string, args: string[]): string | null {
  try {
    return run(command, args);
  } catch {
    return null;
  }
}

function git(args: string[]): string {
  return run("git", args);
}

/** Git always lists the main worktree first. */
function mainCheckout(): string {
  const first = git(["worktree", "list", "--porcelain"]).split("\n")[0];
  return first.slice("worktree ".length);
}

/** `--print` changes nothing, so it asks origin instead of fetching. */
function readCheckout(thisPath: string, fetch: boolean): CheckoutState {
  const ref = `refs/heads/${DEFAULT_BRANCH}`;
  if (fetch) { git(["fetch", "--quiet", "origin", DEFAULT_BRANCH]); }
  return {
    thisPath,
    mainPath: mainCheckout(),
    branch: git(["branch", "--show-current"]),
    dirty: git(["status", "--porcelain"]) !== "",
    head: git(["rev-parse", "HEAD"]),
    originHead: fetch
      ? git(["rev-parse", `origin/${DEFAULT_BRANCH}`])
      : git(["ls-remote", "origin", ref]).split("\t")[0],
  };
}

function findIdentity(): Identity {
  const certificates = splitPem(
    tryRun("security", ["find-certificate", "-a", "-c", "Apple Development", "-p"]) ?? "",
  ).map((pem) => {
    const certificate = new X509Certificate(pem);
    return {
      sha1: certificate.fingerprint.replaceAll(":", ""),
      team: /^OU=(.*)$/m.exec(certificate.subject)?.[1] ?? "",
      expires: new Date(certificate.validTo),
    };
  });
  return chooseIdentity(
    parseIdentities(run("security", ["find-identity", "-v", "-p", "codesigning"])),
    certificates,
  );
}

function plistValue(plist: string, key: string): string | null {
  return tryRun("plutil", ["-extract", key, "raw", plist]);
}

/** What is wrong with the app at `app`; empty when it verifies. */
function verifyApp(app: string, commit?: string): string[] {
  const sealed = spawnSync("codesign", ["--verify", "--deep", "--strict", app], {
    encoding: "utf8",
  });
  if (sealed.status !== 0) {
    return [`codesign rejects it: ${sealed.stderr.trim()}`];
  }
  // codesign describes a signature on stderr.
  const problems = signatureProblems(
    spawnSync("codesign", ["-dvv", app], { encoding: "utf8" }).stderr,
  );
  const built = plistValue(join(app, "Contents/Info.plist"), COMMIT_KEY);
  if (commit !== undefined && built !== commit) {
    problems.push(`it was built from ${built ?? "an unknown commit"}, not ${commit}`);
  }
  return problems;
}

function changedSince(commit: string | null): string[] | null {
  if (!commit) { return null; }
  // Without rename detection, so a file moved out of the app still counts.
  const output = tryRun("git", ["diff", "--name-only", "--no-renames", "-z", commit, "HEAD"]);
  return output?.split("\0").filter(Boolean) ?? null;
}

function build(checkout: string, version: string, commit: string, identity: Identity): string {
  const install = spawnSync("bun", ["install", "--frozen-lockfile"], {
    cwd: checkout,
    stdio: "inherit",
  });
  if (install.status !== 0) { throw new Error("bun install failed"); }

  const scratch = mkdtempSync(join(tmpdir(), "specforge-install-"));
  try {
    const infoPlist = join(scratch, "Info.plist");
    writeFileSync(infoPlist, buildInfoPlist(commit));
    // Tauri's own launcher, not `bun tauri`: bun would load a .env file and
    // bring back the variables removed here.
    const result = spawnSync(
      join(checkout, "node_modules/.bin/tauri"),
      [
        "build",
        "--ci",
        "--bundles",
        "app",
        "--config",
        buildTauriConfig(version, infoPlist),
        "--",
        "--locked",
      ],
      {
        cwd: checkout,
        env: buildEnvironment(process.env, identity.sha1),
        stdio: "inherit",
      },
    );
    if (result.error) { throw result.error; }
    if (result.status !== 0) { throw new Error("tauri build failed"); }
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }

  const app = join(checkout, "target/release/bundle/macos", APP_NAME);
  const problems = verifyApp(app, commit);
  if (problems.length > 0) {
    throw new Error(`the built app does not verify: ${problems.join("; ")}`);
  }
  return app;
}

function listProcesses(): Process[] {
  return parseProcesses(run("ps", ["-axww", "-o", "pid=,ppid=,command="]));
}

function workingDirectory(pid: number): string | null {
  const output = tryRun("/usr/sbin/lsof", ["-a", "-d", "cwd", "-p", String(pid), "-Fn"]);
  return /^n(.*)$/m.exec(output ?? "")?.[1] ?? null;
}

async function waitUntil(done: () => boolean, seconds: number): Promise<boolean> {
  const deadline = Date.now() + seconds * 1000;
  while (!done()) {
    if (Date.now() >= deadline) { return false; }
    await sleep(250);
  }
  return true;
}

/** Those of `targets` still alive. The command guards against a reused pid. */
function stillRunning(targets: Process[]): Process[] {
  const now = new Map(listProcesses().map((process) => [process.pid, process.command]));
  return targets.filter((target) => now.get(target.pid) === target.command);
}

function signal(target: Process, name: NodeJS.Signals): void {
  try {
    process.kill(target.pid, name);
  } catch {
    // It exited in the meantime; the wait that follows settles it.
  }
}

/** Quit as the Dock would, by pid: the debug app has no bundle to address. */
function quit(target: Process): void {
  tryRun("osascript", [
    "-l",
    "JavaScript",
    "-e",
    `ObjC.import("AppKit");
     const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(${target.pid});
     if (!app.isNil()) { app.terminate; }`,
  ]);
}

/** Ask, wait 10 s, send SIGTERM, wait 5 s, give up. Never SIGKILL. */
async function stopAll(targets: Process[], ask: (target: Process) => void): Promise<void> {
  const gone = () => stillRunning(targets).length === 0;
  stillRunning(targets).forEach(ask);
  if (await waitUntil(gone, 10)) { return; }
  for (const target of stillRunning(targets)) { signal(target, "SIGTERM"); }
  if (await waitUntil(gone, 5)) { return; }
  const list = stillRunning(targets).map((target) => `${target.pid} ${target.command}`);
  throw new Error(`could not stop ${list.join(", ")}; nothing was replaced`);
}

async function stop(plan: StopPlan): Promise<void> {
  await stopAll([...plan.installed, ...plan.dev], quit);
  // `tauri dev` stops vite and exits when its app does. One with no app needs
  // asking, with the Ctrl-C it handles: SIGTERM could leave vite behind.
  if (plan.dev.length > 0) {
    await waitUntil(() => stillRunning(plan.watchers).length === 0, 10);
  }
  await stopAll(plan.watchers, (target) => signal(target, "SIGINT"));
  await waitUntil(() => stillRunning(plan.helpers).length === 0, 5);
  await stopAll(plan.helpers, (target) => signal(target, "SIGTERM"));
}

/** The pids listening on `port`. */
function listeners(port: number): number[] {
  const output = tryRun("/usr/sbin/lsof", ["-nP", "-t", `-iTCP:${port}`, "-sTCP:LISTEN"]);
  return output?.split("\n").filter(Boolean).map(Number) ?? [];
}

function answers(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const request = get({ host: "127.0.0.1", port, timeout: 2000 }, (response) => {
      response.resume();
      resolve(true);
    });
    request.on("timeout", () => request.destroy());
    request.on("error", () => resolve(false));
    request.on("close", () => resolve(false));
  });
}

function launch(app: string): void {
  execFileSync("/usr/bin/open", ["-n", app], { env: launchEnvironment(process.env) });
}

/** Start the app and report on it. Returns whether it is running. */
async function relaunch(app: string, executable: string, web: WebSettings): Promise<boolean> {
  const own = () => listProcesses().filter((process) => isRunning(process, executable));
  launch(app);
  await waitUntil(() => own().length > 0, 10);
  // One that crashes at startup is briefly there too, so look again at the same process.
  const started = own();
  if (started.length > 0) { await sleep(5000); }
  let answering = false;
  if (web.enabled) {
    const deadline = Date.now() + 30_000;
    while (!answering && stillRunning(started).length > 0 && Date.now() < deadline) {
      await sleep(500);
      const pids = new Set(started.map((process) => process.pid));
      answering = listeners(web.port).some((pid) => pids.has(pid)) && await answers(web.port);
    }
  }
  const running = stillRunning(started).length > 0;
  console.log(`  running: ${running ? "yes" : "no"}`);
  if (web.enabled) {
    console.log(`  web UI on port ${web.port}: ${answering ? "answering" : "not answering"}`);
  }
  if (running && web.enabled && !answering) {
    console.log("  A keychain dialog may be waiting for an answer; the web UI is silent until then.");
  }
  return running;
}

/** Login items are the user's: only say when one starts something else. */
function warnAboutLoginItem(executable: string): void {
  const plist = join(homedir(), "Library/LaunchAgents/SpecForge.plist");
  const program = existsSync(plist) ? plistValue(plist, "ProgramArguments.0") : null;
  if (program && program !== executable) {
    console.warn(
      `! Launch at login starts ${program}, not the installed app. ` +
        "Turn it off and on again in the installed app's Settings.",
    );
  }
}

async function main(): Promise<void> {
  const options = parseOptions(process.argv.slice(2));
  if (process.platform !== "darwin") { throw new Error("this command only runs on macOS"); }

  const thisPath = git(["rev-parse", "--show-toplevel"]);
  const installedApp = join(APPLICATIONS, APP_NAME);
  const executable = join(installedApp, "Contents/MacOS/specforge");
  const installedPlist = join(installedApp, "Contents/Info.plist");

  // Preflight.
  const { bavail, bsize } = statfsSync(thisPath);
  const refusals = diskRefusals(bavail * bsize, existsSync(join(thisPath, "target/release")));
  let head = git(["rev-parse", "HEAD"]);
  const plan = () => planStop(listProcesses(), mainCheckout(), executable, workingDirectory);
  if (options.buildOnly) {
    // A copy of uncommitted work must never pass for the commit it sits on.
    if (git(["status", "--porcelain"]) !== "") { head += "-dirty"; }
  } else {
    refusals.push(...checkoutRefusals(readCheckout(thisPath, !options.print)));
    if (statSync(thisPath).dev !== statSync(APPLICATIONS).dev) {
      refusals.push(`${APPLICATIONS} is on another volume, so the app cannot be swapped in`);
    }
    if (wouldStopItself(plan(), listProcesses(), process.pid)) {
      refusals.push("this command runs under an app it would have to stop");
    }
  }
  let identity: Identity | null = null;
  try {
    identity = findIdentity();
  } catch (err) {
    refusals.push((err as Error).message);
  }
  const version = latestFinalVersion(git(["tag", "--merged", "HEAD"]).split("\n"));
  if (version === null) { refusals.push("no release tag is reachable from HEAD"); }
  if (refusals.length > 0 || identity === null || version === null) {
    throw new Error(`refused\n${refusals.map((refusal) => `  - ${refusal}`).join("\n")}`);
  }

  console.log(`▸ SpecForge install:local — ${version} at ${shortCommit(head)}`);
  console.log(`  signing as ${identity.name}`);
  const warning = expiryWarning(identity.expires, new Date());
  if (warning) { console.warn(`! ${warning}`); }

  // Skip.
  const installedCommit = plistValue(installedPlist, COMMIT_KEY);
  if (!options.buildOnly) {
    warnAboutLoginItem(executable);
    if (
      !options.force && isCurrent(changedSince(installedCommit)) &&
      verifyApp(installedApp).length === 0
    ) {
      console.log(
        `  ${installedApp} is current: nothing in the app changed since ${shortCommit(installedCommit ?? "")}.`,
      );
      return;
    }
  }

  if (options.print) {
    console.log(`  would build ${join(thisPath, "target/release/bundle/macos", APP_NAME)}`);
    if (!options.buildOnly) { printInstallPlan(plan(), installedApp, installedCommit); }
    return;
  }

  // Build and verify, while the old app keeps running.
  const builtApp = build(thisPath, version, head, identity);
  if (options.buildOnly) {
    console.log(`▸ built and verified ${builtApp}`);
    return;
  }
  if (git(["rev-parse", "HEAD"]) !== head || git(["status", "--porcelain"]) !== "") {
    throw new Error("the checkout changed during the build; nothing was replaced");
  }
  await install({ builtApp, installedApp, executable, version, head, plan });
}

function printInstallPlan(plan: StopPlan, app: string, commit: string | null): void {
  const targets = Object.values(plan).flat() as Process[];
  for (const target of targets) {
    console.log(`  would stop ${target.pid} ${target.command}`);
  }
  const version = plistValue(join(app, "Contents/Info.plist"), "CFBundleShortVersionString");
  const from = commit ? ` at ${shortCommit(commit)}` : "";
  console.log(`  would replace ${app} (${version ? version + from : "not installed"})`);
  console.log(
    targets.length > 0 ? "  would start it again" : "  would not start it: SpecForge is not running",
  );
}

/** Stop what runs, swap the new app in, and start it if something was running. */
async function install(args: {
  builtApp: string;
  installedApp: string;
  executable: string;
  version: string;
  head: string;
  plan: () => StopPlan;
}): Promise<void> {
  const { builtApp, installedApp, executable, version, head, plan } = args;
  const stopping = plan();
  if (wouldStopItself(stopping, listProcesses(), process.pid)) {
    throw new Error("this command runs under an app it would have to stop; nothing was replaced");
  }
  const wasRunning = Object.values(stopping).flat().length > 0;
  const settings = join(homedir(), "Library/Application Support", APP_IDENTIFIER, "settings.json");
  const web = parseWebSettings(existsSync(settings) ? readFileSync(settings, "utf8") : "");
  try {
    await stop(stopping);
    if (Object.values(plan()).flat().length > 0) {
      throw new Error("SpecForge started again while it was being stopped; nothing was replaced");
    }
    if (wasRunning && web.enabled && !(await waitUntil(() => listeners(web.port).length === 0, 10))) {
      console.warn(
        `! port ${web.port} is held by process ${listeners(web.port).join(", ")}, ` +
          "so the installed app cannot serve the web UI",
      );
    }
    swapApp({
      builtApp,
      applicationsDir: APPLICATIONS,
      verify: (app) => verifyApp(app, head),
    });
  } catch (err) {
    // Give back the app that was running, if it was the installed one.
    if (stopping.installed.length > 0 && plan().installed.length === 0 && existsSync(executable)) {
      launch(installedApp);
    }
    if (stopping.dev.length > 0) {
      console.error("! The dev app may have stopped; `bun run tauri dev` starts it again.");
    }
    throw err;
  }

  console.log(`▸ installed ${installedApp} — ${version} at ${shortCommit(head)}`);
  if (!wasRunning) {
    console.log("  not started: SpecForge was not running");
  } else if (!(await relaunch(installedApp, executable, web))) {
    throw new Error("the app was installed but did not start");
  }
}

if (import.meta.main) {
  try {
    await main();
  } catch (err) {
    console.error(`install:local: ${(err as Error).message}`);
    process.exit(1);
  }
}
