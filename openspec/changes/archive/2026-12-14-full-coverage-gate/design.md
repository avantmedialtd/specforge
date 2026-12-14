## Context

`openspec-core` and `openspec-app` are the only crates the mutation gate
covers, for reasons recorded in `.cargo/mutants.toml`: the shells need the
gitignored `dist/` at compile time and are thinly tested. The gate is
incremental (changed lines per push). There is no coverage measurement.

Baseline at the start of the change, both crates' tests running:

| | Uncovered production lines |
|---|---|
| `openspec-app` | 1,362 |
| `openspec-core` | 296 |
| Both, of 19,245 | 1,658 |

The first full mutation sweep of the same tree missed 125 mutants and timed out
on 6, with an eighth of the mutants unswept because the test baseline failed at
random on the runner (see the proposal).

## Goals / Non-Goals

**Goals**

- Every production line of the two crates is run by a test or excused in
  writing, and CI fails the push that breaks this.
- Every mutant in scope is caught or excluded in writing, and CI notices within
  a day when that stops being true.
- An exception is visible where the code is and cannot outlive its reason.

**Non-Goals**

- The shell crates and the TypeScript frontend.
- Region or branch coverage as a gate. Mutation testing already checks that
  each branch's outcome is asserted, which is the stronger form of that.
- A full mutation sweep on every push.

## Decisions

### A script reads the lcov report; no threshold flag

`cargo llvm-cov --fail-under-lines 100` cannot express "except this line, for
this reason": the tool ignores whole files only, and Rust's `#[coverage(off)]`
is unstable. `scripts/coverage-gate.ts` reads the lcov report and the sources
and applies the rule itself.

*Rejected: a nightly toolchain with `#[cfg_attr(coverage_nightly, coverage(off))]`.*
It ties a gating job to an unstable feature and a pinned nightly, and the
attribute carries no reason and no staleness check.

*Rejected: a threshold below 100.* A number like 98.5 passes a push that adds an
untested function as long as the total holds; it hides new gaps behind old ones.

### Exclusions are comments in the source, and must earn their place

```
// coverage:off — the one real HTTPS request; every decision it feeds is made
// in `fetch_snapshot_with`, tested over an injected transport
fn send(...) { ... }
// coverage:on
```

The reason is mandatory on the marker line, blocks do not nest and must close.
A block whose instrumented lines are all covered fails the gate, mirroring
`#[expect]` and oxlint's unused-directive rule. A block with no instrumented
line (code compiled out on the reporting platform) is left alone.

*Rejected: a central exclusion file keyed by line or function, like
`.cargo/mutants.toml`.* Line numbers rot on every edit, and function names
cannot excuse one arm of a function. A comment travels with the code.

### Test-only items are exempt

A line under `#[cfg(test)]` that never runs is almost always a helper's failure
arm, which runs only when a test fails. The script finds such items textually:
the attribute, then the item to its closing brace at the same indentation.
That relies on `rustfmt`, which CI already enforces.

*Rejected: parsing Rust properly (syn via a Rust binary).* More machinery than
the rule needs; the textual scan is unit-tested and formatting is gated.

### Linux CI is the authority

Coverage of platform-conditional code differs by platform. The gate runs on the
Linux runner; a local macOS run is a close preview, not the verdict. Code
compiled only on macOS or Windows is not instrumented on Linux, so it needs no
marker there and its marker (if any) is never judged stale.

### The full sweep is nightly, sharded, and skips an unchanged tree

About 4,500 mutants at roughly five seconds each is several runner-hours.
Eight round-robin shards bring a sweep to about an hour of wall clock.
Round-robin, because slice sharding would put a whole expensive file in one
shard. A `plan` job fingerprints what a verdict depends on (the two crates,
`.cargo/mutants.toml`, `Cargo.lock`, the root manifest, the workflow) and skips
the shards when that fingerprint has a green sweep on record; the record is an
Actions cache entry written only after every shard passed.

*Rejected: a full sweep on every push.* Hours of runners per push, for a verdict
the changed-lines gate already gives on the lines that changed.

*Rejected: no scheduled sweep, in-diff only.* That is today's arrangement, and
it is how a cancelled or timed-out run leaves survivors nobody sees again.

### Coverage and mutation exclusions stay separate

A function excluded from mutation testing is often, but not always, uncoverable
(`<impl Display for` is excluded as unkillable noise yet is covered). The two
lists answer different questions and are kept in the two places their tools
read.

## Risks / Trade-offs

- **A timing-dependent line makes the coverage gate flaky.** → Such a line is
  covered deterministically (a suspended-at-the-boundary seam, as
  `recompute_gate`) or excluded with that reason; never left to chance.
- **The textual `#[cfg(test)]` scan misreads an unusual item.** → It is
  unit-tested for the shapes rustfmt emits, and a misread can only exempt or
  include lines visibly: the gate prints totals and every uncovered range.
- **A nightly failure has no push to blame.** → The job summary lists the
  survivors; the fix is an assertion or a reasoned exclusion, as for the
  per-push gate.
- **The green-sweep record is a cache entry and can be evicted.** → Eviction
  only costs a redundant sweep; it can never pass an unswept tree.
- **Exclusions become the easy way out.** → Each needs a reason a reviewer can
  read in the diff, and the mutation gate independently mutates every line a
  shallow test merely executes.
