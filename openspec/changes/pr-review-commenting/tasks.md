## 1. Range model

- [x] 1.1 Move the open composer's `{ path, side, line, startLine }` into the draft editor's composing state (`beginComposing` and the editor context used by `LineComposer` in `src/components/PullRequestView.tsx`) so other lines' controls can set it; `LineComposer` reads it and its "From line" select writes it (`pull-request-actions`: *A Range Is Chosen on Its Lines*).
- [x] 1.2 Add a pure `clampRange(file, side, from, to)` to `src/reviewAnchors.ts` returning `{ line, startLine | null }` within `rangeLines` of the later line (the nearest allowed line past an edge; the other side ignored), with tests in `reviewAnchors.test.ts`.

## 2. Gestures

- [x] 2.1 In `LineCommentAction`, a primary-button press starts a drag selection (pointer capture); moving over other lines' comment controls or number cells of the same side (found by a `data-` attribute `DiffView` puts on number cells and line-action boxes) updates the pending range; release opens the composer over the clamped range. A plain click is unchanged; no drag under `(pointer: coarse)`.
- [x] 2.2 Shift-click on a line's comment control while a composer is open in the same file and side sets the range (clamped) and moves the composer to the later line.

## 3. Highlight

- [x] 3.1 `src/components/DiffView.tsx`: `FileSlots.range?: { side, startLine, line }` marks rows (`data-in-range`) in both layouts; `src/pullRequestView.ts` `fileSlotSignature` includes it; style in `src/styles/base.css` from existing tokens (`diff-view`: *Host Range Highlight*). The pull-request host sets it from the pending drag or the open composer.

## 4. Suggestions

- [x] 4.1 `src/pullRequestMarkdown.tsx`: the `pre` override renders a `suggestion` fence through a new `SuggestionChange` component reading a `SuggestionLinesContext` (the replaced lines, or `null`) (`pull-request-viewer`: *Suggested Changes Render as Changes*). Keep every untrusted-content rule; test in `pullRequestMarkdown.test.tsx`.
- [x] 4.2 Provide the context from thread comments (current, rendered anchors: the line texts of `startLine..line` on `side` from the file's hunks), draft cards and the Finish review sheet's items; a pure helper `anchorLines(file, side, startLine, line)` in `src/reviewAnchors.ts`, tested.
- [x] 4.3 Styles for "Suggested change" (removed/added rows reuse the diff's tokens).

## 5. Stories and verification

- [x] 5.1 Storybook: a thread with a suggestion on current lines, an outdated suggestion, a draft with a suggestion in the sheet, and a composer over a highlighted range (`src/PullRequest.stories.tsx`).
- [x] 5.2 `bun run build`, `bun run lint`, `bun test`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`.
- [x] 5.3 Pointer walk in Storybook: drag 24→27, shift-click to widen, a drag past the hunk edge, a plain click; suggestions render as changes.
