# Design

## Context

The sidebar tree is two levels: a top-level row (a repository group or a flat workspace) and one leaf row per active change. Pull requests are listed apart from it, in a BitBucket panel and a GitHub panel that `App` seats in one of four slots chosen by a persisted position setting per provider. A panel in a rail slot keeps the rail present; a panel in the sidebar takes a height reserve from the tree.

`get_pull_request_links` already joins pull requests to tracked worktrees by branch, but says nothing about a pull request whose branch is not checked out, so today only the panels can list it.

The owner chose two things before this design was written: branch headings inside each repository (labels, not a third tree level), and an "Other repositories" section below the tree for pull requests of unregistered repositories.

## Goals / Non-Goals

**Goals**

- One place for a repository's work: its changes and its pull requests, grouped by branch.
- Every pull request a panel lists today is still listed.
- The tree stays two levels, with its keyboard model and its memoized rows.
- Nothing about the removed panels survives: no slot, no setting, no event, no dead code.

**Non-Goals**

- No new provider read, credential use or polling change. The snapshots and the links are what they are today, plus one local field.
- No pull requests in the terminal frontend.
- No status filter in the tree (D9).
- A change still has exactly one row (D4). Showing a change once per branch that hosts it is not attempted.
- The rail stays scoped to no repository while a pull request is shown.

## Decisions

### D1. The links snapshot names a pull request's repositories

`PullRequestLinks` gains a third list:

```rust
pub struct PullRequestRepositories { pub url: String, pub repo_ids: Vec<PathBuf> }
pub struct PullRequestLinks { worktrees, pull_requests, repositories: Vec<PullRequestRepositories> }
```

A pull request **belongs to** a tracked repository when some remote of that repository agrees (the existing `agrees`) with the pull request's destination repository, or with its head repository when the provider reports one. The destination is what the reader thinks of as "the repository"; the head covers a clone of one's own fork whose only remote is the fork. A row without a web URL belongs nowhere, since the URL is the key, and has no entry. Every other row has an entry, with an empty `repo_ids` when it belongs to none; `repo_ids` is sorted by path and holds no duplicate; entries are in input order.

The empty entry is what makes the snapshot safe to read beside a newer pull-request list. The provider snapshot and the links are two reads that land in either order, and with "no entry" meaning both "belongs nowhere" and "not joined yet" a newly listed pull request flashed under "Other repositories" before moving to its repository (found in review). The frontend now holds a pull request the links do not name until they do.

Every linked worktree's repository is among its pull request's repositories by construction: both link rules require a remote that agrees with the head repository.

*Alternative: have the frontend match `repoFullName` against repository names.* It has no remotes, and a repository's folder name says nothing about its remote. The join belongs where the remotes are.

*Alternative: destination only.* A fork clone with a single remote would lose its own pull requests to "Other repositories".

TypeScript mirror: `repositories: { url: string; repoIds: string[] }[]`. `wire_shape.rs` gets the new root.

### D2. One pure module builds the tree's pull-request model

`src/pullRequestTree.ts`, tested by `bun test`, holds every decision; `WorkspaceTree.tsx` only renders it.

- `treePullRequests(bitbucket, github)`: the rows of both snapshots as `{ provider, role, row, stale }`, BitBucket first, then GitHub authored, then GitHub review-requested. A disabled or not-yet-read snapshot contributes nothing.
- `placePullRequests(views, pullRequests, links)`: each pull request goes under **every** registered repository it belongs to (D1), in `views` order; one that belongs to none goes to the other-repositories list; one the links do not name yet is held and placed nowhere. Flat workspaces take none. Each list is ordered by provider, repository and number, never by the snapshot's newest-first order, so structural sharing keeps the identity of every row a refresh did not change.
- `branchGroups(repo, changes, pullRequests, links)`: D3.
- `otherRepositories(pullRequests)`: D6.
- `pullRequestNodePath(address, placement)`: D7.
- `treeNotices(bitbucket, github)`: D8.

The model is built once per input change in `WorkspaceTree` with `useMemo` and passed through `shareStructure`, so a provider refresh that changes nothing re-renders no row, and one that changes a row re-renders that row's repository alone.

### D3. Branch groups

Inside a repository group, rows are partitioned into **branch groups**:

