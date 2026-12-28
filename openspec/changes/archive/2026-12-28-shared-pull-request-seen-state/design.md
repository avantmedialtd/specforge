# Design

## Context

`src/hooks/usePullRequestUpdates.ts` keeps the update badges' baselines in `window.localStorage` under `specforge.prSeen.v1`, as a JSON list of `[key, baseline]` pairs. The desktop app's windows share one origin and so one list; each browser keeps its own; the service knows nothing of either. What counts as news (`src/pullRequestUpdates.ts`) reads a row and a baseline and nothing else.

The service already keeps one piece of per-pull-request reader state in a file of its own, the review progress (`review-progress.json`, `review_progress.rs`), read afresh by every call so that a second SpecForge on the same configuration directory sees it.

## Goals / Non-Goals

**Goals:**

- One set of baselines for every window and browser tab of a SpecForge.
- A local program can read which pull requests SpecForge badges, and hears when one is read.
- The comparison stays where it is, in TypeScript, untouched.

**Non-Goals:**

- Computing the badges in the service. The service stores strings it does not interpret.
- A count of updated pull requests as a command. A reader that has the lists and the baselines counts for itself.
- Badges in the terminal UI.
- Sharing the per-window memory of what a view read more recently than its row (`actedAt`, `behind`). It describes one window's session.

## Decisions

### The service stores the baselines in a file of their own

`pull-request-seen.json`, a JSON list of pairs in the order the frontend kept them, since that order is what the frontend's bound evicts by. `PullRequestSeenStore` follows `ReviewProgressStore`: read afresh per call, replaced atomically, a file that does not parse moved aside before the first write.

- *Rejected: a key of `settings.json`.* The list is some tens of kilobytes and is rewritten whenever a pull request is read; the settings file is small, hand-readable and read by other tools.
- *Rejected: the baselines in the service's memory, written through.* A standalone `specforge-serve` beside the desktop app would answer with what it loaded at start.
- *Rejected: an object keyed by pull request.* The order would then depend on the JSON library on each side.

### The frontend sends changes, not the list

`update_pull_request_seen({ seed, adopt, set, remove })`. The service applies it under the store's lock and answers nothing. Two windows that each change a different pull request both land, where two whole-list writes would lose one.

- *Rejected: `set_pull_request_seen(list)`.* Read-modify-write over an asynchronous transport, with a window per client to overwrite the other's acknowledgement.

### The tree's writes are conditional, and an acknowledgement wins

Two kinds of write meet. The tree establishes a baseline for a pull request listed for the first time, and fills in a signal a baseline lacks; a view acknowledges the pull request it shows, and knows more: a head it read after a push, the comments after the reader's own action. On local storage both ran in one synchronous pass. Over an asynchronous transport they race, in one window and between a detached window and the main one, and both act on the same event: the poll that brings a push's new head usually brings its reset checks too, so the tree's fill-in, made from the list it read a moment earlier, would put the previous build back over the acknowledgement, and the badge would return on the pull request being read.

So neither of the tree's writes is unconditional. A first observation travels as a `seed`, stored only while the service holds no baseline for that key. A fill-in travels as an adoption, `[key, from, to]`, stored only while the service still holds `from`, the baseline it was made from. Both rules compare strings, so the service still interprets nothing. An acknowledgement stays a plain `set`: it is meant to replace whatever is held.

A stored value the frontend cannot read as a baseline, written by a version with another grammar, is replaced the same way: an adoption from that value to the row's signals, so it too yields to an acknowledgement.

Within a window, requests are sent one at a time, and each is a read, what is made of the answer, and the write.

- *Rejected: a compare-and-set for every write.* An acknowledgement is meant to replace whatever is held.
- *Rejected: ordering in the frontend alone.* A detached pull-request window is another client.
- *Rejected: removing an unreadable value and seeding in one update.* It would also remove an acknowledgement that landed in between.

### An acknowledgement is made from what the service holds

A view acknowledges by comparing the baseline with the one it wants and writing when they differ. Compared with the copy held in the window, a lost notice makes it skip a write that is needed, and the badge then stays on the pull request being read until its signals change. So the view reads the list first, in the same queued step as its write, and acknowledges again at each refreshed row and each time the page becomes visible: one that the service refused, or that was replaced from elsewhere, is made again without waiting for news. It does not re-run on a change of the held baseline: two views that know different things about one pull request would then overwrite each other without end.

