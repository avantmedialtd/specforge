import { describe, expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { creditLines, headerNotices, inlinedPackages, isAccepted, licenceFiles, mergeNotices, render, settle, unlisted, type Package } from "./third-party-notices.ts";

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

describe("headerNotices", () => {
  const MIT = "Copyright (c) 2015 Ada\n\nPermission is hereby granted, free of charge";

  test.each([
    ["a block comment", `/*\n * Copyright (c) 2015 Ada\n *\n * Permission is hereby granted, free of charge\n */\ncode()`],
    ["line comments", `// Copyright (c) 2015 Ada\n//\n// Permission is hereby granted, free of charge\n\n// other\ncode();`],
    ["Windows line endings", `// Copyright (c) 2015 Ada\r\n//\r\n// Permission is hereby granted, free of charge\r\n`],
    ["a legal comment", `/*! Copyright (c) 2015 Ada\n\nPermission is hereby granted, free of charge */`],
  ])("reads %s", (_, source) => {
    expect(headerNotices(source)).toEqual([MIT]);
  });

  test("finds a second notice further down a file", () => {
    const source = "/* Copyright 2001 A. Redistribution is permitted */\nint a;\n/* Copyright 2002 B. Included verbatim */\n";
    expect(headerNotices(source)).toHaveLength(2);
  });

  test("leaves out a bare copyright line, and code that speaks of permission", () => {
    expect(headerNotices("// Copyright 2015 Ada\nfn a() {}\n// permission is checked here\n")).toEqual([]);
  });
});

test("a Rust attribute under a notice is not part of it", () => {
  const [notice] = headerNotices("// Copyright 2015 Ada. Redistribution is permitted\n#[derive(Debug)]\nstruct A;");
  expect(notice).toBe("Copyright 2015 Ada. Redistribution is permitted");
});

describe("credits in passing", () => {
  test("are the comment lines that say whose copyright it is", () => {
    const source = "/*! Spring physics, copyright Koen Bok. MIT License */\n// Copyright 2018 the Deno authors.\n// the copyright notice above\nlet copyright = 'Copyright 2020 Code'";
    expect(creditLines(source)).toEqual(["Spring physics, copyright Koen Bok. MIT License", "Copyright 2018 the Deno authors."]);
  });

  test("are listed once, and only where the package's own texts do not state them", () => {
    const text = render([pkg("a", { texts: ["Copyright 2015 Ada"], credits: ["Copyright 2015 Ada", "Copyright 2016 Bo", "Copyright  2016 Bo."] })], []);
    expect(text.match(/2015 Ada/g)).toHaveLength(1);
    expect(text.match(/2016 Bo/g)).toHaveLength(1);
  });
});

describe("mergeNotices", () => {
  test("states one licence once, under every copyright line", () => {
    const merged = mergeNotices(["a.c does this\n\nCopyright 2002 B\n\nTerms.", "Copyright 2001 A\n\nTerms."]);
    expect(merged).toEqual(["Copyright 2001 A\nCopyright 2002 B\n\nTerms."]);
  });

  test("gives a notice that stands alone word for word", () => {
    const notice = "This applies to Tcl code.\nCopyright 1991 A\nInclude this verbatim.";
    expect(mergeNotices([notice, notice, "Copyright 2001 B\nOther terms."])).toEqual([notice, "Copyright 2001 B\nOther terms."]);
  });
});

describe("copied-in packages", () => {
  test("are found by the paths bundlers leave", () => {
    const source = [
      "// node_modules/langium/lib/a.js",
      "// ../../node_modules/.pnpm/@chevrotain+gast@11.1.2/node_modules/@chevrotain/gast/lib/b.js",
      '"sources":["../node_modules/js-yaml/index.js"]',
    ].join("\n");
    expect(inlinedPackages(source).sort()).toEqual(["@chevrotain/gast", "js-yaml", "langium"]);
  });

  test("must be listed, and an entry must still be needed", () => {
    const problems = unlisted(new Set(["react", "langium", "surprise"]), new Set(["react"]), ["langium", "gone"]);
    expect(problems).toHaveLength(2);
    expect(problems[0]).toContain("surprise is copied into another npm package");
    expect(problems[1]).toContain("INLINED names gone");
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
