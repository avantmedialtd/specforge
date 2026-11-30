# Design

## Context

The change is stylesheet-only. It was driven by the reader's report that the Files tab looked "tiny and clunky", then by three independent critiques (hierarchy and spacing, controls, typography and ergonomics) of screenshots of the result, and it applies the points at least two of them shared.

## Decisions

**D1. One control height, as a token.** `--diff-control-height` (28px) on `.diff-view` sizes the toolbar's controls and the navigator's fields; the header's actions take the same 28px, and the per-file Viewed control and the status items the compact 24px. Under a coarse pointer the existing 44px target rules still win, and now cover the navigator disclosure and the layout choice as well.

**D2. A frame means a control.** `.pull-request-view-action` rests with a frame and no fill, and fills on hover. Passive chips (branch, draft, the Modified status) keep the quieter `--border`; controls take `--border-strong`. The file position loses its frame and follows the Previous/Next pair through `order`, staying between them in the document so a reader's order is unchanged.

**D3. The chosen layout is a fill.** Avant inverted the chosen segment (ink ground, bold), which made a set-once preference the loudest element. In a diff toolbar Avant now draws it as `--surface-3` with the text's border; the other themes' own selected treatments were already quiet and are untouched. Both segments carry one weight, so choosing never resizes one.

**D4. The tree leads with what is left to read.** Names are set in `--font-ui` (narrower than the monospace face, so more of a name fits), the status letter and counts stay monospace. Rows are one border-box height. A viewed row's name is found with `:has()` on its review mark, so no markup changes; the unviewed ring keeps its shape, for the icon key and the "by shape, not color alone" rule, but is drawn smaller and in `--border-strong`.

**D5. The header folds by its own width.** `.pull-request-view-header` becomes a query container (`pr-header`); under 520px its chips truncate on one line and the status strip becomes a one-column joined list. A container query, not a media query, because the sidebar and rail narrow the pane.

## Alternatives not taken

- Removing the unviewed mark and the icon key: the spec requires a distinct shape per state and the key.
- Moving the toolbar into the tab bar, and cutting the repeated file counts: both need markup changes and are left for a later change.

## Risks

- The buttons' resting treatment and the Modified chip's rule are shared classes, so commit detail and other pull-request actions change with them. Checked in Avant, Forge and Blueprint.
