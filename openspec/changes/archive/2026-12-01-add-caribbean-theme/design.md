# Design: the Caribbean theme

## Context

A theme is one stylesheet, `src/styles/themes/<id>.css`: a light token block, a dark override block, then structural rules prefixed with the theme's attribute. One component tree serves every theme, and `src/themeContrast.test.ts` holds each theme to the legibility floors and to the whole token vocabulary. Adding a theme is a stylesheet, an id registered in the frontend's lists and the service's enum, and a card. The Avant change (`2026-11-21-add-avant-theme`) is the template.

The source material is a single photograph the user supplied: a beach at sunrise, seen over a rope fence and a hedge of sea grape. Pale sand fills the middle; the sky runs from sunrise gold on the left to clear blue on the right; a grey-teal sea sits on the horizon; palm trunks and wooden swing frames are near-black brown; the swing cushions are plum and orange.

## Decisions

### D1. One job per colour, every colour from the photograph

| In the photograph | In Caribbean |
|---|---|
| sun-bleached and wet sand | the light scheme's planes: `#f5efe3` ground, `#fffcf5` reading surface, `#eee5d4` and `#e5d9c3` steps |
| palm trunks, swing frames | the ink: `#2a231b`, with `#5a4e40` muted |
| the lagoon and sea, warmed toward turquoise | the accent: links, the primary button, the selection bar, focus, work in progress |
| sea-grape leaves | done, and string literals |
| plum cushions | keywords |
| sunrise gold | the caution meter and number literals |
| the blue half of the sky | type names |
| orange cushions | not used: orange is Forge's accent, and Caribbean should not read as Forge on sand |

The photograph's sea is greyer than a Caribbean lagoon. The accent is pushed toward turquoise (`#38b8cc` as a fill) so the one colour that means "you can act on this" is the most saturated thing on the page, as the leaves are in the photograph.

### D2. The three state inks are told apart by lightness

The floors require the accent, the done ink and the removal ink to differ by at least 8 L* pairwise. Teal and leaf green are both mid-dark on sand, so the light scheme spreads them: teal `#0a7089` (L* about 43), leaf `#2f5a10` (about 34), brick `#6a1808` (about 23). In dark the order flips upward: coral `#f0735c` (about 63), turquoise `#4cc3d6` (about 73), lime `#b3e07a` (about 85). The suite asserts all three pairs for Caribbean in both schemes, beyond the general floor list, because green-versus-teal is the pair most likely to drift in a retune.

The light accent sits at 4.55:1 on the hovered row (`--surface-2`); a lighter teal falls below 4.5. That is the lever's limit.

### D3. Forge's scale, Caribbean's shape

Type sizes, line heights, document sizes and chip padding are Forge's values; the suite holds them equal, as it does for Mycelium and Avant. What changes is shape: radii of 8, 12 and 16px; chips, both button kinds and segmented tabs as pills; task marks at 4px. Document headings are weight 650 on a sand hairline rule, sentence case, untracked labels.

### D4. Soft sun-cast depth

Forge is flat and Avant throws hard blocks. Caribbean uses low, blurred shadows tinted with the trunk brown (`rgba(74, 58, 44, …)`) in light and plain black in dark, so a card sits just off the sand and a popover floats. The primary button carries a faint teal shadow. No glow on done, no sidebar edge shadow.

### D5. The current tab is a raised pebble

Tabs, the worktree switcher's options and Settings choices are borderless pills; the current one is the reading surface's white with a hairline and `--shadow-1`, in weight 600. It reads by lift and weight rather than by the accent, so teal stays with what acts, and it survives greyscale.

### D6. Selection is shallow water

The selected row is a pale teal wash (`#dcedef` in light, `#1d3b44` in dark) behind a turquoise bar, the photograph's shallows. Body, muted and faint text and the selected-row link all clear 4.5:1 on it.

### D7. Faces already shipped

Instrument Sans is warm and open, which suits the theme, and Folio already ships it; JetBrains Mono ships for Folio and Avant. Caribbean sets Instrument Sans for documents as well as chrome, which keeps it distinct from Folio's serif documents. No font is vendored, and no display face is added.

### D8. No alias, no migration

`caribbean` is a new wire name. An older build reading it folds to Forge under the existing unknown-theme rule; nothing is migrated.

## Risks

- **Teal next to green.** On a dashboard full of done ticks and teal links the two hues are neighbours. Lightness carries the difference (D2); if they still read as one, the lever is moving the done ink toward yellow-green, not changing the accent.
- **Warm grounds and images.** Screenshots with white backgrounds sit on a cream surface; the image checkerboard uses the theme's own two sands so transparency still reads.
- **Surfaces past the shell.** As with Blueprint, Folio and Avant, the diff view, pull-request view and dashboard take Caribbean from tokens alone; only the app shell, a document and Settings were looked at.
