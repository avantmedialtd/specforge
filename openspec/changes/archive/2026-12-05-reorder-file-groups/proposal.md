# Reorder review file groups

## Why

The order of a repository's review file groups decides two things: a file belongs to the first group that matches it, and the navigator lists the groups' sections, and steps through them, in that order. Yet Settings can only add a group last. Putting a new group before an existing one, or swapping two, means removing groups and typing their names and patterns again.

## What Changes

- In Settings → Integrations → *Group in review*, each group of a repository with more than one group gets two controls that move it one place up or down. The first group cannot move up and the last cannot move down.
- A move stores the repository's whole list in its new order, as every other edit does, so open pull-request views regroup at once.
- Keyboard focus follows the moved group, so it can be moved several places in a row, and the new place is announced.
- A move that cannot be stored leaves the order as it was and is reported on the group.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-viewer`: adds *Review File Groups Can Be Reordered*, the move controls of the groups' Settings block.

## Impact

- `src/fileGroups.ts`: the pure reordering.
- `src/components/settings/IntegrationsGroup.tsx`, `src/styles/base.css`: the controls.
- Frontend only: `set_review_file_groups` already stores the list in the order sent. No command, event, setting shape or provider read changes.
