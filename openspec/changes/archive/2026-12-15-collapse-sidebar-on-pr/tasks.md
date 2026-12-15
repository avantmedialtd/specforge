## 1. Sidebar behavior

- [x] 1.1 Keep temporary collapse distinct from hiding in `src/hooks/useSidebarVisibility.ts` and cover entry, manual expansion, identity changes and exit in `src/hooks/useSidebarVisibility.test.tsx` with Bun (`spec-browser`: *Side-Pane Visibility Toggles*).
- [x] 1.2 Wire `src/App.tsx`, `src/components/SplitPane.tsx`, `src/components/icons.tsx` and `src/styles/base.css` to show an icon strip; check its actions and the selected row on expansion (`spec-browser`: *Side-Pane Visibility Toggles*, *Settings Entrypoint in Sidebar Footer*, *Archive Entrypoint in Sidebar Footer*).

## 2. Verification

- [x] 2.1 Run `bun run lint`, `bun test`, `bun run build` and `cargo test`.
  - Frontend checks passed. With Bitbucket environment overrides removed, the unrelated `openspec-core` monitor test `dropping_a_monitor_aborts_its_task_in_the_middle_of_a_batch` timed out waiting for a HEAD event on macOS, including in isolation.
- [x] 2.2 Smoke-test the shared shell with `bun run wt:dev` and browser fixtures: check PR entry, restore, navigation, rail independence and detached opening (`spec-browser`: *Side-Pane Visibility Toggles*).
