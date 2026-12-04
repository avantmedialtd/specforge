## 1. The per-file decision

- [x] 1.1 Add `eager_alone` to `crates/openspec-core/src/diff.rs` and export it
- [x] 1.2 Test it at both per-file limits and past both cumulative totals

## 2. Pull-request detail

- [x] 2.1 `assemble` decides its files with `eager_alone`
- [x] 2.2 Update the detail tests that relied on the line total, and add one for a small file after a spent total

## 3. Documentation and verification

- [x] 3.1 Update the `diff.rs` entry in `crates/CLAUDE.md` and the comments that name the pull request's budgets
- [x] 3.2 `cargo fmt`, `cargo clippy`, `cargo test`, mutation test of the diff
