# Show passing checks as a row tint

## Why

Every pull-request row with a checks state ends its first line with a build mark, so a repository whose builds are mostly green shows a column of green ticks, and the cross or the ring that needs attention is one mark among many. A passing build asks for nothing; it should not cost a mark.

## What Changes

- **Passing checks are a wash, not a tick.** A pull-request row (and a merged change-and-pull-request row) whose checks all pass takes a faint done-green background across its width and draws no build mark. Failing and pending keep the cross and the ring, which are now the only marks on that edge.
- **The chip follows.** The change header's pull-request chip takes the same wash behind its number and drops the tick, so one pull request does not read two ways on one screen.
- **The header keeps its words.** The pull-request view's header still shows the check and "Passing": it has room for the word and no row to wash.
- **Still said in words.** A washed row's tooltip gains "Checks passing"; its accessible name already said so, as the chip's does.
- **The wash stays slight.** It is `--ok-tint` at three fifths, the full tint on hover, and gives way to the selection fill. Text on the full tint is held to 4.5:1 by the theme contrast test in every theme.

This lifts a rule set earlier the same day: that a fill on a tree row means selection or hover and nothing else, and that no tree row uses `--ok-tint`. Completed change rows still take no wash.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: *Build Mark* shows passing as the passing wash on rows and chips; *Pull-Request Rows in the Workspace Tree* and *Pull-Request Chip in the Change Header* draw no mark for passing checks.
- `visual-identity`: a tree-row fill may also mean passing checks; a passing pull-request chip is the one washed chip; `--ok-tint` gains a tree-row use and a contrast floor for the muted and faint inks.

## Impact

- `src/components/PullRequestSignals.tsx` (`marksBuild`), `WorkspaceTree.tsx`, `PullRequestChip.tsx`, `src/pullRequestTree.ts` (tooltip), `src/styles/base.css`, `src/themeContrast.ts`, and their tests.
- Frontend only: no command, event, type or Rust change. The terminal frontend is untouched.
- Mycelium's faint ink on the full tint is under the floor, as it already is on its selection fill; it is recorded in the test's closed list, not retuned.
