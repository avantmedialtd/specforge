## 1. Service (`openspec-app`)

- [x] 1.1 Remove the draft, freeze, operation and journal code: `github_review.rs`, `bitbucket_review.rs`, `review_action_store.rs`, and their service methods, wire types and tests
- [x] 1.2 Add `AddInlineComment`, `ReplyToThread` and `SubmitReview` to `PullRequestAction`, authorised by `authorise_action` and sent as one request each on both providers
- [x] 1.3 Refuse a line the cached detail does not show (`staleAnchor`), a reply GitHub held in a pending review (`heldPending`), and a BitBucket decision that carries a note
- [x] 1.4 Reduce `ReviewActionState` to reference, capabilities and blocking reason; drop `actionStoreCorrupt`
- [x] 1.5 Reduce the review-action invalidation to the reference, raised after every action that took effect
- [x] 1.6 Never read, write, migrate or delete `pull-request-actions.json`

## 2. Frontends

- [x] 2.1 Desktop: keep `get_review_action_state` and `act_on_pull_request` alone; remove the draft and submission commands, their capability entries and the native confirmation
- [x] 2.2 Web: `review.rs` answers the same two commands inside the trusted boundary and holds no freeze; drop the draft-sized `/api/invoke` body limit
- [x] 2.3 Terminal: remove what read the draft; it still writes nothing

## 3. Pull-request view

- [x] 3.1 Remove the Finish review sheet, the draft editor, draft cards, placement and move controls, and the Resume, Abandon, Start over and stale-recovery banners
- [x] 3.2 Post a line comment from its editor at once (`useReviewComments`), keeping the editor and its text on a refusal
- [x] 3.3 Post a thread reply at once from Files and from the thread index
- [x] 3.4 Add the Review control at the end of the tab bar with its outcome sheet (`PullRequestReviewOutcome`)
- [x] 3.5 Read the pull request again after an action here or in another window
- [x] 3.6 Prune the draft styles; update the Storybook world and stories

## 4. Verification

- [x] 4.1 Rust: fmt, clippy, tests, 100% line coverage of the two gated crates, mutants on the diff
- [x] 4.2 Frontend: lint, type check, `bun test`, production build, Storybook build
- [x] 4.3 Look at the outcome sheet, a posted comment and a posted reply in the workbench, on GitHub and BitBucket fixtures
- [x] 4.4 Update `src/CLAUDE.md`, `crates/CLAUDE.md`, `AGENTS.md` and the specs' Purposes
