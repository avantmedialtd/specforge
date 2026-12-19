## 1. Passing wash

- [x] 1.1 Add `marksBuild` to `PullRequestSignals.tsx` and draw the build mark on a tree row and a chip for failing and pending only
- [x] 1.2 Give `Row` a `checksPassing` state and set it on pull-request and merged rows
- [x] 1.3 Wash the passing chip
- [x] 1.4 Add the wash and its hover to `base.css`, before the selection rules
- [x] 1.5 Say "Checks passing" in a washed row's tooltip

## 2. Verification

- [x] 2.1 Update the tree's and the chip's tests; add tests for the wash, the missing mark and the tooltip
- [x] 2.2 Gate text on `--ok-tint` in `themeContrast.ts` and record Mycelium's faint ink
- [x] 2.3 Look at the sidebar and the chip in Storybook: Forge and Mycelium, light and dark; measure contrast on washed rows in all six themes
