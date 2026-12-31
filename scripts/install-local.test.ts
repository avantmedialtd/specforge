import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  APP_NAME,
  buildEnvironment,
  buildInfoPlist,
  buildTauriConfig,
  checkoutRefusals,
  type CheckoutState,
  chooseIdentity,
  diskRefusals,
  expiryWarning,
  isCurrent,
  latestFinalVersion,
  launchEnvironment,
  parseIdentities,
  parseOptions,
  parseProcesses,
  parseWebSettings,
  planStop,
  shortCommit,
  signatureProblems,
  splitPem,
  type StopPlan,
  swapApp,
  TEAM,
  wouldStopItself,
} from "./install-local.ts";

const MAIN = "/repo";
const WORKTREE = "/repo/.claude/worktrees/a";
const INSTALLED = "/Applications/SpecForge.app/Contents/MacOS/specforge";
const SHA_A = "A".repeat(40);
const SHA_B = "B".repeat(40);
const SHA_C = "C".repeat(40);

describe("parseOptions", () => {
  test("no argument installs", () => {
    expect(parseOptions([])).toEqual({ print: false, buildOnly: false, force: false });
  });

  test("reads every option", () => {
    expect(parseOptions(["--print", "--build-only", "--force"])).toEqual({
      print: true,
      buildOnly: true,
      force: true,
    });
    expect(parseOptions(["--dry-run"]).print).toBe(true);
  });

  test("a misspelt option is refused rather than installing", () => {
    expect(() => parseOptions(["--pritn"])).toThrow("--pritn");
  });
});

describe("checkoutRefusals", () => {
  const shipped: CheckoutState = {
    thisPath: MAIN,
    mainPath: MAIN,
    branch: "master",
    dirty: false,
    head: "abc",
    originHead: "abc",
  };

  test("a clean, pushed master in the main checkout may be installed", () => {
    expect(checkoutRefusals(shipped)).toEqual([]);
  });

  test.each([
    [{ thisPath: WORKTREE }, MAIN],
    [{ branch: "topic" }, "on topic"],
    [{ branch: "" }, "detached HEAD"],
    [{ dirty: true }, "uncommitted"],
    [{ originHead: "def" }, "origin/master (def)"],
  ])("%o is refused by name", (change, reason) => {
    const refusals = checkoutRefusals({ ...shipped, ...change });
    expect(refusals).toHaveLength(1);
    expect(refusals[0]).toContain(reason);
  });
});

test("a shortened commit still says it is dirty", () => {
  const commit = "f70d5cbcdc13d1ca3637cde7e27efdeb1aaa577a";
  expect(shortCommit(commit)).toBe("f70d5cbcd");
  expect(shortCommit(`${commit}-dirty`)).toBe("f70d5cbcd-dirty");
});

describe("diskRefusals", () => {
  test("a first build needs more room than a later one", () => {
    expect(diskRefusals(3e9, true)).toEqual([]);
    expect(diskRefusals(3e9, false)[0]).toContain("3.0 GB");
    expect(diskRefusals(1e9, true)).toHaveLength(1);
  });
});

