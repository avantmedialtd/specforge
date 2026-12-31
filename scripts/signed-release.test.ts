import { describe, expect, test } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const SCRIPT = path.join(import.meta.dir, "signed-release.sh");

/** Run the decision against a config holding `source`. */
function decide(version: string, source: string) {
  const dir = mkdtempSync(path.join(tmpdir(), "signed-release-"));
  try {
    const config = path.join(dir, "site-config.ts");
    writeFileSync(config, source);
    const run = Bun.spawnSync(["bash", SCRIPT, version, config]);
    return { code: run.exitCode, out: run.stdout.toString(), err: run.stderr.toString() };
  } finally {
    rmSync(dir, { recursive: true });
  }
}

const declare = (value: string) =>
  `/** FIRST_SIGNED_RELEASE names a release. */\nexport const FIRST_SIGNED_RELEASE: string | null = ${value};\n`;

describe("signed-release.sh", () => {
  test("null signs nothing", () => {
    expect(decide("99.0.0", declare("null"))).toMatchObject({ code: 0, out: "signed=false\n" });
  });

  test.each([
    ["0.31.0", "0.31.0", true],
    ["0.31.1", "0.31.0", true],
    ["0.30.9", "0.31.0", false],
    ["1.0.0", "0.31.5", true],
    ["0.99.99", "1.0.0", false],
    // Numeric, not textual: "10" sorts before "9" as a string.
    ["0.10.0", "0.9.0", true],
    ["0.9.0", "0.10.0", false],
  ])("release %s with first signed %s: %p", (version, first, signed) => {
    expect(decide(version, declare(`'${first}'`))).toMatchObject({
      code: 0,
      out: `signed=${signed}\n`,
    });
  });

  test.each([
    ["a missing constant", "export const OTHER = 1;\n"],
    ["double quotes", declare('"0.31.0"')],
    ["a tag instead of a version", declare("'v0.31.0'")],
    ["an incomplete version", declare("'0.31'")],
    ["a leading zero", declare("'0.031.0'")],
    ["undefined", declare("undefined")],
    ["an expression", declare("RELEASE_VERSION")],
    ["a trailing comment", declare("null").replace(";\n", "; // later\n")],
    ["a missing annotation", "export const FIRST_SIGNED_RELEASE = null;\n"],
    ["two declarations", declare("null") + declare("'0.31.0'")],
  ])("%s is an error, not an unsigned release", (_name, source) => {
    const run = decide("0.31.0", source);
    expect(run.code).toBe(1);
    expect(run.out).toBe("");
    expect(run.err).toContain("FIRST_SIGNED_RELEASE");
  });

  test.each(["", "v0.31.0", "0.31.0-rc.1", "0.31"])("rejects the version %p", version => {
    expect(decide(version, declare("null")).code).toBe(1);
  });
});
