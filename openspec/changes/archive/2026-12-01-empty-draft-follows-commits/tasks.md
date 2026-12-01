# Tasks

## 1. Service

- [x] 1.1 `review_actions::empty_and_stale`: no summary, no item, known commits that differ from the basis
- [x] 1.2 `review_action_state` recovers such a draft through `recover_review_draft_stale_basis` and keeps the stored draft when the recovery refuses
- [x] 1.3 Tests: the rule's arms; a push moves an empty draft once and a second read writes nothing; a draft with content stays stale; a refused gate moves nothing

## 2. Pull-request view

- [x] 2.1 `reviewBlockNotice` in `src/reviewActions.ts`, with its tests
- [x] 2.2 `PullRequestReviewBlocked` above the Overview and Files content, with the stale draft's recovery in place, and its styles
- [x] 2.3 The draft editor moves an unsaved form edit onto a newer revision that left the summary and decision alone, with tests for the move and for the remaining conflict

## 3. Verification

- [x] 3.1 `openspec-app` tests, clippy, fmt and the mutation gate on the diff
- [x] 3.2 Frontend tests, type-check, lint and the production build
- [x] 3.3 The banner checked in a browser at desktop and phone width, light and dark
