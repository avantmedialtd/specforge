## 1. Decisions

- [x] 1.1 `src/reviewQueue.ts` (pure, tested): the three groups from both snapshots (review requested; own with `review.changesRequested > 0`; own with `checks === "failing"` not already listed), snapshot order, GitHub before BitBucket, stale marking, empty and absent states (`dashboard`: *Waiting on You*).

## 2. Card

- [x] 2.1 `src/components/DashboardView.tsx`: a `WaitingOnYouCard` reading the snapshots `App` already holds (pass them down), rows opening through the tree's opening path (`handlePullRequestClick` equivalents: center pane, new-window gesture), the update badge from `src/pullRequestUpdates.ts`, escaped titles; styles from existing tokens.

## 3. Stories and verification

- [x] 3.1 Storybook: the dashboard with all three groups, with nothing waiting, and with providers disabled (`.storybook/world/`).
- [x] 3.2 `bun run build`, `bun run lint`, `bun test`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`.
- [x] 3.3 Visual check in Storybook at desktop and phone widths; opening a row from the card.

## 4. Review fixes

- [x] 4.1 **Post-review correction to 1.1/2.1:** the card followed each snapshot's status, which reads `disabled` until the first poll lands, so a cold start showed no card and a signed-out provider read "Nothing waiting on you". `reviewQueue` now takes App's provider flags and gives each provider a state (off, checking, signedOut, unavailable, listed with stale/partial); the card shows the tree's provider lines (with its way to Settings › Integrations), and words the quiet note only for providers listed fresh and in full.
- [x] 4.2 The card renders above the empty state when no workspace is registered and when the Dashboard read fails (story `DashboardNoWorkspaces`).
- [x] 4.3 Spec delta: MODIFIED *Dashboard Section Order* (the card between today's progress and today's ships) and *Read-Only Operation* (navigation to a change, a pull request or Settings); the ADDED requirement states the provider-state rules.
- [x] 4.4 BitBucket "review requested" excluding rows the account already reviewed: not done. `PullRequestSummary` carries only aggregate review counts (`summarize_review` in `crates/openspec-app/src/bitbucket.rs` counts every non-author participant), never the account's own decision, so the card cannot tell. Left as a follow-up.
- [x] 4.5 Focus stays on a row a poll moves (`data-queue-key`, layout effect; story `DashboardPollMovesRows`), a Draft marker in the meta line, no `aria-disabled` on an inert row, `role="list"` on the lists, group headings named "Review requested, 3".

