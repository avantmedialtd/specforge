## 1. Pending wash

- [x] 1.1 Add `checksWash` to `pullRequestSnapshot.ts` and narrow `marksBuild` to failing
- [x] 1.2 Turn `Row`'s `checksPassing` into `checksWash` and set it on pull-request and merged rows
- [x] 1.3 Wash the pending chip
- [x] 1.4 Add the pending wash and its hover to `base.css`, before the selection rules
- [x] 1.5 Say "Checks pending" in a washed row's tooltip

## 2. Verification

- [x] 2.1 Update the tree's, the chip's and the tooltip's tests for the pending wash and the missing ring
- [x] 2.2 Gate text on `--accent-tint` in `themeContrast.ts` and record Mycelium's faint ink
- [x] 2.3 Look at the sidebar in Storybook: Forge and Mycelium, light and dark
