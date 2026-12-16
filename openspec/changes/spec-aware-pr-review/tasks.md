## 1. Decisions

- [x] 1.1 `src/pullRequestChange.ts` (pure, tested in `src/pullRequestChange.test.ts`): the changes a file list touches (active and archived paths), each change's artifacts in order with their status, whether an added file arrived whole (reconstruct its text from its hunks, honouring the no-newline flag), and tasks progress from Markdown checkboxes (`pr-review-workspace`: *The Change Tab*).
- [x] 1.2 `src/pullRequestWorkspace.ts`: the conditional `change` tab between Overview and Discussion in `WORKSPACE_TABS` handling, keyboard order, saved-tab fallback to Overview; tests (`pr-review-workspace`: *PR Working Views and Resumption*).

## 2. Tab

- [x] 2.1 `src/components/PullRequestChangeTab.tsx`: selector, artifact sections, pull-request Markdown mode, read-only tasks with count, Diff control (select the file in Files through the existing jump path), reads through `get_pull_request_file_text` once per commits with failure wording.
- [x] 2.2 Wire into `src/components/PullRequestView.tsx` (tab bar, panel, detached window too).

## 3. Stories and verification

- [x] 3.1 Storybook: a pull request adding a change (rendered from hunks), one modifying `tasks.md` (answered text read), and one with two changes.
- [x] 3.2 `bun run build`, `bun run lint`, `bun test`; `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`.
- [x] 3.3 Visual check in Storybook (desktop and phone), and that an artifact's raw HTML and mermaid fence stay inert.
