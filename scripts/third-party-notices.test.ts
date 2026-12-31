import { describe, expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { isAccepted, licenceFiles, render, settle, type Package } from "./third-party-notices.ts";

const ROOT = dirname(import.meta.dir);

function pkg(name: string, over: Partial<Package> = {}): Package {
  return { name, version: "1.0.0", licence: "MIT", url: `https://example.test/${name}`, texts: ["text"], ...over };
}

describe("isAccepted", () => {
  const accepted = new Set(["MIT", "ISC", "Apache-2.0 WITH LLVM-exception"]);
  test.each([
    ["MIT", true],
    ["GPL-3.0", false],
    ["GPL-3.0 OR MIT", true],
    ["MIT/GPL-3.0", true],
    ["MIT AND GPL-3.0", false],
    ["MIT AND ISC", true],
    ["(MIT OR GPL-3.0) AND ISC", true],
    ["(MIT OR ISC) AND GPL-3.0", false],
    ["MIT OR ISC AND GPL-3.0", true],
    ["Apache-2.0 WITH LLVM-exception", true],
    ["Apache-2.0", false],
    ["unstated", false],
  ])("%s → %p", (expression, expected) => {
    expect(isAccepted(expression, accepted)).toBe(expected);
  });

  test.each(["", "(MIT", "MIT ISC", "MIT OR"])("refuses to guess at %p", (expression) => {
    expect(() => isAccepted(expression, accepted)).toThrow("unreadable licence expression");
  });
});

describe("licenceFiles", () => {
  test("leaves the Apache text out only where MIT is a choice with its own file", () => {
    const names = ["LICENSE-MIT", "LICENSE-APACHE", "README.md", "src"];
    expect(licenceFiles(names, "MIT OR Apache-2.0")).toEqual(["LICENSE-MIT"]);
    expect(licenceFiles(names, "MIT/Apache-2.0")).toEqual(["LICENSE-MIT"]);
    expect(licenceFiles(names, "MIT AND Apache-2.0")).toEqual(["LICENSE-APACHE", "LICENSE-MIT"]);
    expect(licenceFiles(["LICENSE-APACHE"], "MIT OR Apache-2.0")).toEqual(["LICENSE-APACHE"]);
  });

  test("keeps notices and other parts' licences, and skips what is not text", () => {
    expect(
      licenceFiles(["NOTICE", "LICENSE-MIT", "LICENSE-UNICODE", "license.html", "LICENSE.spdx"], "(MIT OR Apache-2.0) AND Unicode-3.0"),
    ).toEqual(["LICENSE-MIT", "LICENSE-UNICODE", "NOTICE"]);
  });
});

describe("settle", () => {
  test("fills in a supplied text", () => {
    const result = settle([pkg("bare", { texts: [] })], { bare: "bare.txt" }, (file) => `from ${file}`);
    expect(result.problems).toEqual([]);
    expect(result.packages[0]!.texts).toEqual(["from bare.txt"]);
  });

  test("names every package a person must look at", () => {
    const { problems } = settle([pkg("bare", { texts: [] }), pkg("viral", { licence: "AGPL-3.0" })], { stale: "x.txt" }, () => "");
    expect(problems).toHaveLength(3);
    expect(problems[0]).toContain("bare 1.0.0 publishes no licence text");
    expect(problems[1]).toContain('viral 1.0.0 is licensed "AGPL-3.0"');
    expect(problems[2]).toContain("SUPPLIED names stale");
  });
});

describe("render", () => {
  test("lists packages that share a text once, whatever its line endings and wrapping", () => {
    const text = render([pkg("b", { texts: ["one\r\ntwo  "] }), pkg("a", { texts: ["one two"] }), pkg("c", { texts: ["three"] })], []);
    expect(text.match(/one/g)).toHaveLength(1);
    expect(text.indexOf("a 1.0.0")).toBeLessThan(text.indexOf("b 1.0.0"));
    expect(text).toContain("three");
  });

  test("does not depend on the order packages are found in", () => {
    const packages = [pkg("a"), pkg("b", { texts: ["x", "y"] }), pkg("a", { version: "2.0.0" })];
    expect(render([...packages].reverse(), [])).toBe(render(packages, []));
  });
});

// The notices list what `dependencies` reaches, so a package the bundle takes
// from anywhere else would ship without its notice.
test("production source imports only packages the notices list", () => {
  const manifest = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")) as { dependencies: Record<string, string> };
  const notices = readFileSync(join(ROOT, "src/assets/licences/THIRD-PARTY.txt"), "utf8");
  const files = (readdirSync(join(ROOT, "src"), { recursive: true }) as string[]).filter(
    (path) => /\.(ts|tsx|css)$/.test(path) && !/\.(test|stories)\.tsx?$/.test(path) && !path.startsWith("testing"),
  );
  // The transpiler drops type-only imports, which leave nothing in the bundle.
  const transpiler = new Bun.Transpiler({ loader: "tsx" });
  const imported = new Set(
    files
      .flatMap((path) => {
        const source = readFileSync(join(ROOT, "src", path), "utf8");
        return path.endsWith(".css")
          ? [...source.matchAll(/^@import\s+(?:url\()?["']([^"']+)/gm)].map((match) => match[1]!)
          : transpiler.scanImports(source).map((found) => found.path);
      })
      .flatMap((path) => /^(?:@[^/]+\/)?[a-z0-9][^/]*/i.exec(path)?.[0] ?? []),
  );
  expect(imported.size).toBeGreaterThan(5);
  for (const name of imported) {
    expect(Object.keys(manifest.dependencies)).toContain(name);
    expect(notices).toContain(`\n${name} `);
  }
});
