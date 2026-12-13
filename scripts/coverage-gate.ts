#!/usr/bin/env bun
/**
 * coverage-gate — fail unless every production line is covered or excused.
 *
 * Reads an lcov report (from `cargo llvm-cov --lcov`) and the sources it
 * names, and holds them to one rule: a line the tests never run is either
 * production code that needs a test, or it sits inside an exclusion that says
 * in writing why no test can run it.
 *
 * WHY A SCRIPT RATHER THAN `--fail-under-lines 100`
 *   Some lines cannot be run by a test: the one real HTTPS request, the wall
 *   clock, a poller that never returns, code compiled only on another
 *   platform. Rust's `#[coverage(off)]` is unstable, and cargo-llvm-cov can
 *   only ignore whole files, so a bare threshold would force either a nightly
 *   toolchain or a number below 100 that hides new gaps behind old ones. This
 *   gate keeps the number at 100 and makes every exception visible where the
 *   code is, with its reason, the way `.cargo/mutants.toml` does for mutants.
 *
 * WHAT IS MEASURED
 *   Production lines. An item behind `#[cfg(test)]` — a test module, a
 *   test-only helper — is exempt: an uncovered line there is an assertion
 *   helper's failure arm, which runs only when a test fails.
 *
 * EXCLUSIONS
 *       // coverage:off — <why no test can run this>
 *       ...
 *       // coverage:on
 *
 *   The reason is mandatory, a block must be closed, and blocks do not nest.
 *   An exclusion must also earn its place, as `#[expect]` must: a block whose
 *   every instrumented line is in fact covered fails the gate, so an exclusion
 *   cannot outlive the gap it was written for. A block with no instrumented
 *   line at all (code compiled out on the platform that produced the report)
 *   is left alone.
 *
 * Usage:
 *   cargo llvm-cov -p openspec-core -p openspec-app --lcov --output-path lcov.info
 *   bun scripts/coverage-gate.ts lcov.info
 */
import { readFileSync } from "node:fs";
import { relative, resolve } from "node:path";

/** Hit counts by 1-based line number, for one source file. */
export type LineHits = Map<number, number>;

/** An inclusive range of 1-based line numbers. */
export interface Range {
  start: number;
  end: number;
}

export interface Exclusion extends Range {
  reason: string;
}

export interface SourceScan {
  testRanges: Range[];
  exclusions: Exclusion[];
  /** Malformed markers, each as `line N: what is wrong`. */
  errors: string[];
}

export interface FileVerdict {
  /** Uncovered production lines outside every exclusion. */
  uncovered: number[];
  /** Exclusions whose instrumented lines are all covered. */
  stale: Exclusion[];
  errors: string[];
  /** Instrumented production lines, excluded ones included. */
  measured: number;
  /** Instrumented production lines inside an exclusion. */
  excluded: number;
}

/**
 * Parses an lcov report into hit counts per source file. A line reported more
 * than once (lcov allows it) keeps its highest count.
 */
export function parseLcov(text: string): Map<string, LineHits> {
  const files = new Map<string, LineHits>();
  let current: LineHits | null = null;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line.startsWith("SF:")) {
      const path = line.slice(3);
      current = files.get(path) ?? new Map<number, number>();
      files.set(path, current);
    } else if (line === "end_of_record") {
      current = null;
    } else if (line.startsWith("DA:") && current) {
      const [number, hits] = line.slice(3).split(",");
      const n = Number(number);
      const count = Number(hits);
      if (Number.isInteger(n) && Number.isFinite(count)) {
        current.set(n, Math.max(current.get(n) ?? 0, count));
      }
    }
  }
  return files;
}

const CFG_TEST = /^\s*#\[cfg\((test|all\(\s*test\b)/;
const OFF = /^\s*\/\/\s*coverage:off\b(.*)$/;
// Anywhere on the line: rustfmt moves a comment that follows a match's last arm
// onto the closing brace's line, as `} // coverage:on`.
const ON = /\/\/\s*coverage:on\b/;

function indentOf(line: string): string {
  return /^\s*/.exec(line)?.[0] ?? "";
}

/**
 * Where the item starting on line `start` (0-based) ends, 0-based inclusive.
 * Relies on rustfmt, which CI enforces: a braced item closes on a line holding
 * only `}` at the indentation the item opened with.
 */
function itemEnd(lines: string[], start: number): number {
  const first = lines[start] ?? "";
  const trimmed = first.trimEnd();
  if (trimmed.endsWith(";") || (trimmed.includes("{") && trimmed.endsWith("}"))) {
    return start;
  }
  const indent = indentOf(first);
  for (let i = start + 1; i < lines.length; i++) {
    const line = (lines[i] ?? "").trimEnd();
    if (line === `${indent}}` || line === `${indent}};` || line === `${indent});`) {
      return i;
    }
    // A bodiless item whose signature wrapped: `fn f(\n    a: A,\n) -> B;`.
    if (line.startsWith(`${indent})`) && line.endsWith(";")) {
      return i;
    }
  }
  return lines.length - 1;
}

