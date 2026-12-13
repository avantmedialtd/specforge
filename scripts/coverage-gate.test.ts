import { describe, expect, test } from "bun:test";
import {
  formatRanges,
  judgeFile,
  judgeReport,
  parseLcov,
  scanSource,
  type LineHits,
} from "./coverage-gate.ts";

function hits(entries: Record<number, number>): LineHits {
  return new Map(Object.entries(entries).map(([line, count]) => [Number(line), count]));
}

describe("parseLcov", () => {
  test("reads hit counts per file and ignores other records", () => {
    const files = parseLcov(
      ["SF:a.rs", "FN:1,f", "DA:1,3", "DA:2,0", "LF:2", "end_of_record", "SF:b.rs", "DA:7,1", "end_of_record"].join(
        "\n",
      ),
    );
    expect([...files.keys()]).toEqual(["a.rs", "b.rs"]);
    expect(files.get("a.rs")).toEqual(hits({ 1: 3, 2: 0 }));
    expect(files.get("b.rs")).toEqual(hits({ 7: 1 }));
  });

  test("a line reported twice keeps its highest count, in either order", () => {
    expect(parseLcov("SF:a.rs\nDA:1,0\nDA:1,4\nend_of_record").get("a.rs")).toEqual(hits({ 1: 4 }));
    expect(parseLcov("SF:a.rs\nDA:1,4\nDA:1,0\nend_of_record").get("a.rs")).toEqual(hits({ 1: 4 }));
  });

  test("a file split across two records is merged", () => {
    const files = parseLcov("SF:a.rs\nDA:1,1\nend_of_record\nSF:a.rs\nDA:2,0\nend_of_record");
    expect(files.get("a.rs")).toEqual(hits({ 1: 1, 2: 0 }));
  });

  test("a line record outside any file is dropped", () => {
    expect(parseLcov("DA:1,1\nSF:a.rs\nend_of_record\nDA:2,1").get("a.rs")).toEqual(hits({}));
  });

  test("a malformed line record is dropped", () => {
    expect(parseLcov("SF:a.rs\nDA:x,1\nDA:2,y\nDA:3,1\nend_of_record").get("a.rs")).toEqual(
      hits({ 3: 1 }),
    );
  });
});