describe("signing identity", () => {
  const expires = new Date("2027-01-30T00:00:00Z");
  const identities = parseIdentities(
    `  1) ${SHA_A} "Apple Development: Someone (AAAAAAAAAA)"\n` +
      `  2) ${SHA_B} "Apple Development: someone@example.com (BBBBBBBBBB)"\n` +
      "     2 valid identities found\n",
  );

  test("reads the valid identities", () => {
    expect([...identities.keys()]).toEqual([SHA_A, SHA_B]);
    expect(identities.get(SHA_A)).toBe("Apple Development: Someone (AAAAAAAAAA)");
  });

  test("picks by team, and ignores the team's expired certificate", () => {
    const chosen = chooseIdentity(identities, [
      { sha1: SHA_C, team: TEAM, expires: new Date(0) },
      { sha1: SHA_B, team: "OTHERTEAM1", expires },
      { sha1: SHA_A, team: TEAM, expires },
    ]);
    expect(chosen.sha1).toBe(SHA_A);
    expect(chosen.expires).toBe(expires);
  });

  test("a certificate held by two keychains is one identity", () => {
    const held = { sha1: SHA_A, team: TEAM, expires };
    expect(chooseIdentity(identities, [held, held]).sha1).toBe(SHA_A);
  });

  test("none for the team says which certificate is needed", () => {
    const certificates = [{ sha1: SHA_B, team: "OTHERTEAM1", expires }];
    expect(() => chooseIdentity(identities, certificates)).toThrow(
      `Apple Development certificate for team ${TEAM}`,
    );
  });

  test("another kind of certificate of the team does not count", () => {
    const developerId = new Map([[SHA_A, `Developer ID Application: Someone (${TEAM})`]]);
    expect(() => chooseIdentity(developerId, [{ sha1: SHA_A, team: TEAM, expires }])).toThrow(
      "no valid",
    );
  });

  test("two for the team is ambiguous", () => {
    const certificates = [SHA_A, SHA_B].map((sha1) => ({ sha1, team: TEAM, expires }));
    expect(() => chooseIdentity(identities, certificates)).toThrow("more than one");
  });

  test("splits a PEM bundle", () => {
    const pem = "-----BEGIN CERTIFICATE-----\nAA\n-----END CERTIFICATE-----";
    expect(splitPem(`${pem}\n${pem}\n`)).toEqual([pem, pem]);
    expect(splitPem("")).toEqual([]);
  });

  test("warns only within 30 days of expiry", () => {
    expect(expiryWarning(expires, new Date("2026-12-31T00:00:00Z"))).toBeNull();
    expect(expiryWarning(expires, new Date("2027-01-01T00:00:00Z"))).toContain(
      "in 29 days, on 2027-01-30",
    );
  });
});

describe("signatureProblems", () => {
  const signed = [
    "Identifier=com.avantmedia.specforge",
    "CodeDirectory v=20500 size=1 flags=0x10000(runtime) hashes=1+7 location=embedded",
    "Authority=Apple Development: Someone (AAAAAAAAAA)",
    "Authority=Apple Root CA",
    `TeamIdentifier=${TEAM}`,
  ].join("\n");

  test("a hardened build signed by the team verifies", () => {
    expect(signatureProblems(signed)).toEqual([]);
  });

  test.each([
    ["com.avantmedia.specforge", "com.example", "identifier"],
    [TEAM, "OTHERTEAM1", "team"],
    ["Apple Development:", "Developer ID Application:", "Apple Development"],
    ["0x10000(runtime)", "0x0(none)", "hardened runtime"],
  ])("%s -> %s is a problem", (from, to, problem) => {
    const problems = signatureProblems(signed.replace(from, to));
    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain(problem);
  });

  test("an unsigned app fails every check", () => {
    expect(signatureProblems("app: code object is not signed at all")).toHaveLength(4);
  });
});

describe("isCurrent", () => {
  test("nothing changed", () => {
    expect(isCurrent([])).toBe(true);
  });

  test("changes outside the app", () => {
    expect(
      isCurrent([
        "site/pages/index/+Page.tsx",
        "openspec/specs/web-ui/spec.md",
        ".github/workflows/ci.yml",
        "README.md",
        "crates/CLAUDE.md",
        "crates/specforge-tui/src/main.rs",
        "crates/openspec-core/tests/parser.rs",
        "src/api.test.ts",
        "src/components/A.stories.tsx",
        "scripts/worktree-slot.ts",
      ]),
    ).toBe(true);
  });

  test.each([
    "src/App.tsx",
    "crates/specforge-web/src/lib.rs",
    "crates/openspec-core/src/notes.md",
    "Cargo.lock",
    "package.json",
    "scripts/install-local.ts",
    "something-new/file",
  ])("%s means a build", (path) => {
    expect(isCurrent(["README.md", path])).toBe(false);
  });

  test("an unknown installed commit means a build", () => {
    expect(isCurrent(null)).toBe(false);
  });
});