/** Finds the test-only items and the exclusion blocks of one source file. */
export function scanSource(source: string): SourceScan {
  const lines = source.split("\n");
  const testRanges: Range[] = [];
  const exclusions: Exclusion[] = [];
  const errors: string[] = [];
  let open: { start: number; reason: string } | null = null;
  let testEnd = -1;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";

    if (i > testEnd && CFG_TEST.test(line)) {
      // Skip the item's remaining attributes and doc comments.
      let item = i + 1;
      while (item < lines.length && /^\s*(#\[|\/\/)/.test(lines[item] ?? "")) {
        item++;
      }
      testEnd = itemEnd(lines, Math.min(item, lines.length - 1));
      testRanges.push({ start: i + 1, end: testEnd + 1 });
      continue;
    }
    if (i <= testEnd) {
      continue;
    }

    const off = OFF.exec(line);
    if (off) {
      const reason = (off[1] ?? "").replace(/^[\s:—–-]+/, "").trim();
      if (open) {
        errors.push(`line ${i + 1}: coverage:off inside the block opened on line ${open.start}`);
        continue;
      }
      if (reason.length === 0) {
        errors.push(`line ${i + 1}: coverage:off needs a reason on the same line`);
      }
      open = { start: i + 1, reason };
    } else if (ON.test(line)) {
      if (open) {
        exclusions.push({ start: open.start, end: i + 1, reason: open.reason });
        open = null;
      } else {
        errors.push(`line ${i + 1}: coverage:on without a coverage:off above it`);
      }
    }
  }
  if (open) {
    errors.push(`line ${open.start}: coverage:off is never closed by coverage:on`);
  }
  return { testRanges, exclusions, errors };
}

function within(ranges: Range[], line: number): boolean {
  return ranges.some((range) => line >= range.start && line <= range.end);
}

/** Holds one file's hit counts to the rule. */
export function judgeFile(hits: LineHits, scan: SourceScan): FileVerdict {
  const uncovered: number[] = [];
  let measured = 0;
  let excluded = 0;
  const seen = new Map<Exclusion, { lines: number; missed: number }>();

  for (const [line, count] of [...hits].sort((a, b) => a[0] - b[0])) {
    if (within(scan.testRanges, line)) {
      continue;
    }
    measured++;
    const exclusion = scan.exclusions.find((e) => line >= e.start && line <= e.end);
    if (exclusion) {
      excluded++;
      const tally = seen.get(exclusion) ?? { lines: 0, missed: 0 };
      tally.lines++;
      if (count === 0) {
        tally.missed++;
      }
      seen.set(exclusion, tally);
    } else if (count === 0) {
      uncovered.push(line);
    }
  }

  const stale = scan.exclusions.filter((exclusion) => {
    const tally = seen.get(exclusion);
    return tally !== undefined && tally.lines > 0 && tally.missed === 0;
  });
  return { uncovered, stale, errors: scan.errors, measured, excluded };
}

/** Collapses sorted line numbers into `12-15, 20` form. */
export function formatRanges(lines: number[]): string {
  const parts: string[] = [];
  let start: number | null = null;
  let previous = 0;
  for (const line of lines) {
    if (start === null) {
      start = line;
    } else if (line !== previous + 1) {
      parts.push(start === previous ? `${start}` : `${start}-${previous}`);
      start = line;
    }
    previous = line;
  }
  if (start !== null) {
    parts.push(start === previous ? `${start}` : `${start}-${previous}`);
  }
  return parts.join(", ");
}

export interface Report {
  ok: boolean;
  lines: string[];
}

/**
 * Judges every file of a report. `read` returns a file's source; `label`
 * turns the report's path into the one to print.
 */
export function judgeReport(
  files: Map<string, LineHits>,
  read: (path: string) => string,
  label: (path: string) => string = (path) => path,
): Report {
  const lines: string[] = [];
  let measured = 0;
  let excluded = 0;
  let uncovered = 0;
  let problems = 0;

  for (const path of [...files.keys()].sort()) {
    const hits = files.get(path);
    if (!hits) {
      continue;
    }
    const verdict = judgeFile(hits, scanSource(read(path)));
    measured += verdict.measured;
    excluded += verdict.excluded;
    uncovered += verdict.uncovered.length;
    const name = label(path);
    if (verdict.uncovered.length > 0) {
      problems++;
      lines.push(
        `UNCOVERED ${name}: ${verdict.uncovered.length} line(s): ${formatRanges(verdict.uncovered)}`,
      );
    }
    for (const exclusion of verdict.stale) {
      problems++;
      lines.push(
        `STALE     ${name}:${exclusion.start}: every line of this coverage:off block is covered; remove the markers`,
      );
    }
    for (const error of verdict.errors) {
      problems++;
      lines.push(`MARKER    ${name}: ${error}`);
    }
  }

  const covered = measured - excluded - uncovered;
  lines.push(
    `${measured} production lines: ${covered} covered, ${excluded} excluded with a reason, ${uncovered} uncovered.`,
  );
  if (files.size === 0) {
    lines.push("The report names no source file; refusing to pass an empty report.");
    return { ok: false, lines };
  }
  return { ok: problems === 0, lines };
}

function main(argv: string[]): number {
  const reportPath = argv[0];
  if (!reportPath) {
    console.error("usage: bun scripts/coverage-gate.ts <lcov file>");
    return 2;
  }
  const root = process.cwd();
  const report = judgeReport(
    parseLcov(readFileSync(reportPath, "utf8")),
    (path) => readFileSync(resolve(root, path), "utf8"),
    (path) => relative(root, resolve(root, path)),
  );
  for (const line of report.lines) {
    console.log(line);
  }
  if (!report.ok) {
    console.log(
      "\nCover each line with a test, or wrap it in `// coverage:off — <reason>` … `// coverage:on` if no test can run it.",
    );
  }
  return report.ok ? 0 : 1;
}

if (import.meta.main) {
  process.exit(main(process.argv.slice(2)));
}
