import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { PLATFORMS, binaryNameFor } from "./packaging.mjs";

const SCRIPT = path.join(import.meta.dir, "build-packages.mjs");

/** Build packages from stub binaries and return the wrapper's README. */
function build(...flags: string[]) {
  const dir = mkdtempSync(path.join(tmpdir(), "build-packages-"));
  try {
    const binaries = path.join(dir, "binaries");
    const out = path.join(dir, "out");
    for (const { key, os } of PLATFORMS) {
      mkdirSync(path.join(binaries, key), { recursive: true });
      writeFileSync(path.join(binaries, key, binaryNameFor(os)), "stub");
    }
    const run = Bun.spawnSync([
      process.execPath,
      SCRIPT,
      "--version",
      "1.2.3",
      "--binaries",
      binaries,
      "--out",
      out,
      ...flags,
    ]);
    const err = run.stderr.toString();
    if (run.exitCode !== 0) { return { code: run.exitCode, err, readme: "" }; }
    const readme = readFileSync(path.join(out, "wrapper", "README.md"), "utf8");
    return { code: 0, err, readme: readme.replace(/\s+/g, " ") };
  } finally {
    rmSync(dir, { recursive: true });
  }
}

describe("the signing status in the published README", () => {
  test.each([[[]], [["--macos-signed", "false"]]])("is unsigned with %p", flags => {
    const { readme } = build(...flags);
    expect(readme).toContain("The binaries are **not** code-signed");
    expect(readme).not.toContain("notarized");
  });

  test("claims a signature for macOS only when told so", () => {
    const { readme } = build("--macos-signed", "true");
    expect(readme).toContain("macOS binaries in this version are signed");
    expect(readme).toContain("notarized by Apple");
    expect(readme).toContain("Windows and Linux binaries are not code-signed");
    expect(readme).not.toContain("**not** code-signed");
  });

  test("a value that is neither true nor false fails the build", () => {
    // An empty workflow output must not turn into a claim either way.
    for (const value of ["", "yes"]) {
      const run = build("--macos-signed", value);
      expect(run.code).toBe(1);
      expect(run.err).toContain("--macos-signed must be true or false");
    }
  });
});
