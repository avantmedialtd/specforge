## Context

A new inline comment opens from a line's comment control (`LineCommentAction` in `PullRequestView.tsx`) as a `LineComposer` beneath that line. Its range is chosen from `rangeLines(file, side, line)` (`src/reviewAnchors.ts`): on the new side, every line of the hunk up to the line; on the old side, the run of removed lines ending there; at most `MAX_RANGE_LINES`. The composer owns its start line in local state. Pull-request Markdown renders through `pullRequestComponents` (`src/pullRequestMarkdown.tsx`), whose `pre` override already special-cases `mermaid`.

## Goals / Non-Goals

**Goals:** choose a range with the pointer as on GitHub and BitBucket; show the range on the diff; read a suggestion as a change.

**Non-Goals:** applying a suggestion; batching suggestions; structured suggestion items (declined before); ranges across hunks or sides; keyboard range gestures beyond the existing "From line" list.

## Decisions

### D1. The composer's range lives in the draft editor, not the composer

The open composer's `{ path, side, line, startLine }` moves from `LineComposer`'s local state into the draft editor's composing state, beside where the composer is opened today. A drag or shift-click can then set it from any line's control, and the diff can highlight it.

- *Rejected: keep it local and pass a callback down.* The gesture starts on another line's control, which lives in another slot. Only shared state reaches both.

### D2. Gestures are on the comment controls, clamped to the allowed range

- **Drag.** A primary-button press on a line's comment control, moved over other lines' controls or number cells on the same side, selects from the pressed line to the line under the pointer. On release, a composer opens on the later line with the earlier as its start.
- **Shift-click.** While a composer is open, a shift-click on another line's comment control on the same side sets the range from the composer's earlier end to the clicked line. The composer moves to the later of the two.
- **Clamping.** Both gestures clamp to `rangeLines` of the resulting end line. A line outside it ends the range at the nearest allowed line, and the other side's lines are ignored.

A plain click behaves as today. Under a coarse pointer the gestures are not offered, and the list remains.

- *Rejected: drag on any part of the line.* Dragging over code text is how a reader selects text to copy (`diff-view`: *Selection and Copying*).

### D3. The diff highlights a host-named range

`FileSlots` gains `range?: { side; startLine; line }`. `DiffView` marks the rows of that side whose number falls in it (`data-in-range`) in both layouts, and `fileSlotSignature` includes it so only that file re-renders.

### D4. Suggestions render from a context the comment's host provides

`pullRequestComponents`' `pre` override renders a `suggestion` fence through a `SuggestionChange` component. It reads the replaced lines from a React context that a thread (current anchor, file loaded), a draft (its anchor in the current detail) or a sheet entry provides:

- When the replaced lines are known, the component renders them as removed and the fence's lines as added.
- When the context gives none, it renders the fence's lines as added only.
- The fence's text is shown escaped, as any code is. Nothing in it becomes markup.

- *Rejected: resolve the lines inside the Markdown renderer.* The renderer knows nothing about anchors. The context keeps it a pure renderer with no PR-specific inputs.

## Risks / Trade-offs

- **Drag versus scroll on trackpads.** A press-and-move on a control could fight scrolling. → The gesture starts only on a primary-button press on the control itself, and is not offered under a coarse pointer.
- **Wrong "before" for an outdated thread.** → An outdated or unrendered anchor provides no replaced lines, so the suggestion shows its added lines only.
