# Tasks

## 1. Service

- [x] 1.1 `pull_request_actions.rs`: GitHub documents, BitBucket paths, reply reading and refusals
- [x] 1.2 `AppService::act_on_pull_request`: creation gate, thread check, one cleared request, cache drop on success
- [x] 1.3 BitBucket DELETE on the action transport and `usage_http::delete`
- [x] 1.4 Tests: protocol unit tests; service tests for both providers, refusals, uncertainty and the gate

## 2. Transports

- [x] 2.1 Tauri command, handler list, `build.rs`, the main and pull-request capabilities, window-permission tests
- [x] 2.2 Web arm in `review.rs` with its refusal envelope; server and dispatch tests

## 3. Frontend

- [x] 3.1 `actOnPullRequest`, the types, `src/pullRequestActions.ts` with tests
- [x] 3.2 Thread controls in Files and the thread index; the Merge section with in-page confirmation; tests

## 4. Verification

- [x] 4.1 Rust fmt, clippy, tests and the mutation gate; frontend tests, type check, lint and build
