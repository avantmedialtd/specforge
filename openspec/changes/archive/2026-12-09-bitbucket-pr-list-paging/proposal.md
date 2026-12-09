# Follow BitBucket Pull-Request Pages

## Why

A BitBucket account with more than ten open authored pull requests sees only ten of them. Each workspace's list asks for a page length of 50 and reads only the first page, on the assumption that BitBucket honours the length. Ten is BitBucket's default page length, so when the server pages at its default the rest of the list sits behind a `next` link that SpecForge never follows. artifex, the recipe this poller was ported from, never relies on the page length: it follows `next` on every list.

## What Changes

- Each workspace's pull-request list follows the page's `next` link after every workspace's first page has been requested, until the workspace has 50 rows, it has had five pages, or there is no further link. A link is followed only when it points back at the official API, and the `fields` parameter is set again on it so the review fields survive whatever BitBucket does to it in its links.
- Follow-up pages are sent only within the slots the documented request budget already leaves: a refresh sends at most `2 + 7` requests, or `2 + W` when the account is in more than seven workspaces, exactly as today. The hourly detail budget's arithmetic is unchanged.
- When BitBucket honours the page length, or a workspace holds no more than one page, nothing changes: one request per workspace.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bitbucket-pull-requests`: *Authored Pull-Request Discovery* follows a workspace's `next` links within a per-refresh request bound, instead of reading only the first page.

## Impact

- `crates/openspec-app/src/bitbucket.rs`: the fetch chain, the page parser and a `next`-link rewrite, with tests.
- No wire, settings or frontend change.
