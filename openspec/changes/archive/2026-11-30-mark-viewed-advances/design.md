# Design

## Context

`PullRequestFiles` shows one selected file at a time. Three controls mark a file viewed: the Viewed box in its header, each hunk's checkbox or end row, and the `v` key. Only `v` moved the selection, and the tree's review-state icon was decoration by an explicit rule of *Review-Aware File Navigation*. The reader asked for both to change.

## Decisions

**D1. One rule for every whole-file mark.** `markFile` in `PullRequestFiles` stores the mark and, when it marks the selected file viewed, selects `nextFile`: the same target the toolbar's Next and `v` use, so the filter, the search and the group order apply unchanged. The box, the tree and `v` all call it, and `v` no longer carries its own copy of the step.

**D2. A whole-file mark moves at once; a hunk's mark moves when it is known to complete the file.** The box shows its new state before the write lands, so the selection follows it without waiting, and a quick `v`, `v` marks two files. Whether a hunk's mark completes its file is only known from the progress read after it, which is where *Completing a file* already collapses the section; the advance rides on that, and only if the file is still selected. `useReviewMarks` tells `completed` which kind of mark it was, so a whole-file mark is never advanced twice.

**D3. Only the file being read moves the reader.** A mark made in the tree on another file stores the mark and leaves the selection alone: ticking off a file one does not need to open should not pull the reader out of the one they are in.

**D4. The tree's mark is a button inside the row, outside the Tab order.** The row stays the one `treeitem` and the one roving Tab stop (`diff-view`: *File Navigator*); the button has `tabIndex={-1}`, an accessible name ("Mark viewed: path" or "Unmark viewed: path") and stops its click from reaching the row, whose click selects. Keyboard users already have `v` and the Viewed box. `DiffView` draws it only when the host passes `navigation.onMark`, and never for a skipped file (marking one would also include it in the review, which the row gives no sign of) or for unknown progress.

**D5. The tree shows a mark in flight.** `reviewFileList` takes the file marks in flight and substitutes the asked-for state for any file whose state the progress gives, so the icon answers the click at once and Next's target already excludes the file. With no progress a mark asserts nothing.

## Alternatives not taken

- Advancing only after the progress read confirms the mark, for whole-file marks too: correct sooner after a failure, but it adds a round trip to every step and makes a second quick `v` hit the same file.
- A checkbox in each row: a second column of boxes beside the header's, where the existing icon already carries six states by shape.

## Risks

- A whole-file mark that is refused has already moved the reader on; the refusal shows in the header of the file left behind, as it does for `v` today.
- A hunk's completing mark moves the reader a moment after the click, when its progress lands. If they started a comment on that file in between, the editor is kept (selection changes never drop one) but is no longer on screen.
