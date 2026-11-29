## Context

The pull-request view's header is one sticky element whose measured height is published as `--diff-sticky-top`, which file headings, the pinned navigator, section jumps and resumption all read. The file navigator belongs to the shared `DiffView`.

## Goals / Non-Goals

**Goals:** give the diff the pane's height, one control per action, readable filenames, keyboard review, and an Overview that uses a wide pane.

**Non-Goals:** no new provider data, commands or settings; no change to what a mark, a skip or a filter means; commit detail keeps its navigator rows as they are.

## Decisions

- **Pin by a negative sticky offset, not by collapsing.** The header sticks at minus the height of the rows above the tab bar, so those rows scroll away while the header's flow height never changes. A header that shrank on scroll would move the content under the reader and needs hysteresis to avoid flicker; this needs neither. The view measures the bar and publishes the pin offset and `--diff-sticky-top` (the bar plus the macOS titlebar clearance); a scroll listener only toggles `data-stuck` for the bar's title and the cover over the clearance band.
- **The bar's title keeps its box.** It is hidden by visibility, so the tabs never shift when it appears.
- **Next unresolved thread stays in the Files toolbar** and is not moved beside the Threads chip: the chip scrolls away with the header, and stepping threads is needed while reading a diff. It is hidden while nothing is unresolved.
- **`v` advances; the Viewed box does not.** The existing rule that marking never moves the selection protects a reader who ticks a box and keeps reading. The shortcut is a separate, deliberate gesture, so advancing is opt-in by how the mark is made and needs no setting.
- **Shortcuts are scoped by target.** A key counts only inside the pull-request view or with nothing focused, never in a field or under an open dialog, so the sidebar and editors are untouched.
- **Navigator width is the custom property the probe already reads.** The dragged width is written to `--diff-navigator-width` on the diff root, so the side-by-side fold decision follows it with no second measurement. Stored per surface like the layout choice.
- **Middle truncation is two spans.** CSS has no middle ellipsis: the name's last eight code points are a tail that never shrinks. Only review rows, which name themselves through `aria-label`, are split.
- **Counts appear under the pointer or focus only**, where they yield to the filename; the selected file's counts are in its heading, and every row's are in its tooltip and accessible name.
- **Reviewers come from the conversation.** Review summaries already arrive with their author and state, so the latest decision per person needs no provider change. Pending reviewers have submitted nothing and stay a count.
- **Overview's side column is grid placement over the same DOM order**, behind a container query on a frame around the panel, so narrow panes, reading order and focus order are unchanged.
- **A skipped file's review group takes a full line** through `:has()`, so headings of skipped files read alike whatever the path's length.

## Risks / Trade-offs

- Finish review and Refresh scroll away with the header in a long diff -> they return at the top of the page; the tab bar keeps navigation.
- Line counts are no longer visible at rest in the tree -> they remain in the tooltip, the accessible name, on hover and focus, and in the selected file's heading.
- The macOS clearance cover and the reviewer list depend on conditions the browser smoke test cannot show (the desktop titlebar, a pull request with submitted reviews) -> covered by markup and unit tests, and called out in the verification notes.
