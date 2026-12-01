# Add the Caribbean theme

## Why

The five themes are all workroom themes: graphite, drafting blue, grey paper, indigo, black and white. None of them is warm and light at once. A reader who wants a calm, sunlit surface for long reading sessions has no choice that feels like being outside.

## What Changes

- Add a sixth selectable theme, **Caribbean**, after Avant. Forge stays the default and the SpecForge brand.
- Caribbean takes its palette from one photograph of a beach at sunrise: sand neutrals with a warm white reading surface, palm-trunk brown ink, a lagoon-teal accent kept for what can be acted on, sea-grape green kept for done, and a deep brick (light) or coral (dark) for removal and errors. Plum, sunrise gold and sky blue colour keywords, numbers and type names.
- Caribbean is soft where Forge is flat: rounded pebble corners (8, 12 and 16px), pill-shaped chips, buttons and segmented tabs, and low, warm-tinted shadows. The current tab is a raised pebble, not an accent fill.
- Caribbean keeps the reading scale: Forge's type sizes, line heights and spacing, nothing under 13px, Instrument Sans for the interface and prose, JetBrains Mono for code, and every legibility floor met with no exception.
- The dark scheme is the same shore after sunset: a deep sea-night ground with sand-coloured ink.
- No font is vendored; both faces already ship.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `theme-system`: six themes instead of five; Caribbean's identity joins the table; Caribbean is held to every legibility floor with no exception, and its accent, done and removal inks are told apart by lightness.
- `settings-view`: the Appearance group offers a sixth card, Caribbean, last in the order.

## Non-goals

- Changing the default theme, or the marketing site's fixed use of Forge.
- Shipping the photograph, or any image, in the theme.
- Gradients or background imagery (a sunrise sky behind the sidebar, for example). The theme is tokens and a few prefixed rules like the other five.
- The terminal frontend, which has no themes.

## Impact

- **Frontend**: `src/styles/themes/caribbean.css` (new), `src/main.tsx`, `src/appearance.ts`, `src/types.ts`, `index.html` (the first-paint stamp's hand copy), `src/components/settings/AppearanceGroup.tsx`.
- **Service**: `Theme::Caribbean` in `crates/openspec-app/src/settings.rs`, wire name `caribbean`. A settings file written by this version and read by an older one folds `caribbean` to Forge, as any unknown theme does.
- **Tests**: `themeContrast`, `appearance`, `AppearanceGroup`, `ImageSurface`, `wire_shape.rs`, the settings round trip, and `scripts/check-pr-content-loading.js`'s theme loop.
- **Docs**: the marketing site's Settings page lists six themes; `src/CLAUDE.md`.
