# Keep Reviewed BitBucket Pull Requests Listed

## Why

A BitBucket pull request the reader approved left the Dashboard's "Waiting on you" card while it was still open and still assigned to them. A reviewer who has responded still follows the pull request until it merges, as BitBucket's own list does, and finding it meant searching for it again.

## What Changes

- "Waiting on you" lists every pull request a snapshot lists as awaiting the account's review, whatever the account's own response. The rule that skipped a BitBucket row the account approved is removed.
- The `viewerApproved` field that rule read is removed from the review summary on both sides of the wire.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `dashboard`: a review-requested pull request stays under Review requested after the account approves it or requests changes.

## Impact

Changes `src/reviewQueue.ts`, `src/types.ts` and the review summary in `openspec-app` (`pull_requests.rs`, `bitbucket.rs`). No new request, setting, dependency or credential use; GitHub rows and the terminal are unaffected.
