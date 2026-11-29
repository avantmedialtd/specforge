# Merge the Pull-Request Discussion Tab into Overview

## Why

The pull-request workspace splits what a reviewer reads before the diff across two tabs: Overview (description, reviews, checks) and Discussion (conversation, thread index). Both are short, both are read together, and the split costs a tab switch to see whether anyone has already replied to the description just read.

## What Changes

- The workspace has two tabs, Overview and Files. The Discussion tab is removed.
- Overview shows, in order: description, reviews, checks, conversation, review threads. Conversation order, the thread filter and thread jumps are unchanged.
- The count the Discussion tab carried moves onto the section headings: conversation entries on Conversation; thread roots, with unresolved labelled separately, on Review threads.
- The header's unresolved-threads summary and the "review item is no longer available" fallback both reveal the thread index inside Overview.
- A tab choice saved as Discussion reopens at Overview, keeping its saved file location.
- No provider read, command, event or Rust change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pr-review-workspace`: two working views instead of three; Overview owns conversation and the thread index; saved Discussion choices migrate.
- `pull-request-viewer`: the conversation is shown in Overview.
- `pr-content-loading`: the scenario for leaving Files names Overview as the destination.

## Impact

- `src/pullRequestWorkspace.ts` (tab list, stored-record migration), `src/components/PullRequestView.tsx` (tab strip, panels, section jumps), `src/components/PullRequestDiscussion.tsx` (heading counts), `src/styles/base.css` (count chip).
- Tests: `src/pullRequestWorkspace.test.ts`, `src/components/PullRequestReviewComposer.test.tsx`.
- Embedded images in conversation comments now sit in the first-shown panel, so near-viewport automatic loading reaches them once scrolled to, under the existing rules.
