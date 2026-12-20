# Show pending checks as a row tint

## Why

`passing-checks-row-tint` turned a passing build from a tick into a faint green wash on its row, which left the cross and the ring as the marks at the end of a pull-request row's first line. The ring says a build is still running. That asks for nothing either, so it should not cost a mark: the edge should hold only the builds to look at.

## What Changes

- **Pending checks are a wash, not a ring.** A pull-request row (and a merged change-and-pull-request row) whose checks are pending takes a faint accent background across its width and draws no build mark. The accent is the ink the ring had. Failing keeps the cross, now the only build mark on a row.
- **The chip follows.** The change header's pull-request chip takes the same wash behind its number and drops the ring.
- **The header keeps its words.** The pull-request view's header still shows the ring and "Pending".
- **Still said in words.** A pending row's tooltip gains "Checks pending"; its accessible name and the chip's already said so.
- **The wash stays slight.** It is `--accent-tint` at three fifths, the full tint on hover, and gives way to the selection fill. Text on the full tint is held to 4.5:1 by the theme contrast test in every theme.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `spec-browser`: *Build Mark* shows pending as the pending wash on rows and chips; *Pull-Request Rows in the Workspace Tree* and *Pull-Request Chip in the Change Header* draw a mark for failing checks only.
- `visual-identity`: a tree-row fill may also mean pending checks; a pending pull-request chip is washed as a passing one is.
- `github-pull-requests`: *Visible Pending Checks* is the wash on the row and the chip, the worded ring in the header.

## Impact

- `src/pullRequestSnapshot.ts` (`checksWash`), `src/components/PullRequestSignals.tsx` (`marksBuild`), `WorkspaceTree.tsx`, `PullRequestChip.tsx`, `src/pullRequestTree.ts` (tooltip), `src/styles/base.css`, `src/themeContrast.ts`, and their tests.
- Frontend only: no command, event, type or Rust change. The terminal frontend is untouched.
- Mycelium's faint ink on the full accent tint is under the floor, as it already is on its selection fill, which is the same colour; it is recorded in the test's closed list, not retuned.
