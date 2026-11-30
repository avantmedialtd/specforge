# Pull Requests in the Workspace Tree

## Why

Pull requests live in two panels of their own, each parked in one of four side-pane slots. A change and the pull request that ships it are therefore shown in two places that know nothing of each other: the tree names the change and its branch, the panel names the pull request and its branch, and the reader joins them by eye. The panels also cost the sidebar a height reserve, the rail an occupancy rule, and Settings a position choice per provider.

A pull request belongs with the work it carries. Shown in the tree, under its repository and beside the changes on the same branch, it needs no panel, no slot and no marker pointing back at its worktree.

## What Changes

- **Pull requests become rows of the workspace tree.** Each open pull request either provider lists is a second-level row under the registered repository it belongs to, opened the way a panel row opened.
- **A repository's rows are grouped by branch.** Inside a repository group, a quiet heading names each branch, and that branch's changes and pull requests sit under it. A branch that has a pull request but no tracked worktree gets a heading saying it is not checked out. The tree stays two levels: a heading is a label, not a row.
- **Pull requests of repositories that are not registered** are listed in an "Other repositories" section below the workspaces, one group per repository, grouped by branch the same way.
- **What a panel said about its provider moves beneath the tree**: credentials needing attention, an unavailable or stale provider, results GitHub withheld, and BitBucket workspaces skipped each get one quiet line, shown only while there is something to say.
- **BREAKING: both pull-request panels are removed**, with their collapse state, their status filter and its controls, and the worktree marker beside a row.
- **BREAKING: the panel position settings are removed**: `bitbucket.panelPosition`, `github.panelPosition`, the `set_bitbucket_panel_position` and `set_github_panel_position` commands, the `pull-request-panel-moved` event, and the two position choices in Settings › Layout. A stored position is ignored on load and dropped on the next write.
- **The rail has one occupant.** It exists exactly while commit history is on; no panel keeps it.
- **The links snapshot says which repository a pull request belongs to**, so a pull request with no checked-out branch still lands under its repository.
- A single-instance change row no longer repeats its branch in a chip: its branch heading, or its repository's row, names it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: the tree gains branch groups, pull-request rows, the "Other repositories" section and the provider notices; the side panes no longer host a panel; the rail exists only while commit history is on; a single-instance change row drops its branch chip.
- `bitbucket-pull-requests`: the panel and its position setting are replaced by the tree's BitBucket rows and notices.
- `github-pull-requests`: the panel and its position setting are replaced by the tree's GitHub rows and notices.
- `pull-request-worktree-links`: the snapshot names each pull request's tracked repositories; the panel row's worktree marker is removed.
- `pr-review-workspace`: the provider-panel triage, filter and row-order requirements are removed with the panels.
- `settings-view`: the Layout group loses the panel positions and an integration's card no longer names a slot.
- `commit-graph`, `application-menu`: the rail's absence no longer depends on a panel.
- `pull-request-viewer`, `view-routing`, `web-ui`, `product-identity`, `pr-content-loading`: wording that names a panel row, a panel position or "pull-request panels" follows the move.

## Impact

- **Frontend**: `WorkspaceTree.tsx` (branch groups, pull-request rows, the other-repositories section, notices), a new pure module for the tree's pull-request model, `App.tsx` (panels, slots, reserve and rail occupancy removed; snapshots and links handed to the tree; the pull-request address selects its row), `PullRequestPanel.tsx` retired with its shared pieces rehomed, Settings' Layout and Integrations groups, `src/styles/`.
- **Rust**: `openspec-app` (`pull_request_links.rs` gains the repository membership; `settings.rs` and `events.rs` lose the panel position and its event), `specforge` and `specforge-web` (two commands and one event fewer on each transport).
- **Settings file**: `panelPosition` under `bitbucket` and `github` is no longer read or written.
- **Docs**: `README.md`, `CLAUDE.md` files and the specs above. The terminal frontend renders no pull requests today and still renders none.
