#!/usr/bin/env bun
/**
 * third-party-notices — write the licence notices of the code SpecForge ships.
 *
 * Every download compiles in code by other people, under licences that ask for
 * their notice to travel with each copy. This writes them all to one committed
 * file, which Settings → About shows and `--licences` prints from the two
 * command-line binaries (`product-identity`: *Third-Party Notices Ship With
 * Every Download*).
 *
 * WHAT IS LISTED
 *   - every crate in the normal dependency tree of the workspace, for each
 *     target a release is built for. Build scripts and procedural macros do not
 *     ship, and cargo resolves what they need for the machine it runs on, so
 *     listing them would also make the file differ between machines;
 *   - every npm package reachable from `dependencies` in package.json;
 *   - the code neither list names, because it arrives inside something else
 *     (`EMBEDDED` below).
 *   For each package: its licence files, in whatever folder, and the notices
 *   that stand only in the header of a source file. Every other copyright line
 *   in its source is listed at the end, so a credit in passing is not lost.
 *   One file serves every download, so it names some code a given download does
 *   not contain. Fonts have a notice of their own, src/assets/fonts/LICENCES.txt.
 *
 * WHAT FAILS IT
 *   - a licence nobody has accepted here (`ACCEPTED`);
 *   - a package that publishes no licence text and has none in scripts/licences;
 *   - a supplied text no package needs any more;
 *   - a package copied into another's JavaScript that nobody has listed
 *     (`INLINED`), found by the paths bundlers leave in comments and source maps;
 *   - a crate carrying native sources or libraries nobody has looked at
 *     (`REVIEWED_NATIVE`): the wrapper's licence says nothing about them.
 *
 * Usage:
 *   bun run licences           rewrite the file, after changing a dependency
 *   bun run licences --check   fail when the committed file is out of date (CI)
 */
import { existsSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const ROOT = dirname(import.meta.dir);
const OUTPUT = join(ROOT, "src/assets/licences/THIRD-PARTY.txt");
const SUPPLIED_DIR = join(import.meta.dir, "licences");

/** The targets release.yml builds. */
const TARGETS = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "x86_64-unknown-linux-musl",
  "aarch64-unknown-linux-musl",
  "x86_64-pc-windows-msvc",
];

/** Licences whose terms these notices meet. MPL-2.0 covers its own files only,
 * and asks that people are told where the source is: each entry links to it. */
const ACCEPTED = new Set([
  "0BSD",
  "Apache-2.0",
  "Apache-2.0 WITH LLVM-exception",
  "BSD-2-Clause",
  "BSD-3-Clause",
  "BSL-1.0",
  "CC0-1.0",
  "CDLA-Permissive-2.0",
  "ISC",
  "MIT",
  "MIT-0",
  "MPL-2.0",
  "Unicode-3.0",
  "Unlicense",
  "Zlib",
]);

/** Licence texts for packages that publish none, copied from their repository. */
const SUPPLIED: Record<string, string> = {
  "@tauri-apps/plugin-autostart": "tauri-plugins.txt",
  "@tauri-apps/plugin-dialog": "tauri-plugins.txt",
  "@tauri-apps/plugin-notification": "tauri-plugins.txt",
  "@tauri-apps/plugin-window-state": "tauri-plugins.txt",
  "alloc-stdlib": "alloc-stdlib.txt",
  block2: "objc2.txt",
  dispatch2: "objc2.txt",
  dlopen2: "dlopen2.txt",
  fastdom: "fastdom.txt",
  "libappindicator-sys": "libappindicator-sys.txt",
  "mac-notification-sys": "mac-notification-sys.txt",
  objc2: "objc2.txt",
  "objc2-app-kit": "objc2.txt",
  "objc2-core-foundation": "objc2.txt",
  "objc2-core-graphics": "objc2.txt",
  "objc2-core-video": "objc2.txt",
  "objc2-encode": "objc2.txt",
  "objc2-exception-helper": "objc2.txt",
  "objc2-foundation": "objc2.txt",
  "objc2-quartz-core": "objc2.txt",
  "objc2-security": "objc2.txt",
  "objc2-service-management": "objc2.txt",
  "objc2-uniform-type-identifiers": "objc2.txt",
  "objc2-web-kit": "objc2.txt",
  "rehype-katex": "remark-math.txt",
  "remark-math": "remark-math.txt",
  strictdom: "strictdom.txt",
  "webview2-com": "webview2-com.txt",
  "webview2-com-sys": "webview2-com.txt",
};

