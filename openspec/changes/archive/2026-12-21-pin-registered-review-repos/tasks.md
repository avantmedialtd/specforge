## 1. Scan

- [x] 1.1 Derive the registered BitBucket repositories from the registered repositories' remotes and hand them to a due scan (`bitbucket-pull-requests`: *Review-Requested Pull-Request Discovery*).
- [x] 1.2 Query them first, inside the 40, only in listed workspaces, never when hidden, and once when the listing repeats them.

## 2. Verification

- [x] 2.1 Test the order, the cap, the workspace and hidden filters and the remote rule; run fmt, clippy, `cargo test --workspace`, coverage and mutation tests on the diff.
