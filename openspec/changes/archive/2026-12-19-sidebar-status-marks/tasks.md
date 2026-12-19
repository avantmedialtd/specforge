## 1. Build mark

- [x] 1.1 Add `ChecksMark` to `PullRequestSignals.tsx`: one glyph per state, worded and decorative forms
- [x] 1.2 Use it in the pull-request view's header (worded) and the change header's chip (decorative)
- [x] 1.3 End a pull-request row's and a merged row's line 1 with it, after the Updated badge, and drop it from line 2's cells
- [x] 1.4 Render the favorite toggle before the meta on a two-line row

## 2. Repository row

- [x] 2.1 Show the failing-build count before the counts and add it to the row's accessible name
- [x] 2.2 Step a zero change count back

## 3. Change rows

- [x] 3.1 Give the task-progress meter its complete state and its in-progress ceiling
- [x] 3.2 Show the full meter in place of the completion disc on logical, merged and flat change rows
- [x] 3.3 Lead the uncommitted-spec label with the warn dot

## 4. Verification

- [x] 4.1 Update the tree's and the chip's tests and add tests for the rollup, the zero count and the mark's place
- [x] 4.2 Compare the sidebar before and after in Storybook: Forge dark and light, Mycelium dark
