# Tasks

## 1. Frontend

- [x] 1.1 The draft editor's `submit` resolves to whether this submission ended with the review submitted, read from the state read after it
- [x] 1.2 The composer tells its host when its submission submitted the review
- [x] 1.3 The sheet closes then, without the dismissal's save, returns focus to Finish review and announces the submitted review there
- [x] 1.4 The submitted review's wording moves to `reviewActions.ts`, shared by the status block and the announcement
- [x] 1.5 Tests: a submitted review closes the sheet and announces it; a paused, cancelled or refused submission keeps it open; `submit`'s answer on each path

## 2. Verification

- [x] 2.1 Frontend tests, type check, lint and build
- [x] 2.2 Headless check of the browser skin: confirm a faked submission and see the sheet close
