// The markdown the world's changes and files hold. Written as real OpenSpec
// artifacts, so a document story shows the furniture a real one has: task
// lists, a diagram, a table, a formula, a scenario list.

export const proposal = `# Offline Sync

## Why

A mutation made without a connection is dropped today, and the person who
made it finds out only when their edit is missing an hour later. Field teams
work in basements and on ferries; "be online" is not advice they can take.

## What Changes

- Queue every mutation made offline and replay the queue, oldest first, when
  the connection returns.
- Surface a mutation the server refuses on replay as a **conflict**, with both
  versions, instead of discarding it.
- Show how many mutations are waiting in the status bar.

\`\`\`mermaid
flowchart LR
    edit[Edit] --> online{Online?}
    online -- yes --> post[POST /mutations]
    online -- no --> queue[(Queue)]
    queue -- reconnect --> post
    post -- 409 --> conflict[Conflict sheet]
\`\`\`

## Capabilities

### New Capabilities

- \`offline-queue\`: Mutations made offline are kept, ordered and replayed.

### Modified Capabilities

- \`sync-status\`: The status bar counts waiting mutations.

## Impact

\`src/sync/\` gains a queue; \`SyncClient.send\` no longer assumes a transport.
No change to the wire format or to the server.
`

export const design = `# Design

## Context

\`SyncClient\` posts each mutation as it is made and treats a failed post as
the caller's problem. Nothing persists between the edit and the response.

## Goals / Non-Goals

**Goals:**

- No mutation is lost to a dropped connection.
- Replay preserves the order mutations were made in.

**Non-Goals:**

- Merging conflicting edits automatically.

## Decisions

### D1. The queue is ordered by a local sequence, not by wall-clock time

A device's clock can jump backwards across a timezone change. Each mutation
takes the next integer from a persisted counter, so replay order is
$$s_1 < s_2 < \\dots < s_n$$ regardless of what the clock said.

| Option          | Survives a clock change | Survives a restart |
| --------------- | ----------------------- | ------------------ |
| Wall-clock time | no                      | yes                |
| In-memory index | yes                     | no                 |
| Persisted index | yes                     | yes                |

### D2. Replay stops at nothing

\`\`\`mermaid
sequenceDiagram
    participant Q as Queue
    participant S as Server
    Q->>S: mutation 1
    S-->>Q: 200
    Q->>S: mutation 2
    S-->>Q: 409 conflict
    Note over Q: recorded, not retried
    Q->>S: mutation 3
    S-->>Q: 200
\`\`\`

A refused mutation is recorded as a conflict and the queue keeps draining:
one stale edit must not hold every later one hostage.

## Risks / Trade-offs

- **The queue grows without bound on a device that never reconnects** → cap it
  at 10 000 entries and refuse further edits with a clear message.
`

export const tasks = `# Tasks

## 1. Queue

- [x] 1.1 Add \`SyncQueue\` with \`enqueue\` and \`drain\` in \`src/sync/queue.ts\`
- [x] 1.2 Persist the queue and its sequence counter
- [x] 1.3 Cap the queue at 10 000 entries

## 2. Client

- [x] 2.1 Route \`SyncClient.send\` through the queue when offline
- [x] 2.2 Replay on reconnect, oldest first
- [ ] 2.3 Record a refused mutation as a conflict and keep draining
- [ ] 2.4 Expose the waiting count

## 3. Interface

- [x] 3.1 Count waiting mutations in the status bar
- [x] 3.2 Announce the count to assistive technology
- [ ] 3.3 Build the conflict sheet

## 4. Verification

- [ ] 4.1 Walk every scenario with the network link disabled
- [ ] 4.2 \`bun test\` and \`bun run build\`
`

export const spec = `# Spec Delta

## Purpose

Keep every mutation a person makes while offline, and deliver it once the
connection returns.

## ADDED Requirements

### Requirement: Offline Mutations Are Queued

A mutation made while the transport is offline SHALL be stored in the queue
and SHALL NOT be reported as failed.

#### Scenario: An edit is made with no connection

- **WHEN** a person renames a record while offline
- **THEN** the rename is stored in the queue
- **AND** the record shows its new name

### Requirement: The Queue Replays in Order

On reconnect the queue SHALL be replayed oldest first.

#### Scenario: Two edits are replayed in the order they were made

- **WHEN** a rename and then an archive were queued, and the connection returns
- **THEN** the server receives the rename before the archive

#### Scenario: A refused edit does not stop the queue

- **WHEN** the server refuses the second of three queued mutations
- **THEN** the third is still delivered
- **AND** the second is shown as a conflict
`

export const readme = `# Atlas

Field data collection that keeps working when the network does not.

## Develop

\`\`\`sh
bun install
bun run dev
\`\`\`

## Layout

- \`src/sync/\` — the client, its queue and its transport
- \`docs/\` — how each part behaves, for the people who run it
- \`openspec/\` — what is being built, and what was
`

export const syncDoc = `# Sync

## Online

Each mutation is posted as it is made.

## Offline

Mutations made offline are queued and replayed, oldest first, when the
connection returns. A mutation the server refuses on replay is surfaced as a
conflict; the rest of the queue still drains.
`

/// A pull request's description, as its author wrote it: untrusted, so
/// rendered in the guarded mode wherever it shows.
export const pullRequestDescription = `## What

Queues mutations made offline and replays them when the connection returns.

## Why

Field teams lose edits whenever they walk out of coverage. See
\`openspec/changes/offline-sync/proposal.md\`.

## Testing

- [x] Unit tests for the queue and the replay order
- [x] Walked the scenarios with the link disabled
- [ ] Soak test on a device left offline overnight

> The conflict sheet lands in a follow-up.
`
