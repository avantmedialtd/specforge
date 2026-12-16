# Waiting on You, on the Dashboard

## Why

The Dashboard is SpecForge's home, and it says nothing about pull requests. A reviewer opening SpecForge in the morning has to scan the workspace tree's pull-request rows, spread across repositories and an "Other repositories" section, to find what needs them:

- reviews they've been asked for;
- their own pull requests that came back with requested changes or failing checks.

The snapshots already hold all of this.

## What Changes

- **A "Waiting on you" card on the Dashboard.** It appears while either provider is enabled. It lists, in this fixed order:
  1. **Review requested**: pull requests awaiting the account's review, from both providers.
  2. **Changes requested**: the account's own pull requests with requested changes.
  3. **Failing checks**: the account's own pull requests whose checks fail, unless already listed above.

  Within each group, rows keep the snapshots' newest-updated-first order, GitHub before BitBucket. This is no urgency ranking, which was declined before.
- **Each row shows** the pull request's number, title, repository, provider and its Updated badge. It opens the pull request as a tree row does: the center pane on a click, its own window on the new-window gesture.
- **Quiet when there is nothing.** With nothing waiting, the card reads "Nothing waiting on you". With both providers disabled, the card is absent.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `dashboard`: a "Waiting on you" card built from the pull-request snapshots.

## Impact

- Frontend only:
  - `src/reviewQueue.ts` (pure, tested): grouping and ordering.
  - A `WaitingOnYouCard` component in `src/components/DashboardView.tsx`, reusing the tree's opening path and update badges.
  - Styles and Storybook (the `App` dashboard story's world gains review-requested and failing rows).
- No new command, request or setting. The Dashboard stays read-only: the card only navigates.
