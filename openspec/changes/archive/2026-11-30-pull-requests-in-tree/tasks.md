# Tasks

## 1. Rust: repository membership in the links

- [x] 1.1 `PullRequestRepositories` and `PullRequestLinks.repositories` in `pull_request_links.rs`: destination or head agreement, URL-less rows excluded, sorted and deduplicated `repo_ids`, entries in input order
- [x] 1.2 Tests for every arm of the rule (destination only, head only, neither, empty head, no URL, two clones, a disabled or flat workspace never an input, linked worktrees' repositories always included), written to hold under `cargo mutants --in-diff`
- [x] 1.3 `wire_shape.rs` covers the new field

## 2. Rust: retire the panel position

- [x] 2.1 Remove `PanelPosition`, the `panel_position` fields and view fields, and both setters from `settings.rs`; a test that a file carrying `panelPosition` loads and that the key is gone after a write
- [x] 2.2 Remove `pull-request-panel-moved` from `events.rs` and every forwarder
- [x] 2.3 Remove `set_bitbucket_panel_position` and `set_github_panel_position` from `specforge` (commands, handler list, `build.rs`'s `APP_COMMANDS`, capabilities) and `specforge-web` (dispatch arms, SSE, their tests)
- [x] 2.4 `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` and `cargo test` pass

## 3. Frontend: the model

- [x] 3.1 `src/types.ts` and `src/api.ts`: `repositories` on the links; the panel position type, payload, setters and event listener removed
- [x] 3.2 `src/pullRequestTree.ts`: `treePullRequests`, `placePullRequests`, `branchGroups`, `otherRepositories`, `pullRequestNodePath`, `treeNotices`, and the node-id helpers
- [x] 3.3 `src/pullRequestTree.test.ts` covers placement, grouping, both orders, the heading rule, node paths ignoring case, and each notice

## 4. Frontend: the tree

- [x] 4.1 Branch groups in `RepoNode`: `role="group"` with the branch as its name, an `aria-hidden` heading, the heading omitted for a lone default-branch group
- [x] 4.2 Pull-request rows on `Row`: two lines, the shared signal cells and markers, the stale treatment, the browser skin's title link, no follow-focus, no favorite
- [x] 4.3 Top-level rows: the pull-request count, and a repository with pull requests but no change as a disclosure row
- [x] 4.4 The "Other repositories" section and its disclosure rows
- [x] 4.5 The provider notices beneath the tree
- [x] 4.6 Single-instance change rows drop the branch chip
- [x] 4.7 The model is memoized and structurally shared, so an unchanged refresh re-renders no row

## 5. Frontend: the shell

- [x] 5.1 `App.tsx`: hand both snapshots and the links to the tree; resolve a pull-request address to its node path for reveal and selection
- [x] 5.2 Remove the panels, `panelsAt`, both reserves, the `.rail-column` wrapper and the panel half of `railHasOccupant`
- [x] 5.3 Retire `PullRequestPanel.tsx`, moving what the pull-request view and the chip still import (signal cells, markers, labels, the snapshot sources) to a module of their own; remove the worktree marker, the panel filter and the stable-order helpers with their tests
- [x] 5.4 Settings: no panel positions in Layout, no slot line on an integration's card

## 6. Styles

- [x] 6.1 Branch heading, pull-request row, section label, count and notices in `base.css`, with any new token in all five themes; the panel's rules removed
- [x] 6.2 Narrow-sidebar and coarse-pointer behaviour checked

## 7. Docs

- [x] 7.1 `src/CLAUDE.md`, `crates/CLAUDE.md` and `README.md` follow the move

## 8. Verification

- [x] 8.1 `bun run lint`, `tsc`, `bun test`
- [x] 8.2 The mutation gate on the Rust diff
- [x] 8.3 The tree in a browser against the running service: a repository with a change and its pull request, a not-checked-out branch, the other-repositories section, a notice, at desktop and phone width, light and dark
