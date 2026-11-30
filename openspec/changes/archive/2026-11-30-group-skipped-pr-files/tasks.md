# Tasks

## 1. Skipped section

- [x] 1.1 Divide the navigator tree into sections (`groupNavigatorTree` in `src/diffFiles.ts`), with tests
- [x] 1.2 The Skipped section row in `DiffView`'s navigator, opening for the current file
- [x] 1.3 The host groups only with no query and the All filter
- [x] 1.4 Styles for section rows and their counts

## 2. File groups: service

- [x] 2.1 `review_groups.rs`: the group, its validation and `GroupRule`, with tests
- [x] 2.2 `reviewFileGroups` in settings, keyed by repository, with its reader, compiled rule and setter
- [x] 2.3 `group` per file and `groups` on the review-progress read
- [x] 2.4 `AppService::set_review_file_groups` and the `review-file-groups-changed` event
- [x] 2.5 `get_review_file_groups` / `set_review_file_groups` on the desktop and the web transport
- [x] 2.6 Wire-shape fixtures for the new types and fields

## 3. File groups: view

- [x] 3.1 Types and API wrappers; the view reloads progress on the event
- [x] 3.2 A section per group in the navigator, open by default, closed state kept per surface
- [x] 3.3 Previous and Next, and the file position, follow the tree's order
- [x] 3.4 "Group in review" in Settings → Integrations, a block per repository

## 4. Verification

- [x] 4.1 `cargo test`, clippy and fmt pass
- [x] 4.2 `bun test`, `bun run lint` and the type check pass
- [x] 4.3 Mutation run on the changed service lines
