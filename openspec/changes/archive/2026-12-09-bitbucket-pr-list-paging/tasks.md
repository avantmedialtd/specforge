## 1. Fetch chain

- [x] 1.1 Parse a pull-request page's `next` link, kept only when it points at the API root, and rewrite it with `fields` set to the encoded `REVIEW_FIELDS`, with tests.
- [x] 1.2 Follow each workspace's `next` links after every first page, until 50 rows, five pages, no link, or the refresh has sent `2 + BUDGET_WORKSPACES` requests; a failed follow-up keeps the rows so far. Tests for each stop, the order, the bound and the kept rows.

## 2. Verification

- [x] 2.1 Run the Rust tests, clippy and fmt, and the mutation gate on the diff.