describe("scanSource", () => {
  test("a test module runs to its closing brace", () => {
    const scan = scanSource(
      ["fn a() {}", "#[cfg(test)]", "mod tests {", "    fn b() {", "    }", "}", "fn c() {}"].join("\n"),
    );
    expect(scan.testRanges).toEqual([{ start: 2, end: 6 }]);
  });

  test("an indented test-only function ends at its own indentation", () => {
    const scan = scanSource(
      ["impl A {", "    #[cfg(test)]", "    fn b() {", "        if x {", "        }", "    }", "    fn c() {}", "}"].join(
        "\n",
      ),
    );
    expect(scan.testRanges).toEqual([{ start: 2, end: 6 }]);
  });

  test("a one-line item and a declaration end on their own line", () => {
    expect(scanSource("#[cfg(test)]\nfn a() {}\nfn b() {}").testRanges).toEqual([{ start: 1, end: 2 }]);
    expect(scanSource("#[cfg(test)]\nmod tests;\nfn b() {}").testRanges).toEqual([{ start: 1, end: 2 }]);
  });

  test("attributes and doc comments between the cfg and the item are skipped", () => {
    const scan = scanSource(
      ["#[cfg(test)]", "/// Doc.", "#[derive(Debug)]", "struct A {", "    a: u8,", "}", "fn b() {}"].join("\n"),
    );
    expect(scan.testRanges).toEqual([{ start: 1, end: 6 }]);
  });

  test("a wrapped call or signature ends where it closes", () => {
    expect(scanSource("#[cfg(test)]\nstatic A: B = B::new(\n    1,\n);\nfn c() {}").testRanges).toEqual([
      { start: 1, end: 4 },
    ]);
    expect(scanSource("#[cfg(test)]\nfn a(\n    b: B,\n) -> C;\nfn c() {}").testRanges).toEqual([
      { start: 1, end: 4 },
    ]);
  });

  test("cfg(all(test, …)) counts, and other cfgs do not", () => {
    expect(scanSource("#[cfg(all(test, unix))]\nfn a() {}").testRanges).toHaveLength(1);
    expect(scanSource('#[cfg(target_os = "macos")]\nfn a() {}').testRanges).toHaveLength(0);
    expect(scanSource("#[cfg(not(test))]\nfn a() {}").testRanges).toHaveLength(0);
  });

  test("an unclosed test item runs to the end of the file", () => {
    expect(scanSource("#[cfg(test)]\nmod tests {\n    fn a() {}").testRanges).toEqual([{ start: 1, end: 3 }]);
  });

  test("a cfg on the last line covers only itself", () => {
    expect(scanSource("fn a() {}\n#[cfg(test)]").testRanges).toEqual([{ start: 2, end: 2 }]);
  });

  test("an exclusion block carries its reason, whatever the separator", () => {
    for (const marker of [
      "// coverage:off — the wall clock",
      "// coverage:off: the wall clock",
      "// coverage:off - the wall clock",
      "    //coverage:off the wall clock",
    ]) {
      const scan = scanSource([marker, "fn now() {}", "// coverage:on"].join("\n"));
      expect(scan.exclusions).toEqual([{ start: 1, end: 3, reason: "the wall clock" }]);
      expect(scan.errors).toEqual([]);
    }
  });

  test("a block may close in a trailing comment, where rustfmt puts one", () => {
    const scan = scanSource("// coverage:off — x\n    Err(e) => e,\n} // coverage:on\nfn b() {}");
    expect(scan.exclusions).toEqual([{ start: 1, end: 3, reason: "x" }]);
    expect(scan.errors).toEqual([]);
  });

  test("a missing reason is an error", () => {
    const scan = scanSource("// coverage:off —\nfn a() {}\n// coverage:on");
    expect(scan.errors).toEqual(["line 1: coverage:off needs a reason on the same line"]);
    expect(scan.exclusions).toHaveLength(1);
  });

  test("an unclosed block, a stray close and a nested open are errors", () => {
    expect(scanSource("// coverage:off — x\nfn a() {}").errors).toEqual([
      "line 1: coverage:off is never closed by coverage:on",
    ]);
    expect(scanSource("fn a() {}\n// coverage:on").errors).toEqual([
      "line 2: coverage:on without a coverage:off above it",
    ]);
    const nested = scanSource("// coverage:off — x\n// coverage:off — y\n// coverage:on");
    expect(nested.errors).toEqual(["line 2: coverage:off inside the block opened on line 1"]);
    expect(nested.exclusions).toEqual([{ start: 1, end: 3, reason: "x" }]);
  });

  test("markers inside a test item are not read", () => {
    const scan = scanSource("#[cfg(test)]\nmod tests {\n    // coverage:off\n}\n// coverage:on");
    expect(scan.exclusions).toEqual([]);
    expect(scan.errors).toEqual(["line 5: coverage:on without a coverage:off above it"]);
  });

  test("a word that merely starts with the marker is not one", () => {
    expect(scanSource("// coverage:offline\n// coverage:only").errors).toEqual([]);
  });
});

