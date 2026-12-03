# Design

## Context

The tree's second level is built per repository by `branchGroups` (`src/pullRequestTree.ts`), which partitions changes and pull requests into branch groups; `WorkspaceTree.tsx` renders a heading, then `LogicalChangeRow`s, then `PullRequestRow`s. The pull-request view's header already links to the change of the pull request's first linked worktree, and the change header already carries a chip for the pull request.

## Decisions

### D1. The merge is a property of the branch group

`branchGroups` sets `merged` on a group and clears its `heading`. The rule lives in the pure model, beside the rule that omits the lone default-branch heading, so it is tested without rendering and the component only reads a flag.

The rule is deliberately narrow: a worktree's group, one change with one rendered instance, one pull request with an address. With two of either there is no pair; a multi-instance change's row speaks for several worktrees and carries a chip the merged line has no room for; a pull request that cannot be opened would leave the row with nothing to do.

### D2. The row is the pull request's, and opens it

Decided by the user: a click opens the pull request, and the change is reached from the pull-request view's header. So the merged row is keyed on the pull request's node id, shows its title and glyph, does not follow focus (opening is a budgeted provider read), and in the browser skin its title is a link.

Alternative considered: the row opens the change and the number opens the pull request. Rejected by the user in favour of a single click target.

### D3. The change's id is an alias

`Row` takes an `aliasId`. The row is selected when the selection store holds either id, and `rowById` finds a row by either. This keeps the row highlighted when the address names the change (after following the header's link), lets a reveal of the change focus the row, and lets roving focus that rested on the change's row survive the pull request arriving.

Alternative considered: mapping a change address to the pull request's node path in `App`. Rejected: the mapping would need the snapshots and links in the views-only path memo, which is kept apart from them on purpose so a provider poll never rebuilds a document's reveal path.

### D4. One time

A row has room for one time. It shows the later of the change's modification time and the pull request's updated time: on one row for one piece of work, the useful reading is when the work last moved.

### D5. No heading, a gap instead

The user chose to drop the heading. A heading-less group after another group would read as one more row of the group above, so a merged group that follows a group takes the space a heading's top padding gave. The branch stays in the tooltip and in the group's accessible name.

### D6. Stale dims the signals, not the row

A pull-request row from a stale snapshot dims its whole content. On a merged row the change's status comes from disk and is current, so only the signals dim.

## Risks / Trade-offs

- The branch name and the change's own title are a hover away rather than on screen. Accepted: for these groups they usually repeat the pull request's title.
- The row's shape changes when a second pull request or change joins the branch. Roving focus held on a merged row falls back to its repository row when it splits.
- The change's default artifact is two clicks away for a merged row (row, then the header's link).
