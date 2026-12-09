## Context

`fetch_snapshot_with` sends `GET /2.0/user`, the workspace listing (followed through `next`, at most five pages) and one `GET /2.0/workspaces/{ws}/pullrequests/{account}?…&pagelen=50` per workspace, reading only its `values`. A user reports seeing exactly ten pull requests: BitBucket's default page length. The account available to the session holds one open pull request, so the server's handling of `pagelen` on this endpoint for a long list could not be observed directly; the fix does not depend on it.

## Goals / Non-Goals

**Goals:** list up to 50 open authored pull requests per workspace whatever page length BitBucket answers with; keep the hourly detail budget's arithmetic true.

**Non-Goals:** listing more than 50 per workspace; changing the refresh floor, the detail budget or the documented workspace count.

## Decisions

### D1. Two phases: every first page, then follow-ups

All first pages are requested first, as today, so every workspace is represented before any spare request goes to a long list. Follow-ups then run per workspace, in workspace order.

### D2. Follow-ups spend only the slots the budget already counts

The detail budget assumes a refresh sends at most `2 + W` requests for the documented `W = BUDGET_WORKSPACES = 7`. A follow-up page is sent only while the refresh has sent fewer than `2 + BUDGET_WORKSPACES` requests, so a refresh sends at most `max(2 + BUDGET_WORKSPACES, 2 + W)`: never more than today's bound for an account within the documented count, and never more than today's `2 + W` beyond it. A one-workspace account can take all four follow-ups it needs to reach 50 rows at ten a page. Alternatives rejected: a fixed five pages per workspace would make the poller's worst case `2 + 5W`, past the hourly limit at the 60-second floor; raising the floor would slow every account to serve a few.

### D3. Stop at 50 rows or five pages

Five pages of ten is the 50 rows the list was always meant to hold. A counted loop bounds the chain, as the workspace listing's does, so a malformed `next` chain cannot loop.

### D4. Follow only official links, and set `fields` again

A `next` link is followed with the credential attached, so, as for the workspace listing, only a link beginning with the API root is kept. artifex re-applies `fields` to every `next` link because BitBucket may drop, echo or mis-encode it there; the follow-up URL has any `fields` parameter removed and the encoded `REVIEW_FIELDS` appended. `state`, `sort` and `pagelen` are left as the server wrote them.

### D5. A failed follow-up keeps what was listed

A follow-up that fails, is refused or does not parse ends that workspace's follow-ups and keeps its rows so far; the refresh still succeeds. Failing the whole refresh over a second page would hide rows the first page listed. A follow-up answering 429 ends every remaining follow-up of the refresh as well, so a limited server is not asked again until the next refresh.

## Risks / Trade-offs

- An account in many workspaces with long lists still sees at most one page per workspace past seven workspaces. Accepted: that is today's behaviour, and the budget forbids more at the floor.
- A follow-up 429 is not turned into a `Retry-After` deferral. Accepted: the rows already listed are fresh, and the next refresh's first-page requests meet the limit and defer as they do today.
