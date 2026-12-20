## Context

`passing-checks-row-tint` replaced the passing tick on pull-request rows and chips with a faint done-green wash. The user asked for pending checks to be treated the same way, in place of the ring.

## Goals / Non-Goals

**Goals:**
- A build that is still running costs no mark; the one mark left on a row is the failing cross.
- The pending wash is as slight as the passing one and is not mistaken for selection.
- Text on the wash keeps the legibility floor in every theme.

**Non-Goals:**
- Motion. The wash is static, as the ring was.
- Changing the pull-request view's header, its list of individual checks, the Dashboard or the terminal frontend.
- A new token, or retuning Mycelium's faint ink.

## Decisions

- **The accent, not a new hue.** The ring was drawn in the accent, so the wash keeps the colour pending already had, and `--accent-tint` exists in every theme. The warning tint would read as failing.
- **Three fifths of `--accent-tint`, the full tint on hover.** The same recipe as the passing wash, so the two read as one family and neither outweighs the other.
- **Selection replaces the wash.** The rules sit before `.tree-row.selected`. In Mycelium the selection fill is the accent tint itself, so there a pending row is the same hue as the selected one at three fifths of its depth; the selected row's 2px edge and glow tell them apart.
- **One helper names the wash.** `checksWash` in `pullRequestSnapshot.ts` returns `passing`, `pending` or nothing, and the row, the chip and the tooltip all read it; `marksBuild` narrows to failing.
- **Pending, passing and no checks differ by colour alone on a row.** Accepted for the same reason as before: none of them asks for anything, the state that does keeps its shape, and the tooltip and the accessible name say which it is.
- **The floor is gated.** `themeContrast.ts` measures `--text`, `--text-muted` and `--text-faint` on the full `--accent-tint`.

## Risks / Trade-offs

- A reader who cannot tell the accent wash from the green one, or either from the plane, cannot tell running from passing at a glance. Mitigation: the tooltip and accessible name; the header's worded mark once opened.
- In Mycelium a pending row resembles a faint selection. Mitigation: the thinned wash and the selection edge; revisit if it misleads on real data.