/** Packages that other npm packages copy into their own files. */
const INLINED: Record<string, { licence: string; file: string }> = {
  "@chevrotain/gast": { licence: "Apache-2.0", file: "chevrotain.txt" },
  "@chevrotain/regexp-to-ast": { licence: "Apache-2.0", file: "chevrotain.txt" },
  "@chevrotain/utils": { licence: "Apache-2.0", file: "chevrotain.txt" },
  chevrotain: { licence: "Apache-2.0", file: "chevrotain.txt" },
  "chevrotain-allstar": { licence: "MIT", file: "chevrotain-allstar.txt" },
  "js-yaml": { licence: "MIT", file: "js-yaml.txt" },
  langium: { licence: "MIT", file: "langium.txt" },
  "path-browserify": { licence: "MIT", file: "path-browserify.txt" },
  "vscode-jsonrpc": { licence: "MIT", file: "vscode-languageserver.txt" },
  "vscode-languageserver-protocol": { licence: "MIT", file: "vscode-languageserver.txt" },
  "vscode-languageserver-textdocument": { licence: "MIT", file: "vscode-languageserver.txt" },
  "vscode-languageserver-types": { licence: "MIT", file: "vscode-languageserver.txt" },
  "vscode-uri": { licence: "MIT", file: "vscode-uri.txt" },
};

/** Code that ships inside something else, so no package list names it. */
const EMBEDDED: { entry: string; file: string }[] = [
  { entry: "Rust standard library — MIT OR Apache-2.0 — https://github.com/rust-lang/rust", file: "rust-std.txt" },
  { entry: "Vite, Rolldown and Oxc build helpers — MIT — https://github.com/vitejs, https://github.com/rolldown, https://github.com/oxc-project", file: "build-helpers.txt" },
  { entry: "Lucide icons, some of the app's own icons — ISC AND MIT — https://github.com/lucide-icons/lucide", file: "lucide.txt" },
  { entry: "Code ported into cytoscape, muda, tauri and zmij — MIT — named below", file: "mit-ports.txt" },
  { entry: "ego-tree, inside roxmltree — ISC — https://github.com/causal-agent/ego-tree", file: "ego-tree.txt" },
  { entry: "Gaussian blur, inside resvg — BSD-2-Clause — http://www.getreuer.info/home/gaussianiir", file: "gaussianiir.txt" },
  { entry: "W3C key names, inside tao — W3C Software License — https://github.com/tauri-apps/tao", file: "w3c.txt" },
  { entry: "musl (Linux server builds) — MIT — https://musl.libc.org", file: "musl.txt" },
  { entry: "dbus (Linux builds) — AFL-2.1 — https://gitlab.freedesktop.org/dbus/dbus", file: "dbus.txt" },
  {
    entry: "Microsoft WebView2 loader (Windows app) — BSD-3-Clause — https://www.nuget.org/packages/Microsoft.Web.WebView2",
    file: "webview2-sdk.txt",
  },
];

/** Licences of packages whose manifest states none, as their licence file says. */
const STATED: Record<string, string> = { khroma: "MIT" };

/** Crates with native code inside, and why its notice is covered. */
const REVIEWED_NATIVE: Record<string, string> = {
  "brotli-decompressor": "a developer script, not compiled in",
  "libdbus-sys": "all of dbus: in EMBEDDED",
  "mac-notification-sys": "the crate's own Objective-C, under its licence",
  "objc2-exception-helper": "the crate's own Objective-C, under its licence",
  ring: "BoringSSL and fiat-crypto code, whose licences and headers are in the crate",
  "signal-hook": "the crate's own C, under its licence",
  walkdir: "a benchmark, not compiled in",
  "webview2-com-sys": "Microsoft's WebView2 loader: in EMBEDDED",
  windows_x86_64_msvc: "import libraries, under the crate's licence",
};

/** Folders of a package that do not ship, so neither do their notices. */
const NOT_SHIPPED = /(^|\/)(node_modules|tests?|examples|benches|fuzz|docs?)\//;

/** More of the same, for one crate: dbus's licence choice is in EMBEDDED, and
 * its daemon, build files and Windows and macOS parts are not compiled. */
const NOT_SHIPPED_IN: Record<string, RegExp> = { "libdbus-sys": /^vendor\/dbus\/(COPYING$|cmake\/|bus\/|dbus\/[^/]*-(win|launchd))/ };

