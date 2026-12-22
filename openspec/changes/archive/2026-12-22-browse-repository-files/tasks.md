## 1. Core listing

- [x] 1.1 Extend `openspec-core/src/{files,git,lib}.rs` for all file types and exact path eligibility; test Git ignores, flat exclusions and mixed paths (`workspace-file-browser`: *Ignore-Respecting Markdown Enumeration*).
- [x] 1.2 Guard worktree comparisons in `files.rs` and test symlinks and non-regular entries (`workspace-file-browser`: *Client-Derived Folder Tree*).

## 2. Service and adapters

- [x] 2.1 Update `openspec-app/src/service.rs` listing, bounded reads and watch guard; test selection, ignored files and image classification. Mirror preview types in `src/types.ts` and cover `openspec-app/tests/wire_shape.rs` (`workspace-file-browser`: *Guarded Workspace File Read*; `document-watch`: *Per-Document Watch Registration*).
- [x] 2.2 Update `specforge/src/commands.rs`, `specforge-web/src/dispatch.rs`, `src/api.ts` and `.storybook/world/world.ts`; verify dispatch and type checking (`workspace-file-browser`: *Cross-Frontend Command Surface*).

## 3. Shared preview

- [x] 3.1 Update `src/components/FileBrowserView.tsx` and `README.md` for mixed listings and delayed markers; verify filtering and opening a source path (`view-routing`: *File Addresses*).
- [x] 3.2 Render previews in `src/components/DocumentView.tsx` and `FilePreview.tsx`, using `src/detail/refreshPolicy.ts`, `src/diffHighlight.ts` and `src/styles/base.css`; test literal code, images, unsupported files and refresh (`workspace-file-browser`: *File Previews*; `reader-window`: *Reader Window Surface*).

## 4. Verification

- [x] 4.1 Run `bun run lint`, `bun test`, `bun run build`, `cargo fmt --all -- --check`, workspace Clippy and `cargo test --workspace`.
- [x] 4.2 Smoke-test the browser and reader with mixed files, navigation and refresh in `bun run wt:dev` or the shared served UI.
