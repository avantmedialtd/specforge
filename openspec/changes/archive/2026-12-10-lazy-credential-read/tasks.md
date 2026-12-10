## 1. Resolution

- [x] 1.1 `github::resolve_credential` and `bitbucket::resolve_credential` take the stored credential as a closure, called only when the environment does not resolve; tests that the closure is not called under a complete environment and is called otherwise (a partial BitBucket pair included).
- [x] 1.2 Pass the closure at every call site: both pollers, `pull_request_read::LiveIo`, `AppService::review_resolution`, and the tests.

## 2. Configuration views

- [x] 2.1 `github_config_view_with` and `bitbucket_config_view_with` read the stored credential only when the environment does not supply one; tests with a credential store that counts reads.

## 3. Verification

- [x] 3.1 Run the Rust tests, clippy and fmt, and the mutation gate on the diff.
