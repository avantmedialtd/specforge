## 1. BitBucket review submission

- [x] 1.1 Send exact Markdown in `openspec-app/src/service.rs` and verify inline, reply and summary POST payloads in the scripted service tests (`pull-request-actions`: *BitBucket Submission Is Sequential and Durably Partial*).
- [x] 1.2 Record known ids in `review_action_store.rs`, match API comments in `bitbucket_review.rs` and use the match on lost writes, recovery and Resume in `service.rs`. Exercise author, placement, prior ids, incomplete reads and late arrivals in service and `bitbucket_review/tests.rs` tests (`pull-request-actions`: *BitBucket Submission Is Sequential and Durably Partial*).

## 2. Verification

- [x] 2.1 Run `cargo test -p openspec-app`, `bun run build`, workspace formatting, clippy and `cargo test --workspace`. Smoke-test submission and retries through the scripted BitBucket transport in `service.rs` to avoid publishing real reviews.