describe("build inputs", () => {
  test("the version is the highest final tag", () => {
    expect(latestFinalVersion(["v0.9.1", "v0.30.1", "v0.31.0-rc.1", "v0.30.0", "nightly"])).toBe(
      "0.30.1",
    );
    expect(latestFinalVersion(["v1.0.0-rc.1", ""])).toBeNull();
  });

  test("the config carries the version and the Info.plist", () => {
    expect(JSON.parse(buildTauriConfig("0.30.1", "/tmp/Info.plist"))).toEqual({
      version: "0.30.1",
      bundle: { macOS: { infoPlist: "/tmp/Info.plist" } },
    });
    expect(buildInfoPlist("abc123")).toContain(
      "<key>SpecForgeCommit</key>\n  <string>abc123</string>",
    );
  });

  test("no inherited Apple credential or cargo target survives", () => {
    expect(
      buildEnvironment(
        {
          PATH: "/bin",
          APPLE_ID: "someone@example.com",
          APPLE_API_KEY: "key",
          APPLE_SIGNING_IDENTITY: "-",
          CARGO_TARGET_DIR: "/elsewhere",
        },
        SHA_A,
      ),
    ).toEqual({ PATH: "/bin", APPLE_SIGNING_IDENTITY: SHA_A });
  });
});

describe("planStop", () => {
  const processes = parseProcesses(`
    1     0 /sbin/launchd
   10     1 -zsh
   11    10 bun run tauri dev
   12    11 node ${MAIN}/node_modules/.bin/tauri dev
   13    12 bun run dev
   14    13 node ${MAIN}/node_modules/.bin/vite
   15    12 ${MAIN}/target/debug/specforge
   20    10 node ${WORKTREE}/node_modules/.bin/tauri dev --config {}
   21    20 node ${WORKTREE}/node_modules/.bin/vite
   22    20 ${WORKTREE}/target/debug/specforge
   30     1 ${INSTALLED}
   40     1 node /other/node_modules/.bin/vite
   41     1 ${MAIN}/target/debug/specforge-serve
   42     1 vim ${MAIN}/target/debug/specforge
   50    15 bun scripts/install-local.ts
  `);
  const pids = (plan: StopPlan) =>
    Object.fromEntries(
      Object.entries(plan).map(([kind, found]: [string, { pid: number }[]]) => [
        kind,
        found.map((process) => process.pid),
      ]),
    );
  // Tauri moves into its crate; pid 12 is the main checkout's.
  const cwd = (pid: number) => `${pid === 12 ? MAIN : WORKTREE}/crates/specforge`;
  const plan = planStop(processes.filter(({ pid }) => pid !== 50), MAIN, INSTALLED, cwd);

  test("takes the installed app and the main checkout's dev tree, and nothing else", () => {
    expect(pids(plan)).toEqual({ installed: [30], dev: [15], watchers: [12], helpers: [13, 14] });
  });

  test("a tauri dev whose app is not running is still found", () => {
    const withoutApp = processes.filter(({ pid }) => pid !== 15 && pid !== 50);
    expect(pids(planStop(withoutApp, MAIN, INSTALLED, cwd))).toEqual({
      installed: [30],
      dev: [],
      watchers: [12],
      helpers: [13, 14],
    });
  });

  // Without node_modules of its own, a worktree runs the main checkout's tauri.
  const borrowed = parseProcesses(`
   60     1 node ${MAIN}/node_modules/.bin/tauri dev --config {}
   61    60 node ${MAIN}/node_modules/.bin/vite
   62    60 ${WORKTREE}/target/debug/specforge
  `);
  const nothing = { installed: [], dev: [], watchers: [], helpers: [] };

  test("leaves a worktree's tauri dev that runs from the main checkout's node_modules", () => {
    const withoutApp = borrowed.filter(({ pid }) => pid !== 62);
    expect(planStop(borrowed, MAIN, INSTALLED, cwd)).toEqual(nothing);
    expect(planStop(withoutApp, MAIN, INSTALLED, cwd)).toEqual(nothing);
    expect(planStop(withoutApp, MAIN, INSTALLED, () => null)).toEqual(nothing);
  });

  test("never takes a tauri dev that runs another checkout's app", () => {
    expect(planStop(borrowed, MAIN, INSTALLED, () => MAIN)).toEqual(nothing);
  });

  test("a command line that only mentions tauri dev is not one", () => {
    const mentions = parseProcesses(`
   70     1 /bin/zsh -c node ${MAIN}/node_modules/.bin/tauri dev
   71     1 claude -p run ${MAIN}/node_modules/.bin/tauri dev
   72    71 ${MAIN}/target/debug/specforge
   73    71 vim notes
    `);
    expect(pids(planStop(mentions, MAIN, INSTALLED, () => MAIN))).toEqual({
      installed: [],
      dev: [72],
      watchers: [],
      helpers: [],
    });
  });

  test("nothing running leaves nothing to stop", () => {
    expect(planStop([], MAIN, INSTALLED, cwd)).toEqual({
      installed: [],
      dev: [],
      watchers: [],
      helpers: [],
    });
  });

  test("refuses to stop a process it runs under", () => {
    expect(wouldStopItself(plan, processes, 50)).toBe(true);
    expect(wouldStopItself(plan, processes, 22)).toBe(false);
  });
});