### Notices leave in the order the writes were stored

The service raises the notice while it still holds the store's lock. Two writes of one key are then heard in the order they were stored, and every client ends on the later one.

### The frontend's list is the service's, never ahead of it

The frontend holds the list from `get_pull_request_seen` and applies each `pull-request-seen-changed` to it. Its own writes change nothing locally: the badge clears when the notice comes back, a local round trip later. Every client therefore applies the same changes in the same order.

```mermaid
sequenceDiagram
    participant V as Pull-request view
    participant S as AppService
    participant T as Tree, other windows, other readers
    V->>S: update_pull_request_seen({ set: [[key, baseline]] })
    S->>S: read file, apply, write file
    S-->>V: pull-request-seen-changed
    S-->>T: pull-request-seen-changed
    Note over V,T: each applies the change to its list
```

- *Rejected: applying a write locally at once.* The client's own notice then has to be told from another client's and skipped, and a re-read has to re-apply writes still in flight. That is a client identity on the wire and a queue, to save a few milliseconds.

### The list is read again before baselines are established

Notices are lossy: a stream that reconnects has missed what was sent meanwhile. Seeding from a list that lacks a key the service holds would replace that pull request's baseline with its current signals and lose its badge. So each time the pull-request lists refresh, the frontend reads the baselines again and seeds from that answer. A missed notice is thereby made up at the next refresh, with no timer and no replay. The lists refresh only when a row changes, which can be hours, so a page that becomes visible again reads the baselines too: that is when a suspended tab comes back, and when its stream is restored. A notice that arrives while a read is in flight marks the read as out of date, and it is repeated.

- *Rejected: re-reading on the replayed `cache-updated` that follows a stream restore.* That event also fires at every file change of every workspace.

### Until the list has arrived, nothing is badged and nothing is written

A first observation establishes a baseline quietly. With an empty list every pull request would look like a first observation and be given its current signals, over whatever the service holds. The hooks therefore do nothing until the first answer, and the acknowledging view acknowledges once it has come.

### Local storage is adopted once

On the first answer, the pairs under `specforge.prSeen.v1` are sent as one `seed`, which the service keeps for the keys it lacks, and the entry is removed once that is stored. If the write fails the entry stays for the next read, and the list that was read is badged by meanwhile. The service's baseline wins for a key both hold: whichever web view comes first has already spoken for it.

- *Rejected: starting empty.* Every pull request the reader has not caught up with would lose its badge at the upgrade.

### The service bounds what it stores and interprets nothing

Keys of at most 512 bytes, baselines of at most 256, 2048 pairs. The frontend keeps its own bound of 512, which spares a pull request that is still listed; the service's is a ceiling against a client that sends without end, and drops the oldest. A baseline's grammar is the frontend's to check, as it does on every read (`baselinesOf`): a value it does not recognise is left out, and replaced with the row's signals by an adoption over that value.

### Both commands are local review-progress operations

They are granted where `get_review_progress` and `set_file_viewed` are: the main and pull-request windows, and every bind of the web server. A detached pull-request window acknowledges the pull request it shows, so it needs both.

## Risks / Trade-offs

- **A badge clears a round trip later than before** → local, a few milliseconds; the view that acknowledged is showing the pull request, not its badge.
- **Two clients write one key at once** → the later `set` stands, as it did between two windows on local storage, and neither a `seed` nor an adoption replaces it. Both sets are baselines of the same pull request taken moments apart.
- **A tree elsewhere fills in what a view knew to be stale** → a view that acknowledged a signal as unknown keeps the tree of its own window from adopting the row's older value (`behind`), but not the tree of another window or of a browser tab, which adopts it at its next refresh; the next poll then reports the reader's own comment or push as news. It was so between a detached window and the main one; sharing the baselines extends it to every client. The memory stays per window (see Non-Goals).
- **Every acknowledgement reads the list first** → one more local request per look and per refreshed row of an open view.
- **A second SpecForge on the same directory writes the file** → its clients hear its notice and this one's do not; this one's read at the next refresh picks it up.
- **A browser's separate baselines merge into the service's** → for a key both hold the service's wins, so a pull request read in the app and unread in that browser becomes read. That is the point of sharing them.
- **The file is rewritten at each acknowledgement** → at most 2048 short pairs, atomically; the review progress is rewritten at every viewed file.
