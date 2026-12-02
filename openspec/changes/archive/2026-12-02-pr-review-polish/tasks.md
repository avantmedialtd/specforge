# Tasks

## 1. Styles

- [x] 1.1 Finish review keeps its accent frame over the shared header-action rule
- [x] 1.2 The file and hunk Viewed boxes take the tree's viewed colour (`accent-color`); the tree's partly-viewed mark gets a theme colour, and the mark button inherits its row's ink rather than the engine's
- [x] 1.3 Unviewed file rows in the review navigator use `--text`; viewed and skipped names recede
- [x] 1.4 The line action starts in the gutter's trailing padding and runs over the marker, never over a digit
- [x] 1.5 Without hover, line actions show at rest in room the gutter makes beside the code (`--diff-action-room`, only in a file that offers one), with every code-column offset following it; at rest they wear the strong border ink, taking the accent only when pressed; under a coarse pointer the hit area takes the number gutter at the row's height
- [x] 1.6 A strip of the pane's ground pins beneath the tab bar in Files, painting under the pinned navigator and file headings
- [x] 1.7 A unified line slot takes the section's visible width (the diff view's container width, less the navigator beside it and the borders) and pins to the scroller's left edge

## 2. Components

- [x] 2.1 The inline editor shows its byte counter only from 90% of the limit, and its meta row only when it has something to say
- [x] 2.2 A thread inside its own file's section drops its visible path, keeping it in the accessible name; threads after the files keep it, and its Show conversation follows the comment count rather than the row's trailing edge, which unified puts at the end of the longest line
- [x] 2.3 Start over is offered only over a draft that holds something or a blocked draft, asks in place over one that holds something (focus on Keep draft, back to Start over on keep), and runs at once otherwise
- [x] 2.4 Tests: the counter's threshold, the thread heading with and without the path, Start over's offer, question, keep and discard

## 3. Verification

- [x] 3.1 Frontend tests, type check, lint and build
- [x] 3.2 Headless look: desktop light and dark, a short file scrolled to its end, the line action on hover, a phone with line actions at rest, the review sheet with Start over's question
