## Context

BitBucket has no cross-repository "pull requests I review" endpoint, so the scan lists each workspace's recently updated repositories and sends one reviewer query per repository. Its limits were 15 repositories, one page each, every 10 minutes. The hourly budget assumed `W + 15` requests a scan: `280 + 45 + 60 × 9 + 6 × 22 = 997` of BitBucket's 1,000.

## Goals / Non-Goals

**Goals:** reach more repositories, read a list that arrives in short pages, and keep the worst case inside 1,000 requests an hour.

**Non-Goals:** a setting for the limits; a notice when the cap is reached; pinning repositories that already hold a listed row.

## Decisions

- **40 repositories, 8 extra pages, every 20 minutes, detail budget 250.** A scan sends at most `W + 40 + 8`. With seven workspaces: `250 + 45 + 60 × 9 + 3 × 55 = 1,000`. Keeping the 10-minute cadence would leave the detail reads 85 requests an hour, too few for reviewing.
- **Extra pages share one bound.** First pages are never held back; the eight are spent in scan order, repository listings first.
- **A repository listing stops at the first page holding a repository outside the window.** The listing is newest first, so later pages are older.
- **Reviewer pages are built by page number.** The `next` link only says another page exists. A link that dropped `q` would list pull requests the account does not review, and review-requested rows authorise approving.
- **Repeats are dropped.** A list can move between two page requests; a repository is queried once and a pull request listed once.

## Risks / Trade-offs

- A new review request appears up to 20 minutes late. A manual credential change or a non-ok snapshot still scans at once.
- An account with more than 40 repositories active in 30 days is still cut off, silently.
- Whether this cap caused the reported disappearance was not confirmed against the reporter's account.
