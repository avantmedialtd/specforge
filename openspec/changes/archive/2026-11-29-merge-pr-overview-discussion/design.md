# Design

## Context

`WORKSPACE_TABS` in `src/pullRequestWorkspace.ts` names the tabs; `PullRequestView.tsx` renders one `tabpanel` per tab, each inside a `PullRequestLoadingScope`. `PullRequestDiscussion` already renders its children (the conversation) followed by the thread index, so it moves as one unit.

## Decisions

- **Overview absorbs Discussion, rather than a new combined name.** Overview is the first-visit default and already the target of the checks and reviews jumps; keeping its id keeps saved records, `pr-panel-overview` and every existing jump valid.
- **Order: description, reviews, checks, conversation, threads.** Reviews and checks are a few lines and are the targets of header jumps; the conversation is unbounded, so it goes below them rather than pushing them off screen.
- **Counts on headings, none on the Overview tab.** A number on a tab called Overview would not say what it counts. The header's unresolved-threads button remains the at-a-glance signal.
- **Migrate stored `discussion` records on read** (`storedPresentation`), instead of dropping them as invalid, so a remembered file place survives. Nothing writes `discussion` any more, so the mapping is one-way and needs no version bump of `specforge.prWorkspace.v1`.
- **Keyboard tab traversal uses `WORKSPACE_TABS.length`** rather than the literal 3 it had.

## Risks

- A long conversation makes Overview long. The header's summaries jump straight to checks, reviews and the thread index, which is the existing mitigation for depth.
