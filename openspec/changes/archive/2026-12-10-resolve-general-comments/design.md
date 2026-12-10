## Context

`act_on_pull_request` resolves a BitBucket thread by POSTing to `/comments/{root}/resolve` and reopens it with a DELETE. BitBucket accepts this for every top-level comment (`403` only for "not a top-level comment"). The detail reader already reads each comment's `resolution`, but uses it only for inline roots.

## Decisions

- **Resolution travels on the conversation entry, not the comment.** `ConversationEntry.resolved: Option<bool>`: `Some` exactly for a BitBucket top-level general comment, `None` for its replies, every GitHub comment and every review summary. `null` tells the page that the comment can't be resolved, so it needs no provider knowledge of its own.
- **Reuse `ResolveThread` / `UnresolveThread`.** On BitBucket a thread's id is already its root comment's number, so a general comment's number works as the same id. The service's known-thread guard accepts an id that names a cached review thread *or* a cached conversation entry whose `resolved` is `Some`. Anything else, including a reply, is still refused as an unknown thread before any request is sent.
- **Fold only the resolved comment itself.** The conversation is a flat list in submission order and carries no parent links, so a resolved comment folds to its heading (author, Resolved, Show comment) and its replies stay where they are. Grouping replies under their root is a separate change.
- **No count change.** The Discussion tab's unresolved badge counts review threads. It does not count resolvable comments, because BitBucket's own header doesn't count them either.