export interface Package {
  name: string;
  version: string;
  licence: string;
  url: string;
  texts: string[];
  /** Notices found only in the headers of its source files. */
  headers?: string[];
  /** Every line of its source comments that states a copyright. */
  credits?: string[];
}

/** Whether an SPDX expression can be met with accepted licences alone. */
export function isAccepted(expression: string, accepted: ReadonlySet<string> = ACCEPTED): boolean {
  // Cargo's old "A/B" spelling means "A OR B".
  const tokens = expression.replaceAll("/", " OR ").match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;
  const term = (): boolean => {
    if (tokens[at] === "(") {
      at++;
      const inner = either();
      if (tokens[at++] !== ")") {throw new Error(`unreadable licence expression: ${expression}`);}
      return inner;
    }
    let id = tokens[at++];
    if (id === undefined || id === ")") {throw new Error(`unreadable licence expression: ${expression}`);}
    if (tokens[at] === "WITH") {
      id += ` WITH ${tokens[at + 1]}`;
      at += 2;
    }
    return accepted.has(id);
  };
  const both = (): boolean => {
    let ok = term();
    while (tokens[at] === "AND") {
      at++;
      ok = term() && ok;
    }
    return ok;
  };
  const either = (): boolean => {
    let ok = both();
    while (tokens[at] === "OR") {
      at++;
      ok = both() || ok;
    }
    return ok;
  };
  const ok = either();
  if (at !== tokens.length) {throw new Error(`unreadable licence expression: ${expression}`);}
  return ok;
}

/** The files of a package that hold its licence or notices. Where MIT is one of
 * the choices and has a file of its own, the Apache text is left out. */
export function licenceFiles(names: string[], expression: string): string[] {
  const found = names
    .filter((name) => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(name))
    .filter((name) => !/\.(html|spdx|json|js|ts|rs|toml)$/i.test(name))
    .sort(compare);
  const chooseMit = /\bOR\b|\//.test(expression) && found.some((name) => /mit/i.test(name));
  return chooseMit ? found.filter((name) => !/apache/i.test(name)) : found;
}

/** Byte order, so every machine writes the same file. */
function compare(a: string, b: string): number {
  if (a === b) {
    return 0;
  }
  return a < b ? -1 : 1;
}

function tidy(text: string): string {
  return text
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t\f]+$/gm, "")
    .replace(/^\n+|\n+$/g, "");
}

const RULE = "=".repeat(40);

const HEADER = `THIRD-PARTY NOTICES

SpecForge is made with the software listed here, each under its own licence.
Packages with the same licence text are listed together above it. One list
covers every SpecForge download, so it names some software yours may not contain.
Each link leads to that software's source code.

The licences of the bundled fonts are listed separately, under Settings > About.
The Linux AppImage also contains system libraries, whose notices are inside it
under usr/share/doc.
`;

/** The whole file: one section per distinct text, with what it covers above. */
export function render(packages: Package[], embedded: { entry: string; text: string }[]): string {
  const sections = new Map<string, { entries: Set<string>; text: string }>();
  const add = (entry: string, raw: string) => {
    const text = tidy(raw);
    const key = text.replace(/\s+/g, " ");
    const section = sections.get(key) ?? { entries: new Set(), text };
    section.entries.add(entry);
    sections.set(key, section);
  };
  for (const { entry, text } of embedded) {add(entry, text);}
  const sorted = [...packages].sort((a, b) => compare(a.name, b.name) || compare(a.version, b.version) || compare(a.url, b.url));
  for (const p of sorted) {
    for (const text of p.texts) {
      add(`${p.name} ${p.version} — ${p.licence} — ${p.url}`, text);
    }
    for (const text of p.headers ?? []) {
      add(`${p.name} ${p.version}, in its source files — ${p.url}`, text);
    }
  }
  const body = [...sections.values()].map(({ entries, text }) => `${RULE}\n${[...entries].join("\n")}\n${RULE}\n\n${text}\n`);
  const credited = sorted.flatMap((p) => {
    const stated = words([...p.texts, ...(p.headers ?? [])].join("\n"));
    const lines = [...new Map((p.credits ?? []).map((line) => [words(line), line])).entries()].filter(([key]) => !stated.includes(key)).map(([, line]) => `  ${line}`);
    return lines.length > 0 ? [`${p.name} ${p.version}\n${lines.sort(compare).join("\n")}`] : [];
  });
  if (credited.length > 0) {
    body.push(`${RULE}\nOther copyright lines in source files\n${RULE}\n\nThe licences are those given above for each package.\n\n${credited.join("\n\n")}\n`);
  }
  return [HEADER, ...body].join("\n");
}

