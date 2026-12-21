## Context

BitBucket has no cross-repository "pull requests I review" endpoint, so the scan sends one reviewer query per repository, bounded at 40 a scan by the hourly request budget (`wider-bitbucket-reviewer-scan`). It chose those 40 by repository activity alone, which says nothing about where the user reviews.

## Goals / Non-Goals

**Goals:** a pull request awaiting review in a registered repository is always found; the request budget is untouched.

**Non-Goals:** covering every repository of a large workspace (a rotating sweep of the tail); a setting to pin other repositories; a notice when the cap is reached.

## Decisions

- **Registered repositories go first, inside the 40.** They are the repositories the user works in. Counting them inside the cap keeps the worst case at `W + 40 + 8` requests, so no budget figure moves.
- **They need no listing and no window.** The scan already knows their names, so a registered repository is queried even when it was last updated more than 30 days ago.
- **Names come from the registered repositories' remotes**, read through the watcher's memo (`git remote -v` once a repository), by the same agreement rule as row placement: a BitBucket host, or an SSH alias on an unrecognised host.
- **Only a listed workspace's.** A name is sent only when its owner is a workspace the account listed in this refresh, so an SSH alias of another host's repository is queried only if its owner happens to be one of the account's own BitBucket workspaces; a 403 or 404 there skips it as any repository's does.
- **Hidden repositories stay out**, and a registered repository the listing names again is queried once.

## Risks / Trade-offs

- An account with more than 40 registered BitBucket repositories scans only the first 40 in registry order, and none by activity.
- A review request in a repository that is neither registered nor among the most active is still missed, silently. A rotating sweep would close that; it needs scan state kept across refreshes and is left for a later change.
