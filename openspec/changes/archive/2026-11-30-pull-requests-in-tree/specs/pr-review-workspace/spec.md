## REMOVED Requirements

### Requirement: Provider-Panel Triage

**Reason**: The GitHub and BitBucket panels are removed, and with them their sections, header totals, collapse controls, filter toggle and worktree gesture.

**Migration**: A listed pull request is a row of the workspace tree. Its number, its open gestures and the highlight of the pull request currently shown, matched ignoring case, are specified by the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability. A top-level row's pull-request count replaces the header totals, and the row's place under its branch replaces the worktree gesture. The Files navigator's path search and review filters are unchanged (see *Review-Aware File Navigation*).

### Requirement: Provider-Panel Status Filters

**Reason**: The status filter narrowed one flat list in a panel. The panels are removed and the filter is not rebuilt: the tree's rows are already split by repository and branch.

**Migration**: None. Each signal the filter selected on (failing checks, a conflict, a draft) is shown on the pull request's row, and a review-requested GitHub row carries a "Review" tag (see the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability).

### Requirement: Optional Provider-Panel Filter Controls

**Reason**: The filter controls belonged to the panels' status filter, which is removed.

**Migration**: None. The tree offers no filter over its pull-request rows (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability).

### Requirement: Accessible Provider-Panel Filter Toggle

**Reason**: The filter toggle sat in a panel's heading and is removed with the panel and its filter.

**Migration**: None. No control replaces it.

### Requirement: Provider-Panel Filter Feedback

**Reason**: The matching counts, the Clear control and the no-match message described an active panel filter, which is removed.

**Migration**: None. An enabled provider with no pull request to list renders nothing, and what it has to report is a notice (see the *Provider Notices Beneath the Tree* requirement in the `spec-browser` capability).

### Requirement: Stable Provider-Panel Row Order

**Reason**: The rule kept a panel's rows from jumping when a refresh re-sorted the snapshot by updated time. The panels are removed, and the tree's order does not depend on the updated time.

**Migration**: Replaced by the stability rule of the *Pull-Request Rows in the Workspace Tree* requirement and the order of the *Branch Groups in a Repo Group* requirement, both in the `spec-browser` capability: a refresh never reorders rows, a changed row is updated in place, and a focused row keeps its focus.
