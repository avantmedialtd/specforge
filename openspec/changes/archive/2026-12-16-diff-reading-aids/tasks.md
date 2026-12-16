## 1. Word emphasis

- [x] 1.1 New `src/wordDiff.ts`: tokenize (word runs, whitespace runs, single other characters), LCS over tokens, the differing ranges per side, and the limits (500 chars, 200 tokens, 60% differing → no emphasis). Tests in `src/wordDiff.test.ts` (`diff-view`: *Changed Words Are Emphasised*).
- [x] 1.2 Pair lines with `splitRows` (`src/diffLayout.ts`) per hunk and memoise the ranges beside the highlighting; in `src/diffHighlight.ts` add a pure overlay that splits a line's token tree at range boundaries and wraps emphasised pieces in a span. Test the overlay.
- [x] 1.3 Render the overlay in both layouts in `src/components/DiffView.tsx`; add one emphasis token pair (added/removed) per scheme to every theme file and base's fallback so `src/themeContrast.test.ts` holds them to the floors.

## 2. Wrap lines

- [x] 2.1 `src/diffLayout.ts`: `readStoredWrap` / `storeWrap` beside the layout's, with tests (`diff-view`: *Lines Can Wrap*).
- [x] 2.2 `DiffView.tsx`: a "Wrap lines" switch beside the layout control; applies at once, read when a diff opens; `src/styles/base.css` wraps code (`pre-wrap`, `overflow-wrap: anywhere`) with numbers and markers top-aligned, in both layouts.

## 3. Mount on first show

- [x] 3.1 `DiffView.tsx`: under `selection`, keep a set of keys selected or revealed; render `FileSection` only for those; clear the set with a new `files` array (`diff-view`: *Host-Selected File Visibility*). Confirm jumps, reveals and resumption still land (they select before revealing).
- [x] 3.2 Update `src/CLAUDE.md`'s "One file at a time" note (sections mount on first selection and then stay mounted under `hidden`).

## 4. Stories and verification

- [x] 4.1 Storybook: a commit-detail and a pull-request story with one-word edits, a long Markdown line with wrap on, in both layouts.
- [x] 4.2 `bun run build`, `bun run lint`, `bun test` (themeContrast included); `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`.
- [x] 4.3 Visual check in Storybook, light and dark, desktop and phone: emphasis legible, wrap aligned, the selected file renders and a second file builds on selection.