describe("judgeFile", () => {
  const scan = scanSource(
    [
      "fn a() {}", // 1
      "// coverage:off — the wall clock", // 2
      "fn now() {}", // 3
      "// coverage:on", // 4
      "fn b() {}", // 5
      "#[cfg(test)]", // 6
      "mod tests {", // 7
      "    fn c() {}", // 8
      "}", // 9
    ].join("\n"),
  );

  test("an uncovered production line fails; excluded and test lines do not", () => {
    const verdict = judgeFile(hits({ 1: 1, 3: 0, 5: 0, 8: 0 }), scan);
    expect(verdict.uncovered).toEqual([5]);
    expect(verdict.stale).toEqual([]);
    expect(verdict.measured).toBe(3);
    expect(verdict.excluded).toBe(1);
  });

  test("uncovered lines come back sorted", () => {
    expect(judgeFile(hits({ 5: 0, 1: 0 }), scan).uncovered).toEqual([1, 5]);
  });

  test("an exclusion whose lines are all covered is stale", () => {
    const verdict = judgeFile(hits({ 1: 1, 3: 2, 5: 1 }), scan);
    expect(verdict.stale).toEqual([{ start: 2, end: 4, reason: "the wall clock" }]);
    expect(verdict.uncovered).toEqual([]);
  });

  test("an exclusion with one covered and one uncovered line still earns its place", () => {
    const wide = scanSource("// coverage:off — x\nfn a() {}\nfn b() {}\n// coverage:on");
    expect(judgeFile(hits({ 2: 1, 3: 0 }), wide).stale).toEqual([]);
    expect(judgeFile(hits({ 2: 0, 3: 1 }), wide).stale).toEqual([]);
  });

  test("an exclusion with no instrumented line is left alone", () => {
    expect(judgeFile(hits({ 1: 1, 5: 1 }), scan).stale).toEqual([]);
  });

  test("the boundaries of a block and of a test item are inside it", () => {
    const verdict = judgeFile(hits({ 2: 0, 4: 0, 6: 0, 9: 0 }), scan);
    expect(verdict.uncovered).toEqual([]);
    expect(verdict.excluded).toBe(2);
    expect(verdict.measured).toBe(2);
  });

  test("marker errors are carried through", () => {
    expect(judgeFile(hits({}), scanSource("// coverage:on")).errors).toHaveLength(1);
  });
});

describe("formatRanges", () => {
  test("collapses runs and keeps singles", () => {
    expect(formatRanges([])).toBe("");
    expect(formatRanges([4])).toBe("4");
    expect(formatRanges([4, 5])).toBe("4-5");
    expect(formatRanges([1, 2, 3, 7, 9, 10])).toBe("1-3, 7, 9-10");
  });
});

describe("judgeReport", () => {
  const sources: Record<string, string> = {
    "/r/b.rs": "fn a() {}\nfn b() {}\nfn c() {}",
    "/r/a.rs": "// coverage:off — x\nfn a() {}\n// coverage:on\n// coverage:on",
  };
  const read = (path: string): string => sources[path] ?? "";
  const label = (path: string): string => path.replace("/r/", "");

  test("a fully covered report passes with its totals", () => {
    const report = judgeReport(new Map([["/r/b.rs", hits({ 1: 1, 2: 1 })]]), read, label);
    expect(report).toEqual({
      ok: true,
      lines: ["2 production lines: 2 covered, 0 excluded with a reason, 0 uncovered."],
    });
  });

  test("uncovered lines, stale blocks and marker errors each fail, files in order", () => {
    const report = judgeReport(
      new Map([
        ["/r/b.rs", hits({ 1: 1, 2: 0, 3: 0 })],
        ["/r/a.rs", hits({ 2: 1 })],
      ]),
      read,
      label,
    );
    expect(report.ok).toBe(false);
    expect(report.lines).toEqual([
      "STALE     a.rs:1: every line of this coverage:off block is covered; remove the markers",
      "MARKER    a.rs: line 4: coverage:on without a coverage:off above it",
      "UNCOVERED b.rs: 2 line(s): 2-3",
      "4 production lines: 1 covered, 1 excluded with a reason, 2 uncovered.",
    ]);
  });

  test("each kind of problem fails on its own", () => {
    expect(judgeReport(new Map([["/r/b.rs", hits({ 1: 0 })]]), read).ok).toBe(false);
    expect(judgeReport(new Map([["/r/a.rs", hits({ 2: 1 })]]), () => "// coverage:off — x\nfn a() {}\n// coverage:on").ok).toBe(false);
    expect(judgeReport(new Map([["/r/a.rs", hits({})]]), () => "// coverage:on").ok).toBe(false);
  });

  test("the label defaults to the report's own path", () => {
    expect(judgeReport(new Map([["/r/b.rs", hits({ 1: 0 })]]), read).lines[0]).toBe(
      "UNCOVERED /r/b.rs: 1 line(s): 1",
    );
  });

  test("an empty report does not pass", () => {
    const report = judgeReport(new Map(), read);
    expect(report.ok).toBe(false);
    expect(report.lines.at(-1)).toContain("no source file");
  });
});
