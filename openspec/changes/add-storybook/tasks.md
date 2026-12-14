# Tasks

## 1. Tooling

- [x] 1.1 Add `storybook` and `@storybook/react-vite` (^11.0.5) to `devDependencies` in `package.json` and update `bun.lock`; verify with `bun install --frozen-lockfile`.
- [x] 1.2 Add the `storybook` and `storybook:build` scripts to `package.json` (`component-workbench`: *Workbench Commands*); verify both run.
- [x] 1.3 Add `storybook-static` to `.gitignore` and to `.oxlintrc.json`'s `ignorePatterns`; verify `git status` and `bun run lint` are clean after a static build.
- [x] 1.4 Add `.storybook` to `tsconfig.json`'s `include`; verify a deliberate lint error in `.storybook/` is reported by `bun run lint`.

## 2. Workbench configuration

- [x] 2.1 Write `.storybook/main.ts`: story glob, the Vite framework, telemetry and crash reports off (`component-workbench`: *The Workbench Reports Nothing*), backgrounds and docgen off (design D4); verify the dev server starts with no notice.
- [x] 2.2 Write `.storybook/preview.tsx` and `.storybook/preview.css`: the application's stylesheets, the Theme and Scheme toolbar, the `applyAppearance` decorator, the scrolling canvas (`component-workbench`: *Stories Render in the Application's Themes*); verify the stamp and background in a headless browser for each theme.
- [x] 2.3 Write `.storybook/transport.ts` and install it from the preview with the `get_appearance` default (`component-workbench`: *Commands Are Answered by the Story*); verify no story requests `/api/*`.

## 3. Stories

- [x] 3.1 Add props-only stories: `src/components/EmptyState.stories.tsx`, `ChoiceGroup.stories.tsx`, `quotaMeter.stories.tsx`, `changeMarks.stories.tsx`, `PullRequestChip.stories.tsx` (`component-workbench`: *Stories Sit Beside Their Component*); verify each renders without a console error.
- [x] 3.2 Add `src/components/MarkdownView.stories.tsx` (workspace and pull-request modes, with highlighting, mathematics and a diagram) and `DiffView.stories.tsx` (every file status and content kind); verify by screenshot.
- [x] 3.3 Add `src/components/QuotaPill.stories.tsx`, answered through `parameters.commands`; verify the pill renders the declared quota.

## 3b. Whole screens

- [x] 3b.1 Let `App` take an optional `history` and pass it to `useAddress` (`src/App.tsx`, `src/hooks/useAddress.ts`); verify the application's own mount is unchanged by `bun test` and `bun run build`.
- [x] 3b.2 Write the world: `.storybook/world/diff.ts`, `documents.ts` and `world.ts` with `worldCommands(overrides)` (`component-workbench`: *Whole Screens Have Stories*); log unanswered commands with their arguments in `.storybook/transport.ts`.
- [x] 3b.3 Add `src/App.stories.tsx` (dashboard, proposal, design, tasks, spec, which-copy, files, file, archive, pull request and its Discussion and Files tabs, a commit, nothing registered) and `src/components/settings/Settings.stories.tsx` (five groups); verify each by screenshot with no unanswered command.

- [x] 3b.4 Cover the pull-request view's states (`component-workbench`: *Whole Screens Have Stories*): `.storybook/world/pullRequests.ts` (`pullRequestCommands`, a live draft, an awkward-content and a BitBucket detail) and `images.ts`; `src/PullRequest.stories.tsx` (reading, review progress, a draft, the review sheet, a submission running, paused and done, each blocking reason, each failed read, awkward content, images, BitBucket, merge confirmation, phone width); `src/components/PullRequestWindowRoot.stories.tsx`, with an `at` prop on `PullRequestWindowRoot`; provider states of the tree in `src/App.stories.tsx`. Verify each by screenshot with no unanswered command.

## 4. CI and documentation

- [x] 4.1 Add the `bun run storybook:build` step to the `frontend` job in `.github/workflows/ci.yml` (`component-workbench`: *The Workbench Is Built on Every Push*).
- [x] 4.2 Add the command to `CLAUDE.md`'s table and the workbench section to `src/CLAUDE.md`.

## 5. Verification

- [x] 5.1 `bun run lint`, `bun run build` and `bun test` pass, and `dist/` contains no story code.
- [x] 5.2 `bun run storybook:build` succeeds.
- [x] 5.3 Walk the spec's scenarios against a running `bun run storybook` in a headless browser: theme and scheme stamps, a diagram redrawn on a toolbar change, a tall story scrolling, an unanswered command's error, no `/api/*` request. No Rust changed, so `cargo test` and the desktop shell are not exercised.