- A change goes to the group of its **default instance's** worktree (`defaultInstanceFor`, the instance a click opens). The group's label is that worktree's branch, or its folder basename when the branch is unknown, exactly as the branch chip read.
- A pull request linked to a worktree of this repository goes to that worktree's group (the first linked worktree of this repository, in the links' order).
- A pull request with no linked worktree in this repository goes to a group for its head branch, marked **not checked out**. Its label is the head branch, or `owner:branch` when the head repository differs from the destination (a fork), as GitHub writes it.

Group key: `wt:<worktree path>` for a worktree's group, `head:<label>` for a not-checked-out one, so a fork's `main` never merges with the local `main`.

**Order.** Groups hosting a change come first, in the order their first change appears in the favorite-first change order (so today's change order is kept, and a favorite still floats its group up). Then pull-request-only groups: checked-out ones, then not-checked-out ones, each by label. Inside a group: changes in their existing order, then pull requests by provider (BitBucket, GitHub) and number. Nothing in the order depends on a pull request's updated time, so a refresh never moves a row; that is what the panels' stable-order rule was for.

**Heading.** A group renders a heading (branch name, then "not checked out" where it applies) above its rows. The heading is omitted in one case: the repository has exactly one group and its label is the repository's default branch, which the top-level row already names. A repository with a single change on `main` therefore looks as it does today, minus the chip.

Markup: each group is a `role="group"` with `aria-label` naming the branch (and "not checked out"); the visible heading is `aria-hidden` and is not a `treeitem`, so the row list the keyboard walks is unchanged in kind. Rows keep `aria-level` 2.

*Alternative: a real third level.* Rejected by the owner; it would also reopen the keyboard model, reveal paths and the two-level rule.

### D4. One row per change, and no branch chip on it

A change keeps exactly one row. A change living in several worktrees sits in its default instance's group and keeps its "N worktrees" chip; the other worktrees' branches are still named in the change header's switcher. A single-instance row drops its branch chip, since its heading or its repository's row names the branch; line 2 then starts with the status items.

*Alternative: one row per hosting branch.* It would break the row's identity (favorites, selection and addresses name the logical change), and the multi-instance case is uncommon.

### D5. Pull-request rows

A pull-request row is a two-line `treeitem` at level 2, built on the existing `Row`:

- **Line 1**: a pull-request glyph, then the title (the row's `.row-label`, so typeahead finds it).
- **Line 2**: `#<number>`, `→ <destination branch>` only when that is not the repository's default branch, the draft and conflict markers, a "Review" tag and the author's login on a review-requested row, the review cell, the checks dot, the open-task or unresolved-conversation count, and the updated time at the trailing edge (`RelativeTime`). The signal cells and markers are the components the pull-request view's header already shares (`PullRequestSignalCells`, `PullRequestMarkers`), rehomed out of `PullRequestPanel.tsx`.
- **Line 2 wraps, and nothing is clipped.** A sidebar is narrow and a row can carry three markers, so the line cannot hold everything. Found in the browser check: clipping cut cells mid-glyph. The target is dropped where it says nothing (the top-level row names the default branch; the tooltip always names the target), the review cell, checks dot and count wrap as one unit beneath the number, and an ordinary row stays two lines. Below 250px of sidebar the top-level row drops its default-branch chip and a heading drops "not checked out", so the names and the counts keep the row.
- A row of a **stale** snapshot is de-emphasised.
- The row's tooltip names the provider and the full `owner/repo#number`.

**Opening.** A click, Enter or Space opens the pull request in the center pane, and the new-window gesture opens its window, through the one `handlePullRequestClick` the panel row and the header chip use. In the browser skin the title is also a link to the pull request's SpecForge address with `tabIndex={-1}`, so middle-click, "Open in new tab" and "Copy link" keep working without adding a Tab stop. A row with no address (no web URL) is listed, cannot be activated, and says so in its tooltip.

**No follow-focus.** Resting keyboard focus on a change row opens it; resting on a pull-request row does not, because opening one is a budgeted provider read. Enter and Space open it.

**No favorite, no selection type.** Pull-request rows take no star and add no `TreeSelection` variant: they call `App`'s `openPullRequest`, and the highlight comes back from the address (D7).

**Counts.** A top-level row with pull requests shows their number beside the change count, with the accessible name "n pull requests". A repository with pull requests and no change is a disclosure row, open by default, not a leaf.

### D6. Other repositories

Pull requests that belong to no registered repository are grouped by provider and destination `owner/repo` under a section label "Other repositories", after the last workspace. Each group is a top-level disclosure row labelled `owner/repo`, with the provider named in its meta and tooltip and the pull-request count; clicking it or pressing Enter toggles it, and it selects nothing because there is nothing local to open. Inside, pull requests are grouped by head branch as in D3; every such group is by definition not checked out, so the headings there omit the phrase. Groups are ordered by `owner/repo`, then provider. The section label is omitted when there is no such pull request.

With no workspace registered, the "No workspaces registered" empty state still shows; the section follows it when it has rows.

### D7. Node ids, selection and reveal

- Pull-request row: `<container id>/pr:<provider>:<owner>/<repo>#<number>`, owner and repo lower-cased, where the container is the repository row's id or the other-repository row's id.
- Other-repository row: `other:<provider>:<owner>/<repo>` lower-cased.

`App` resolves a `pullRequest` address to `[container id, row id]` through `pullRequestNodePath`, comparing references the way `sameReference` does (owner and repo ignoring ASCII case). A pull request placed under several repositories selects its first placement. The path feeds the existing reveal and `selectedNodeId`, so a pull request opened from a chip, a link or Back opens its repository's row and highlights its row.

### D8. Provider notices beneath the tree

Below the tree, inside the sidebar's scroll area, a list holds at most one line per condition, per provider:

| Condition | Line |
|---|---|
| unauthenticated | the existing message, with a control that opens Settings › Integrations |
| unavailable | the existing message, with BitBucket's reason when the snapshot carries one |
| stale | "Showing the last list" and why, as the header tooltip said |
| GitHub withheld results | the count; the tooltip explains single sign-on and fine-grained tokens |
| BitBucket skipped workspaces | the count; the tooltip names them |

A provider that is disabled, or enabled with nothing to report, renders no line. An enabled provider with no open pull request renders nothing at all: an empty list is the tree without pull-request rows. The list is outside `role="tree"`.

### D9. The filter goes with the panel

The panels' status filter (All, Failing checks, Conflicts, Drafts, Review requested) is removed and not rebuilt. It narrowed one flat list; the tree's rows are already split by repository and branch and carry each of those signals on the row. The review-requested distinction survives as the "Review" tag.

### D10. The position settings are removed, not parked

`PanelPosition`, both `panel_position` fields and their view fields, both setters and their commands, and `pull-request-panel-moved` are deleted on every layer (`openspec-app`, `specforge` including `build.rs`'s `APP_COMMANDS` and the handler list, `specforge-web`'s dispatch arms and SSE, `src/api.ts`, `src/types.ts`). No struct in the workspace denies unknown fields, so a settings file that still carries `panelPosition` loads and loses the key on its next write; a test pins that.

*Alternative: keep the fields unread.* The tree's old disclosure fields were left that way and are still explained in comments years on. Nothing reads a position any more, so nothing should store one.

### D11. The rail and the sidebar lose their panel rules

`railHasOccupant` reduces to the commit-history setting; the `.rail-column` wrapper, the `--no-graph` rail, both reserves and `panelsAt` go. With commit history off the rail is absent, always.

## Risks / Trade-offs

- **A long tree.** A reader with many open pull requests now scrolls one list instead of two bounded ones. → Top-level rows still close, and the other-repositories groups close too.
- **A pull request shown twice** when two registered clones share a remote. → Intended, and consistent with links being many-to-many; selection picks the first.
- **The filter is gone.** → Stated in the proposal; the signals stay on every row.
- **A wide surface area** (twelve specs, three crates, the tree, Settings). → The Rust half is deletion plus one pure function under the mutation gate; the frontend decisions sit in one tested module.
- **Stored collapse state** (`specforge.pullRequestsCollapsed`, `specforge.githubPullRequestsCollapsed`) is left in `localStorage`, unread.

## Migration Plan

No migration step. A stored `panelPosition` is ignored. An older build opened against a newer settings file finds no position and uses its default slot.
