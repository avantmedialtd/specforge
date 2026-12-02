# Polish the Pull-Request Review UI

## Why

Ten critiques of the review workspace found small, high-frequency problems that undercut a sound model:

- **Finish review:** the primary action lost its accent frame to a later rule.
- **Viewed checkboxes and tree marks:**
  - The Viewed checkboxes were the engine's default controls, the only unthemed controls in the view.
  - The partly-viewed mark in the tree took the browser's button ink, nearly invisible in dark.
  - Unviewed and viewed file names were near-identical greys.
- **Line comments:**
  - A line's comment action could not be found on a touch device. It was revealed by hover alone, which breaks `touch-input`'s *Essential Controls Are Discoverable Without Hover*.
  - On desktop the action sat on top of the line number.
- **Inline editor and draft:**
  - The inline editor always showed a byte counter that the sheet shows only near the limit.
  - Start over was offered on an empty draft and discarded a full one in one click.
- **Files tab layout:**
  - A thread inside a file's diff repeated that file's path, pushing its Show conversation control off the right edge.
  - A short file left a strip of the scrolling toolbar visible between the pinned tab bar and the file heading.
  - In unified layout a thread or an open comment editor was as wide as the file's longest line, so on a phone, or beside any long line, its controls and text ran off the right edge.

## What Changes

- **Finish review** gets its accent frame back.
- **Viewed boxes and tree:**
  - The file's and each hunk's Viewed boxes take the theme's viewed colour and the resolved scheme.
  - Every tree mark state has a theme colour, partly viewed included.
  - A file not yet viewed is named in the text's full ink, while viewed and skipped files recede.
- **The line comment action:**
  - It starts in the number gutter's blank trailing padding and runs over the line's marker, never over a digit.
  - On a device with no hover it shows at rest, in the strong border ink rather than the accent. The gutter of a file that offers line actions widens beside the code by the action's width, so it covers neither the number nor the marker. Under a coarse pointer, its hit area takes the line's number gutter at the row's height.
- **The inline editor** shows its byte counter only from 90% of the limit or with a validation error, as the summary does.
- **Start over:**
  - It is offered only when the draft holds something (an item, a summary or a decision other than Comment), or when the action state blocks the draft and Start over is its way out.
  - Over a draft that holds something, it asks in place first, with focus on Keep draft.
- **Threads:** in Files, a thread inside its own file's section no longer repeats the path in its visible heading. Its accessible name keeps the path, and the thread index and threads on files the detail does not list still show it. Its Show conversation follows the comment count, so it stays in view however long the file's lines run.
- **Unified line slots:** a thread or comment editor beneath a line takes the section's visible width and stays at its leading edge while the lines scroll sideways.
- **Pinned bar:** a strip of the pane's ground pins beneath the tab bar, so nothing of the scrolling toolbar shows between the bar and a file heading or the navigator that cannot reach its pinned place.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `diff-view`:
  - *Line Actions in the Gutter* places the action off the line number and shows it at rest on hover-less devices.
  - New *Unified Line Slots Keep the Visible Width*.
- `pr-review-workspace`:
  - *Resolved Threads Start Collapsed*: a thread in its own file's section drops the visible path.
  - *Pinned Tab Bar*: nothing shows through beneath the bar.
  - New *Start Over Asks Before Discarding*.
  - New *Review Marks Take the Theme's Colours*.

## Impact

- `src/styles/base.css`.
- `src/components/PullRequestView.tsx`: the thread heading, the inline editor's counter.
- `src/components/PullRequestReviewStatus.tsx`: Start over.
- Their tests.

Frontend only: no command, event, setting or provider read changes.
