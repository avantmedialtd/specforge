## 1. Core: a commit file's text (openspec-core)

- [x] 1.1 `crates/openspec-core/src/git.rs`: read one changed file's new version in a commit as text on `commit_file_blobs`' recipe (bounded git processes, object ids from git only, literal pathspecs, `--end-of-options`), refusing deleted, > 8 MiB, NUL or invalid UTF-8 (`commit-graph`: *Commit File Text Reads*). Tests beside the existing blob tests.

## 2. Service (openspec-app)

- [x] 2.1 A `FileTextOutcome` / `PullRequestFileTextOutcome` (`text` with lines, `changed`, `failed` with the image read's reasons plus `refused`), `#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]`; extend `tests/wire_shape.rs` and mirror in `src/types.ts`.
- [x] 2.2 `pull_request_cache.rs`: keep a file's text under `keep_fetched`'s terms; answer `changed` exactly when `file()` would; drop on other commits.
- [x] 2.3 `github_detail.rs` / `bitbucket_detail.rs` / `pull_request_read.rs`: the text read over the injected I/O: one contents GET (raw) or one `src` GET of the new path at the head, classified as file/image reads are, budgeted and deadlined, no redirect, `.`/`..` refused before sending (`pull-request-viewer`: *Pull-Request File Text Reads*; `github-pull-requests`: *GitHub Privacy and Safety*; `bitbucket-pull-requests`: *Privacy and Safety*). Hermetic tests for each outcome and the request shape.
- [x] 2.4 `service.rs`: `AppService::pull_request_file_text` and `commit_file_text`, re-checking enabled flag and generation before the request.

## 3. Commands

- [x] 3.1 Register `get_pull_request_file_text` and `get_commit_file_text` in `crates/specforge/src/commands.rs`, `lib.rs` `generate_handler!`, `build.rs` `APP_COMMANDS`, `crates/specforge/capabilities/pull-request.json` (the pull-request window calls the first), `crates/specforge-web/src/dispatch.rs`, and `src/api.ts`.

## 4. Frontend

- [x] 4.1 `src/diffContext.ts` (pure, tested): gaps above/between/below hunks, a step's revealed lines (20 or the whole gap), old numbers from hunk offsets, joining hunks when a gap closes (`diff-view`: *Hidden Context Can Be Expanded*).
- [x] 4.2 `src/components/DiffView.tsx`: a `readText` host prop; expand controls in hunk headings and below the last hunk; expanded rows as context rows (`data-expanded`, no slot/action/anchor), highlighted as the new side, in both layouts; per-file expansion state dropped with a new `files` array; failure wording beside the control.
- [x] 4.3 Hosts: commit detail passes a reader over `get_commit_file_text`; the pull-request view over `get_pull_request_file_text`, re-reading the pull request on `changed`.
- [x] 4.4 Stories for an expanded commit file and pull-request file (Storybook answers the new commands in `.storybook/world/`).

## 5. Verification

- [x] 5.1 `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME cargo test --workspace`, `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME bun run coverage`.
- [x] 5.2 `bun run build`, `bun run lint`, `bun test`.
- [x] 5.3 Mutants over this change's openspec-core and openspec-app diff (openspec-app files with `-f 'crates/openspec-app/src/*.rs'`; openspec-core's git file with its own test target), no survivors.
- [x] 5.4 Browser loop (`specforge-serve` + `bun run dev`) on a local repository's commit: expand above, between and below; Storybook for the pull-request view.

## 6. Review and live-check corrections

- [x] 6.1 **Fix-mode correction (live check):** the expand controls followed the heading's text and scrolled off with it (53 of 60 past the file's right edge on commit 0008cc3). They now lead their heading row in a gutter lead pinned `sticky; left: 0` in the sideways scroller, as wide as the columns before the code (`--diff-action-room` included), holding the host's extra and then the controls; the row below the last hunk likewise. Measured headlessly on that commit through an isolated `specforge-serve`: all 156 controls inside their file's visible width at scrollLeft 0 and scrolled fully right, unified and side by side.
- [x] 6.2 **Fix-mode correction (review):** a step that takes away the pressed control (down/up giving way to all, or a gap closing) returned the focus to the gap's remaining control, else the hunk's heading (`tabIndex` -1), else the file toggle; fakeDom test walks a 25-line gap closed by keyboard in both layouts.
- [x] 6.3 **Fix-mode correction (review):** a joined heading keeps its range and controls while the hunk above is folded (`bare` also requires the hunk above unfolded); tested.
- [x] 6.4 **Fix-mode correction (review):** styles for `.diff-hunk-lead`, `.diff-expand*` (small muted icon buttons, hover ground, focus ring, dimmed while reading, a reduced-motion-safe pulse on the one reading), `.diff-hunk--joined` and `[data-expanded]` numbers, from existing tokens only.
- [x] 6.5 **Fix-mode correction (review):** a refused or mismatched text is final for its file (`TextRefusal`): its controls go, its words stay, nothing is read again. A BitBucket `unavailable` in a pull request from a fork is worded as such and final.
- [x] 6.6 **Fix-mode correction (review):** `endReached` also when the last hunk has a removed line without a newline; `shownHunks` memoised per hunks array, so files sharing `NO_EXPANSION` no longer evict each other.
- [x] 6.7 **Fix-mode correction (review):** BitBucket's text and image reads send nothing for a cached head (and, for images, base) that is not 7 to 40 hex digits.
- [x] 6.8 **Fix-mode correction (review):** kept text is one `Arc<str>` per file, answered without a copy (`FileLines` serializes its lines), within a 32 MiB cache-wide ceiling that drops the least recently used details' texts first.
- [x] 6.9 **Fix-mode correction (review):** while a read runs every control of the file is `aria-disabled` and the reading one `aria-busy`.
- [x] 6.10 Gates re-run after the corrections: build, lint, bun test, storybook:build, fmt, clippy, cargo test, coverage, mutants on both crates' changed lines.
