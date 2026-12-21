# Pin Registered Repositories in the BitBucket Reviewer Scan

## Why

The reviewer scan queries the 40 most recently updated repositories across the account's workspaces. In a workspace with more active repositories than that, a pull request awaiting the user's review never appears, even when its repository is a workspace registered in SpecForge. Reported case: a repository ranked 153rd by activity in its workspace, registered locally, whose open review request was never listed.

## What Changes

- The scan queries the BitBucket repositories of the registered workspaces first, whatever their activity or last update, and only then fills the rest of its 40 from the activity listing.
- A registered repository is taken from the remotes of the registered repositories, by the rule that already places a pull request's row under its repository. It is queried only in a workspace the account listed, and never when hidden.
- The 40-repository cap, the page bounds, the cadence and the hourly budget are unchanged.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `bitbucket-pull-requests`: review-requested discovery queries registered repositories before recently active ones.

## Impact

Changes `crates/openspec-app/src/bitbucket.rs` and the poller's spawn in `service.rs`. No new endpoint, setting, dependency or credential use, and no more requests a scan. A repository that is neither registered nor among the most active is still not scanned.
