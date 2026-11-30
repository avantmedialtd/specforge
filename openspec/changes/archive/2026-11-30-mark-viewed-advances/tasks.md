# Tasks

## 1. The tree's mark

- [x] 1.1 `DiffNavigation.onMark`; the review-state icon as a button outside the Tab order, passive for skipped and unknown
- [x] 1.2 A target as tall as its row, a hover and focus treatment, and a larger target under a coarse pointer
- [x] 1.3 `reviewFileList` shows a file mark in flight

## 2. Marking advances

- [x] 2.1 One `markFile` for the box, the tree and `v`: marking the selected file viewed selects the next unreviewed file
- [x] 2.2 A hunk's mark that completes the selected file moves on when its progress lands
- [x] 2.3 Unmarking, another file's mark and a mark from elsewhere move nothing

## 3. Verification

- [x] 3.1 Tests: the navigator's mark control, the marks in flight, and the mounted advance cases
- [x] 3.2 Lint, type-check and the frontend tests
- [x] 3.3 Screenshots of the tree at desktop and phone width; `src/CLAUDE.md` updated
