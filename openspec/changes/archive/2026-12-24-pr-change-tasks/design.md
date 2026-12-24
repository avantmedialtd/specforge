# Design

## Which tasks

The tasks are those of the `tasks.md` the pull request itself lists, as of its head commit: the same file the Change tab renders. A change whose `tasks.md` the pull request deletes or does not list shows no tasks, since nothing outside the listed files is read (*The Change Tab*). The linked worktree's local copy is not used: it may be ahead of or behind what is under review.

## One set of reads

The Change tab owned its reads. Two owners would send a modified `tasks.md` twice and could each retry a failed read by themselves, against "once per commits" and "the reader alone starts Try again". The reads move into one hook the view owns (`useArtifactReads`); the Change tab and the Tasks tab both ask it, and a read answered, under way or failed for one is the same for the other.

## Eager reads are bounded

A pull request that archives many changes moves many `tasks.md` files, each needing a read. Reading all of them on open would spend the detail budget on a view the reader may never look at, so only the first four changes by name are read on open; any further one shows a Read tasks control.

## Parsing

A task is a line `taskProgress` counts, so the list and every count agree. A group is the nearest heading above a task. The text is untrusted and renders as plain escaped text with backtick spans as code; nothing in it is a link, an image or markup.

## A tab, not a section of Overview

The tasks first sat under Overview's description; the user asked for a tab beside Files. The tab is offered by what the files list (a touched change with a `tasks.md` it does not delete), never by what a read answers, so the strip does not change as a read lands; a tasks file that turns out to hold no task says so in the tab.
