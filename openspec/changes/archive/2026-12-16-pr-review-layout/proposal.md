# Give the Diff Room on Phones and Tidy the Header

## Why

On a phone, the pull-request view spends most of the screen on chrome. In Files on an 844-pixel-tall phone the first diff line starts at 614 pixels, so about 73% of the screen is header and toolbars:

- The meta line and the status strip wrap onto several lines each.
- The Previous / Next / Viewed controls sit at the top, out of thumb reach.
- The layout choice takes a row to explain that side by side doesn't fit, which on a phone it never does.

Two header details also read worse than they should:

- The checks status ends in a fixed caption, "last read", with the actual time only in a tooltip, so the reader can't tell whether the status is a minute or a day old.
- The provider control ("Open on GitHub") uses the same outward-arrow glyph family as the pop-out control beside it, so the two look alike.

## What Changes

- **One header line on narrow panes.** Below 640 pixels of pane width, the meta line and the status strip render as one line that scrolls sideways within itself. Nothing is hidden and nothing wraps.
- **A bottom bar in Files on narrow panes.** Previous, the count of files left, Next and the selected file's Viewed control move into a bar pinned to the bottom of the pane; the app does not extend under the safe area (no `viewport-fit=cover`), so the bar needs no inset of its own.
- **No layout choice where it can't apply.** On a touch device, while side by side could not fit, the layout control is hidden. On desktop it keeps saying why it shows unified, since widening is a drag away.
- **"read 4 min ago".** The status names how long ago the detail was read, kept current while shown, with the exact time on hover.
- **Provider marks.** The provider control shows the GitHub or BitBucket mark instead of the outward arrow. Its accessible name and tooltip stay "Open on GitHub" / "Open on BitBucket".

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: the status names the read's age; the provider control carries the provider's mark; narrow panes fold the header's meta into one line and move file stepping and Viewed into a bottom bar.
- `diff-view`: on a touch device the layout control is hidden while side by side could not fit.

## Impact

- Frontend only: `src/components/PullRequestView.tsx`, `src/components/icons.tsx` (two provider marks from simple-icons, CC0, inlined with their source noted), `src/pullRequestView.ts` (relative-age wording, tested), `src/components/DiffView.tsx` (layout control visibility), `src/styles/base.css` (container-query layout), stories at phone and desktop widths.
- Unchanged: no Rust, IPC, setting or provider read. Desktop layout above 640 pixels. What each control does.
