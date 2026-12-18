# Wider BitBucket Reviewer Scan

## Why

The reviewer scan queried only the 15 most recently updated repositories and one page of each. In an account with more active repositories, a pull request awaiting review dropped out of the tree and the Dashboard, with no notice, as soon as its repository slipped to 16th place.

## What Changes

- The scan keeps up to 40 repositories instead of 15, and follows a repository listing's further pages while every repository on a page is inside the 30-day window.
- A reviewer query follows further pages, up to five a repository, built by page number so the filter is never taken from a `next` link. A repository or pull request that a moving list repeats is kept once.
- Pages past a first one are bounded at eight a scan.
- To stay inside BitBucket's 1,000 requests an hour, a scan is due every 20 minutes instead of 10, and the hourly detail budget drops from 280 to 250.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `bitbucket-pull-requests`: wider, paged review-requested discovery and a slower scan cadence.

## Impact

Changes `crates/openspec-app/src/bitbucket.rs` only. No new endpoint, setting, dependency or credential use. A new review request can take up to 20 minutes to appear, where it took 10.