describe("launchEnvironment", () => {
  test("keeps the user's basics and none of the shell's variables", () => {
    expect(
      launchEnvironment({
        HOME: "/Users/someone",
        LANG: "en_GB.UTF-8",
        PATH: "/opt/homebrew/bin",
        GH_TOKEN: "secret",
      }),
    ).toEqual({
      HOME: "/Users/someone",
      LANG: "en_GB.UTF-8",
      PATH: "/usr/bin:/bin:/usr/sbin:/sbin",
    });
  });
});

describe("parseWebSettings", () => {
  test("reads the web UI's settings", () => {
    expect(parseWebSettings('{"web":{"enabled":true,"port":4400}}')).toEqual({
      enabled: true,
      port: 4400,
    });
  });

  test.each(["", "{}", "null", '{"web":{}}'])("%p means off, on the default port", (settings) => {
    expect(parseWebSettings(settings)).toEqual({ enabled: false, port: 4317 });
  });
});

describe("swapApp", () => {
  let dir: string;
  let applicationsDir: string;
  let builtApp: string;

  const write = (app: string, version: string) => {
    mkdirSync(app, { recursive: true });
    writeFileSync(join(app, "version"), version);
  };
  const installed = () => readFileSync(join(applicationsDir, APP_NAME, "version"), "utf8");

  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), "install-local-test-"));
    applicationsDir = join(dir, "Applications");
    builtApp = join(dir, "built", APP_NAME);
    mkdirSync(applicationsDir);
    write(builtApp, "new");
  });
  afterEach(() => { rmSync(dir, { recursive: true, force: true }); });

  test("replaces the app and leaves no copy behind", () => {
    write(join(applicationsDir, APP_NAME), "old");
    const verified: string[] = [];
    swapApp({
      builtApp,
      applicationsDir,
      verify: (app) => {
        verified.push(app);
        return [];
      },
    });
    expect(installed()).toBe("new");
    expect(verified).toEqual([join(applicationsDir, APP_NAME)]);
    expect(readdirSync(applicationsDir)).toEqual([APP_NAME]);
  });

  test("installs where there was no app", () => {
    swapApp({ builtApp, applicationsDir, verify: () => [] });
    expect(installed()).toBe("new");
  });

  test("restores the previous app when the new one does not verify in place", () => {
    write(join(applicationsDir, APP_NAME), "old");
    expect(() => swapApp({ builtApp, applicationsDir, verify: () => ["wrong team"] })).toThrow(
      "wrong team",
    );
    expect(installed()).toBe("old");
    expect(readdirSync(applicationsDir)).toEqual([APP_NAME]);
  });

  test("restores the previous app when the new one cannot be moved", () => {
    write(join(applicationsDir, APP_NAME), "old");
    rmSync(builtApp, { recursive: true });
    expect(() => swapApp({ builtApp, applicationsDir, verify: () => [] })).toThrow("ENOENT");
    expect(installed()).toBe("old");
  });

  test("a failed first install leaves nothing behind", () => {
    expect(() => swapApp({ builtApp, applicationsDir, verify: () => ["bad"] })).toThrow("bad");
    expect(existsSync(join(applicationsDir, APP_NAME))).toBe(false);
  });

  test("an interrupted swap's copy is what a later failure restores", () => {
    write(join(applicationsDir, `.${APP_NAME}.previous`), "old");
    expect(() => swapApp({ builtApp, applicationsDir, verify: () => ["bad"] })).toThrow("bad");
    expect(installed()).toBe("old");
  });
});
