# Full Coverage Gate

## Why

The two headless crates carry the product's logic, and the test suite's reach
over them is measured only in part. Mutation testing gates the lines each push
changes, but a mutant that starts surviving on a line nobody touched is never
seen again, and the last full sweep is a dated table in `README.md` that calls
its survivors "a backlog". Line coverage is not measured at all: at the start of
this change 1,658 of 19,245 production lines in `openspec-core` and
`openspec-app` were run by no test, 810 of them in the review-action state
machine that posts to a pull request on the user's behalf.

The aim is a suite with no known hole: every production line run by a test,
every mutant of it caught, and both held there by continuous integration rather
than by a one-off effort.

## What Changes

- **A line-coverage gate at 100%.** A new CI job measures `openspec-core` and
  `openspec-app` with `cargo llvm-cov` and fails on any production line no test
  runs. A line no test *can* run (the one real HTTPS request, the wall clock, a
  poller that never returns) is excused only by an in-source
  `// coverage:off — <reason>` … `// coverage:on` block. The reason is
  mandatory, and a block whose lines are all covered fails the gate as stale.
- **The gaps are closed.** Tests are added for every uncovered production line,
  small seams are extracted where an I/O function hid a testable decision, and
  what remains is excluded with its reason.
- **A nightly full mutation sweep that gates.** A new scheduled workflow runs
  every mutant in scope across parallel shards and fails on any survivor or
  timeout. It skips when the in-scope tree already has a green sweep on record.
- **The surviving-mutant backlog is cleared.** Every survivor of a full sweep is
  killed by an assertion or excluded in `.cargo/mutants.toml` with a written
  reason. Survivors stop being a tolerated backlog.
- **A watcher defect that failed the test baseline at random is closed.** On
  Linux the pinned `notify` stack delivers an event with no path for a watch
  that was just removed, and the debouncer panics on it, killing its event
  thread. A sweep cannot gate on a baseline that fails at random, and the same
  panic silences file watching in the running app, so every native debouncer
  is now built over a watcher that drops such events
  (`crates/openspec-core/src/native_watch.rs`).
- The per-push changed-lines mutation gate is unchanged.

```mermaid
flowchart LR
    push[Push] --> ci[CI: fmt, clippy, test, build]
    push --> cov[Coverage gate<br/>100% of production lines]
    push --> diff[Mutants on changed lines]
    night[Nightly] --> plan{Tree already<br/>swept green?}
    plan -- no --> sweep[Full sweep, 8 shards]
    plan -- yes --> skip[Skip]
    sweep --> rec[Record green sweep]
```

## Capabilities

### New Capabilities

- `line-coverage`: the 100% line-coverage rule for the headless crates, what
  counts as a production line, how a line is excused and what keeps an excuse
  honest, and the CI job that enforces it.

### Modified Capabilities

- `mutation-testing`: adds a scheduled full sweep that fails on any survivor,
  and rewrites the local-invocation requirement, which said no scheduled sweep
  exists and that recorded survivors never fail a build.

## Impact

- `scripts/coverage-gate.ts` and its test (new); `package.json` gains a
  `coverage` script.
- `.github/workflows/ci.yml` gains the `coverage` job;
  `.github/workflows/mutants-full.yml` is new. `mutants.yml` is untouched.
- `crates/openspec-core` and `crates/openspec-app`: new tests throughout, a few
  behaviour-preserving seams, and `coverage:off` blocks around real I/O.
  `.cargo/mutants.toml` gains or loses exclusions as survivors are resolved.
  `crates/openspec-core/src/native_watch.rs` is new; `watcher.rs`,
  `document_watch.rs` and `repo_monitor.rs` build their debouncers through it.
- `README.md`, `CLAUDE.md`: commands and the testing section.
- **Not in scope:** the `notify` and `notify-debouncer-full` versions stay
  pinned. The three frontend crates (`specforge`, `specforge-tui`,
  `specforge-web`) and the TypeScript frontend are neither measured nor mutated
  by this change. They stay covered by ordinary tests; bringing them under the
  same gates is later work. No product behaviour changes.
