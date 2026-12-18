## 1. Scan

- [x] 1.1 Raise the repository cap to 40 and follow repository pages while every repository is recent (`bitbucket-pull-requests`: *Review-Requested Pull-Request Discovery*).
- [x] 1.2 Follow reviewer query pages by page number, drop repeats, and bound extra pages at eight a scan.
- [x] 1.3 Scan every 20 minutes and set the detail budget to 250 (`bitbucket-pull-requests`: *Reviewer Scan Cadence*).

## 2. Verification

- [x] 2.1 Test paging, the bounds and the budget sum; run fmt, clippy, `cargo test --workspace`, coverage and mutation tests on the diff.
