## Context

`reviewQueue` builds the card from the snapshots' `reviewRequested` rows. Commit 7e2a981 added `ReviewSummary.viewer_approved`, set by the BitBucket reviewer scan, and a filter that dropped a row once it was true. The workspace tree never read the field: it lists every `reviewRequested` row.

## Goals / Non-Goals

**Goals:** a reviewed BitBucket pull request stays on the card while BitBucket lists it; the card and the tree agree again.

**Non-Goals:** changing the reviewer query, GitHub's list, or how a row shows its review counts.

## Decisions

- **Remove the filter rather than add a setting.** The requirement already says the group is "the pull requests each snapshot lists as awaiting the account's review"; the filter was the exception.
- **Remove `viewer_approved` with it.** Nothing else reads it, and a wire field with no reader drifts. The row's review cell already shows the approvals.

## Risks / Trade-offs

- The card can no longer reach "Nothing waiting on you" while an approved pull request stays open. That is the requested behaviour.
- The tree's rows come from the same list with no filter, so a row missing there after a review would mean BitBucket's reviewer query stopped returning it. That could not be reproduced here and is not changed.