function comments(source: string): string[] {
  // `#[` opens a Rust attribute, not a comment.
  return source.match(/\/\*[\s\S]*?\*\/|(?:^[ \t]*(?:\/\/|#(?!!?\[)|;)[^\n]*(?:\n|$))+/gm) ?? [];
}

/** The lines of a source file's comments that say whose copyright it is. */
export function creditLines(source: string): string[] {
  return comments(source)
    .flatMap((comment) => comment.split(/\r?\n/))
    .filter((line) => /copyright\b.*(\d{4}|[A-Z][a-z]+)/i.test(line) && !/copyright (notice|holder|owner|law|statement|license|ownership|and|infring|interest|the)/i.test(line))
    .map((line) => line.replace(/^[\s/*!#;]+|[\s*/]+$/g, ""));
}

/** Letters and digits only, to ask whether one text states another. */
function words(text: string): string {
  return text.replace(/[^\p{L}\p{N}]+/gu, " ").trim().toLowerCase();
}

/** The notices in a source file's comments that grant a permission, as the
 * licences that ask to be reproduced do. A bare copyright line is not one. */
export function headerNotices(source: string): string[] {
  return comments(source)
    .filter((comment) => /copyright/i.test(comment) && /(permission (is|to)|redistribut|verbatim|hereby grant)/i.test(comment))
    .map((comment) =>
      tidy(
        comment
          .replace(/\r\n?/g, "\n")
          .replace(/^\/\*[*!]*|\*+\/$/g, "")
          .replace(/^[ \t]*(?:\/\/[/!]*|\*+(?!\S)|[#;]+)[ \t]?/gm, "")
          .replace(/^ (?=\S)/gm, ""),
      ),
    );
}

const COPYRIGHT_LINE = /^\s*(portions )?(copyright\b.*\d{4}|©|\(c\) \d{4})/i;

/** One text per licence: notices that differ only in whose copyright they
 * state are given once, under all of the copyright lines. */
export function mergeNotices(notices: string[]): string[] {
  const groups = new Map<string, { lines: Set<string>; variants: Map<string, string>; rest: string }>();
  for (const notice of notices) {
    // What stands above the first copyright line names the file.
    const all = notice.split("\n");
    const lines = all.slice(Math.max(0, all.findIndex((line) => COPYRIGHT_LINE.test(line))));
    const rest = tidy(lines.filter((line) => !COPYRIGHT_LINE.test(line)).join("\n"));
    const key = rest.replace(/\s+/g, " ");
    const group = groups.get(key) ?? { lines: new Set(), variants: new Map(), rest };
    for (const line of lines) {
      if (COPYRIGHT_LINE.test(line)) {
        group.lines.add(line.trim());
      }
    }
    group.variants.set(notice.replace(/\s+/g, " "), notice);
    groups.set(key, group);
  }
  return [...groups.values()].map(({ lines, variants, rest }) =>
    // A notice that stands alone is given word for word.
    variants.size === 1 ? [...variants.values()][0]! : `${[...lines].sort(compare).join("\n")}\n\n${rest}`,
  );
}

const SOURCE = /(?<!\.min)\.(rs|c|h|inl|S|asm|m|js|mjs|cjs|css)$/;

interface Contents {
  texts: string[];
  headers: string[];
  credits: string[];
  /** Names of the packages whose paths appear in its JavaScript. */
  inlined: Set<string>;
}

function readPackage(name: string, dir: string, licence: string): Contents {
  const files = [...new Bun.Glob("**/*").scanSync({ cwd: dir, dot: false })]
    .filter((path) => !NOT_SHIPPED.test(path) && !NOT_SHIPPED_IN[name]?.test(path))
    .sort(compare);
  const folders = Map.groupBy(files, (path) => dirname(path));
  // The package's own folder first: its licence is what readers look for.
  const texts = [...folders]
    .sort(([a], [b]) => compare(a, b))
    .flatMap(([folder, paths]) => licenceFiles(paths.map((path) => basename(path)), licence).map((file) => readFileSync(join(dir, folder, file), "utf8")));
  const notices: string[] = [];
  const credits = new Set<string>();
  const inlined = new Set<string>();
  for (const path of files) {
    const script = /\.(js|mjs|cjs|map)$/.test(path);
    if (!script && !SOURCE.test(path)) {
      continue;
    }
    const source = readFileSync(join(dir, path), "utf8");
    if (SOURCE.test(path) && /copyright/i.test(source)) {
      notices.push(...headerNotices(source));
      for (const line of creditLines(source)) {
        credits.add(line);
      }
    }
    if (script) {
      for (const found of inlinedPackages(source)) {
        inlined.add(found);
      }
    }
  }
  return { texts, headers: mergeNotices(notices), credits: [...credits], inlined };
}

/** The packages a bundler copied into a file, by the paths it left behind. */
export function inlinedPackages(source: string): string[] {
  const store = String.raw`(?:\.(?:pnpm|bun)\/[^/"\s]+\/node_modules\/)?`;
  const paths = source.matchAll(new RegExp(String.raw`node_modules\/${store}((?:@[\w-][\w.-]*\/)?[\w-][\w.-]*)\/`, "g"));
  return [...new Set([...paths].map((match) => match[1]!))];
}

function run(command: string[]): string {
  const result = Bun.spawnSync(command, { cwd: ROOT, stderr: "pipe", maxBuffer: 1 << 28 });
  if (result.exitCode !== 0) {throw new Error(`${command.join(" ")} failed:\n${result.stderr.toString()}`);}
  return result.stdout.toString();
}

/** Native sources or libraries in a crate, its own tests aside. */
function hasNativeCode(dir: string): boolean {
  const glob = new Bun.Glob("**/*.{c,cc,cpp,m,mm,S,asm,a,lib,o,obj,dll}");
  for (const path of glob.scanSync({ cwd: dir })) {if (!/(^|\/)(tests?|examples|benches)\//.test(path)) {return true;}}
  return false;
}

interface CargoPackage {
  name: string;
  version: string;
  license: string | null;
  source: string | null;
  manifest_path: string;
}

function crates(problems: string[]): Package[] {
  const metadata = JSON.parse(run(["cargo", "metadata", "--locked", "--format-version", "1"])) as { packages: CargoPackage[] };
  const known = new Map(metadata.packages.map((p) => [`${p.name} v${p.version}`, p]));
  const targets = TARGETS.flatMap((target) => ["--target", target]);
  const tree = run(["cargo", "tree", "--locked", "--workspace", "--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}", ...targets]);
  const shipped = new Set(tree.split("\n").flatMap((line) => line.match(/^\S+ v\S+/)?.[0] ?? []));
  for (const name of Object.keys(REVIEWED_NATIVE)) {
    if (![...shipped].some((id) => id.startsWith(`${name} v`))) {
      problems.push(`REVIEWED_NATIVE names ${name}, which no longer ships`);
    }
  }
  return [...shipped].flatMap((id) => {
    const p = known.get(id);
    if (!p) {throw new Error(`cargo tree names ${id}, which cargo metadata does not`);}
    if (p.source === null) {return [];}
    const dir = dirname(p.manifest_path);
    const licence = p.license ?? STATED[p.name] ?? "unstated";
    const { texts, headers, credits } = readPackage(p.name, dir, licence);
    if (!(p.name in REVIEWED_NATIVE) && hasNativeCode(dir)) {
      problems.push(`${id} contains native code: find out whose it is and give its notice, then add the crate to REVIEWED_NATIVE`);
    }
    return [{ name: p.name, version: p.version, licence, url: `https://crates.io/crates/${p.name}/${p.version}`, texts, headers, credits }];
  });
}

interface Manifest {
  name: string;
  version: string;
  license?: string;
  dependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  peerDependenciesMeta?: Record<string, { optional?: boolean }>;
}

function readManifest(dir: string): Manifest {
  return JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as Manifest;
}

/** Where `name` resolves from `from`, by Node's own walk up the tree. */
function resolvePackage(name: string, from: string): string | null {
  for (let dir = from; ; dir = dirname(dir)) {
    const candidate = join(dir, "node_modules", name);
    if (existsSync(join(candidate, "package.json"))) {return realpathSync(candidate);}
    if (dir === ROOT || dir === dirname(dir)) {return null;}
  }
}

function npmPackages(problems: string[]): Package[] {
  const found = new Map<string, Manifest>();
  const queue = Object.keys(readManifest(ROOT).dependencies ?? {}).map((name) => ({ name, from: ROOT, required: true }));
  for (let next = queue.pop(); next; next = queue.pop()) {
    const dir = resolvePackage(next.name, next.from);
    if (dir === null) {
      if (next.required) {throw new Error(`${next.name} is not installed: run bun install`);}
      continue;
    }
    if (found.has(dir)) {continue;}
    const manifest = readManifest(dir);
    found.set(dir, manifest);
    const follow = (names: string[], required: boolean) => queue.push(...names.map((name) => ({ name, from: dir, required })));
    follow(Object.keys(manifest.dependencies ?? {}), true);
    follow(Object.keys(manifest.optionalDependencies ?? {}), false);
    const peers = Object.keys(manifest.peerDependencies ?? {});
    follow(peers.filter((name) => !manifest.peerDependenciesMeta?.[name]?.optional), false);
  }
  const inlined = new Set<string>();
  const packages = [...found].map(([dir, { name, version, license }]) => {
    const licence = typeof license === "string" ? license : (STATED[name] ?? "unstated");
    const contents = readPackage(name, dir, licence);
    for (const other of contents.inlined) {
      inlined.add(other);
    }
    return { name, version, licence, url: `https://www.npmjs.com/package/${name}/v/${version}`, texts: contents.texts, headers: contents.headers, credits: contents.credits };
  });
  problems.push(...unlisted(inlined, new Set(packages.map((p) => p.name)), Object.keys(INLINED)));
  return packages;
}

/** What `INLINED` lacks, and what it no longer needs. */
export function unlisted(inlined: ReadonlySet<string>, listed: ReadonlySet<string>, known: string[]): string[] {
  return [
    ...[...inlined].filter((name) => !listed.has(name) && !known.includes(name)).map((name) => `${name} is copied into another npm package: add it and its licence text to INLINED`),
    ...known.filter((name) => !inlined.has(name) || listed.has(name)).map((name) => `INLINED names ${name}, which no longer needs it`),
  ];
}

/** Fill in supplied texts, and say what still needs a person. */
export function settle(packages: Package[], supplied: Record<string, string>, read: (file: string) => string): { packages: Package[]; problems: string[] } {
  const problems: string[] = [];
  const used = new Set<string>();
  const settled = packages.map((p) => {
    const file = supplied[p.name];
    if (!isAccepted(p.licence)) {problems.push(`${p.name} ${p.version} is licensed "${p.licence}", which is not in ACCEPTED: read its terms first`);}
    if (p.texts.length > 0) {return p;}
    if (file === undefined) {
      problems.push(`${p.name} ${p.version} publishes no licence text: copy it from its repository to scripts/licences and name it in SUPPLIED`);
      return p;
    }
    used.add(p.name);
    return { ...p, texts: [read(file)] };
  });
  for (const name of Object.keys(supplied)) {if (!used.has(name)) {problems.push(`SUPPLIED names ${name}, which no longer needs it`);}}
  return { packages: settled, problems };
}

function generate(): string {
  const problems: string[] = [];
  const read = (file: string) => readFileSync(join(SUPPLIED_DIR, file), "utf8");
  const result = settle([...crates(problems), ...npmPackages(problems)], SUPPLIED, read);
  problems.push(...result.problems);
  if (problems.length > 0) {
    console.error(problems.map((problem) => `✗ ${problem}`).join("\n"));
    process.exit(1);
  }
  const copied = Object.entries(INLINED).map(([name, { licence, file }]) => ({
    entry: `${name}, inside another package — ${licence} — https://www.npmjs.com/package/${name}`,
    file,
  }));
  return render(result.packages, [...EMBEDDED, ...copied].map(({ entry, file }) => ({ entry, text: read(file) })));
}

if (import.meta.main) {
  const text = generate();
  const current = existsSync(OUTPUT) ? readFileSync(OUTPUT, "utf8") : "";
  if (!process.argv.includes("--check")) {
    writeFileSync(OUTPUT, text);
    console.log(`wrote ${OUTPUT} (${Math.round(Buffer.byteLength(text) / 1024)} KiB)`);
  } else if (text !== current) {
    const before = new Set(current.split("\n"));
    const after = new Set(text.split("\n"));
    const lines: string[] = [...[...before].filter((l) => !after.has(l)).map((l) => `- ${l}`), ...[...after].filter((l) => !before.has(l)).map((l) => `+ ${l}`)];
    console.error(`The third-party notices are out of date. Run \`bun run licences\` and commit the result.\n${lines.slice(0, 40).join("\n")}`);
    process.exit(1);
  } else {
    console.log("third-party notices are up to date");
  }
}
