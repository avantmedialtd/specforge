## Context

`sidebar-status-marks` gave every checks state a glyph at the end of a pull-request row's first line and ruled that a fill on a tree row means selection or hover only. In use, a healthy repository is a column of green ticks. The user asked for passing checks to be a slight green background in place of the tick.

## Goals / Non-Goals

**Goals:**
- A passing build costs no mark; the marks left are the builds to look at.
- The wash is slight: quieter than the selection fill and never mistaken for it.
- Text on the wash keeps the legibility floor in every theme.

**Non-Goals:**
- Merge readiness. The wash says the checks pass, not that the pull request can be merged.
- Changing the pull-request view's header, the Dashboard or the terminal frontend.
- Retuning Mycelium's faint ink.

## Decisions

- **A wash on the row, not a coloured rail or title.** The rail is the workspace's colour or a completed change's green, and the title's ink carries staleness. The background is the only free channel, and the one asked for.
- **Three fifths of `--ok-tint`, by `color-mix`, with the full tint on hover.** The full tint sat level with the selection fill in the light themes and took Mycelium dark's faint time to 3.85:1. No new token: the wash is derived, so every theme gets it from the pair it already defines.
- **Selection replaces the wash.** The rules sit before `.tree-row.selected` in the sheet, so a selected row is the selection fill alone. The selected pull request is open in the view, whose header says "Passing".
- **The chip is washed too.** The row and the chip share treatments by requirement. This is the one filled chip; it keeps its outline and neutral ink.
- **The header keeps the worded check.** It names the state in a word and is not one of a column, so there is nothing to declutter.
- **Passing and no-checks now differ by colour alone on a row.** Accepted: neither asks for anything, the states that do keep distinct shapes, and the tooltip and the accessible name say "Checks passing".
- **The floor is gated.** `themeContrast.ts` measures `--text`, `--text-muted` and `--text-faint` on the full `--ok-tint`, the worst case a row reaches.

## Risks / Trade-offs

- A reader who cannot tell the wash from the plane reads a passing row as one with no checks. Mitigation: the tooltip and accessible name; the header's worded check once opened.
- Many passing rows tint much of the sidebar. Mitigation: the thinned wash; revisit the strength if it reads as loud on real data.
