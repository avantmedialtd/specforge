# Submit a Desktop Review Without an Operating-System Prompt

## Why

Pressing Submit in the Finish-review sheet opened a native dialog asking the same question again, listing the counts the sheet already shows. It added a step to every review and protected nothing the freeze does not already protect: the frozen revision is what posts, whatever the form holds afterwards.

## What Changes

- On the desktop, Submit freezes the stored revision and accepts it at once; no operating-system dialog opens.
- The freeze, the acceptance checks, the journal and the one-operation fence are unchanged.
- The browser skin keeps its in-page question for now.
- The requirement *Native Confirmation Freezes One Exact Draft Revision* is renamed *A Submission Freezes One Exact Draft Revision*, and the two requirements that cite it follow.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `pull-request-actions`: the confirmation requirement is renamed and the desktop prompt removed.
- `pr-review-workspace`: *Persistent Finish-Review Sheet* cites the renamed requirement.
- `web-ui`: *Command Transport Mirrors the In-Process Command Surface* cites the renamed requirement.

## Impact

- `crates/specforge/src/review_confirmation.rs` and `commands.rs` (`submit_review` no longer takes a window or shows a dialog); comments and agent guides. The dialog plugin stays for the folder picker.
