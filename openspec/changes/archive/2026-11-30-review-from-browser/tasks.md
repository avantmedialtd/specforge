# Tasks

## 1. Shared service layer (`openspec-app`)

- [x] 1.1 Move `confirmation_text` to `openspec_app::review_actions` as a public function, with its tests
- [x] 1.2 Move `EVENT_REVIEW_ACTION_CHANGED` to `openspec_app::events` and add `action_envelope`, with tests of the name and both payload shapes

## 2. Desktop shell (`specforge`)

- [x] 2.1 Use the moved words and envelope; keep the native confirmation, its tests and the `types.ts` name check passing

## 3. Web transport (`specforge-web`)

- [x] 3.1 `review.rs`: the seven shared review-action commands on the blocking pool
- [x] 3.2 Pending confirmations (one per pull request, 32 in all, 10 minutes, one shot) and `prepare_review_submission` / `confirm_review_submission` / `cancel_review_submission`
- [x] 3.3 The boundary: allowlist trust mode and a present `Origin`, else 403 before any service call; the non-loopback startup warning says review actions are off
- [x] 3.4 Structured refusals in the error envelope (`{ error, refusal }`)
- [x] 3.5 `review-action-changed` on the SSE stream through `action_envelope`
- [x] 3.6 Rewrite the tests that pinned review actions as absent: the commands answer on a loopback bind, refuse on a non-loopback bind and without `Origin`; credential setters stay unknown; `submit_review` stays unknown; module docs updated
- [x] 3.7 The login allow-list holds any request carrying a proxy's headers, whatever `Host` it names, with tests
- [x] 3.8 `/api/invoke` takes a body the size of the largest draft, with a test

## 4. Frontend (`src/`)

- [x] 4.1 `api.ts`: drop the desktop gate from the seven shared wrappers and the listener; add the three web-only wrappers; `webInvoke` throws a structured refusal
- [x] 4.2 `usePullRequestActions`, the editor provider gate, the header control and the sheet stop gating on the host
- [x] 4.3 `useReviewDraftEditor`: the browser's prepare / in-page confirmation / confirm-or-cancel path; `confirmation` and `answerConfirmation` on the editor context
- [x] 4.4 `PullRequestReviewComposer`: the in-page confirmation region, with styles in `base.css`
- [x] 4.5 `types.ts`: `ReviewConfirmationRequest`
- [x] 4.6 Rewrite the tests that pinned the browser as composer-less; add tests for the in-page confirmation (accept, cancel, refusal at prepare, refusal at confirm)
- [x] 4.7 `src/CLAUDE.md`: the review commands' transport rule
- [x] 4.8 Review fixes: an early close declines the submission, the form locks while submitting, a refused state read is worded, focus after the question, dev diagnostics redact drafts, and the Tailscale Serve setting discloses reviewing

## 5. Specs and copy

- [x] 5.1 Spec deltas for the six modified capabilities
- [x] 5.2 `README.md`, the npm package description and the marketing site copy

## 6. Verification

- [x] 6.1 `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test` (under `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME`)
- [x] 6.2 `bun run lint`, type-check, `bun test`; the site's tests if its copy changed
- [x] 6.3 `cargo mutants --in-diff` against `origin/master`
- [x] 6.4 The browser composer seen in the real bundle at phone size up to the confirmation and its Cancel, with the review commands answered by a test harness (no real review posted without the owner's say)
