## 1. Coverage gate

- [x] 1.1 Write `scripts/coverage-gate.ts`: parse lcov, exempt `#[cfg(test)]` items, honour `coverage:off` blocks, fail on uncovered lines, stale blocks and malformed markers (`line-coverage`: *Full line coverage of the headless crates*, *Reasoned coverage exclusions*)
- [x] 1.2 Test it in `scripts/coverage-gate.test.ts`
- [x] 1.3 Add the `coverage` script to `package.json` and the `coverage` job to `.github/workflows/ci.yml` (`line-coverage`: *Coverage gate in continuous integration*)

## 2. Full mutation sweep

- [x] 2.1 Add `.github/workflows/mutants-full.yml`: nightly and dispatch, eight round-robin shards, fingerprint skip, green-sweep record (`mutation-testing`: *Scheduled full sweep*)
- [x] 2.2 Run a first sweep on the branch and collect the survivors and timeouts

## 3. Close the coverage gaps

- [x] 3.1 `crates/openspec-core/src/`: test or excuse every uncovered production line
- [x] 3.2 `crates/openspec-app/src/service.rs`: test or excuse every uncovered production line
- [x] 3.3 The rest of `crates/openspec-app/src/`: test or excuse every uncovered production line
- [x] 3.4 Coverage job green on the Linux runner

## 4. Clear the surviving mutants

- [x] 4.1 Kill or exclude (with a written reason in `.cargo/mutants.toml`) every survivor and timeout of the first sweep
- [ ] 4.2 Mutation-test the lines this change added or touched
- [x] 4.4 Build every native debouncer over a watcher that drops path-less events (`crates/openspec-core/src/native_watch.rs`), so the Linux test baseline no longer dies at random
- [ ] 4.3 Full sweep green on the branch; remove the temporary branch trigger from `mutants-full.yml`

## 5. Documentation

- [ ] 5.1 `README.md`: command table, testing section, the recorded sweep table (`mutation-testing`: *Local invocation and recorded baseline*)
- [x] 5.2 `CLAUDE.md`: command table and conventions

## 6. Verification

- [ ] 6.1 `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [ ] 6.2 `bun run lint`, `bun test`, `bun run build`
- [ ] 6.3 `bun run coverage` passes locally; CI, Coverage and the full sweep green on the pushed branch
