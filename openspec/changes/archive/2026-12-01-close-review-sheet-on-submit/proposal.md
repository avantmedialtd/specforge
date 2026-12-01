# Close the Review Sheet on Submit

## Why

Submitting a review from the Finish review sheet left the sheet open over the pull request, showing "Review submitted." where Submit had been, so the reviewer had to close it by hand to see the review they had just posted. GitHub and BitBucket both close their review dialog once the review is submitted.

## What Changes

- When a submission started from the sheet ends with the review submitted, the sheet closes and focus returns to the Finish review control, which announces the submitted review (and its decision) to assistive technology. The view already reads the pull request again after a submission, so Overview shows the new review.
- A submission that stops paused, is refused, is cancelled in the browser's confirmation, or whose result cannot be read leaves the sheet open, showing its status, Resume and Abandon as before.
- Closing on submission saves nothing further: the submission saved the draft before it froze it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: a new requirement, *A Submitted Review Closes Its Sheet*, beside *Persistent Finish-Review Sheet*.

## Impact

- `src/hooks/useReviewDraftEditor.tsx` (`submit` resolves to whether the review was submitted), `src/components/PullRequestReviewComposer.tsx`, `src/components/PullRequestReviewSheet.tsx`, `src/components/PullRequestReviewStatus.tsx`, `src/reviewActions.ts` (the submitted review's wording, shared). Frontend only; no command or provider request changes.
