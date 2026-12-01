## ADDED Requirements

### Requirement: Resolved Threads Start Collapsed

A resolved review thread SHALL render collapsed to its heading in Files and in the thread index, as GitHub and BitBucket show one, with Show conversation to reveal its comments and controls and Hide conversation to collapse it again. A resolved thread holding the reader's draft replies SHALL start shown, and a jump to one SHALL show it. An unresolved thread SHALL always show its conversation. A read that changes a thread's resolution SHALL give it its new resolution's starting state.

#### Scenario: Resolving collapses the thread
- **WHEN** the reader activates Resolve conversation on a thread and the view reads the pull request again
- **THEN** the thread shows its heading (its path, location, resolved state and how many comments it holds) with Show conversation, and none of its comments

#### Scenario: A draft reply keeps its thread shown
- **WHEN** a resolved thread holds one of the reader's draft replies
- **THEN** it starts shown, with the reply and Hide conversation

#### Scenario: Showing a resolved conversation
- **WHEN** the reader activates Show conversation on a resolved thread
- **THEN** every comment shows, followed by Unresolve conversation
- **AND** Hide conversation collapses the thread again

#### Scenario: Unresolving shows the thread
- **WHEN** a read answers that a collapsed thread is unresolved
- **THEN** the thread shows its whole conversation, with no control that hides it

#### Scenario: A jump shows a resolved thread
- **WHEN** the reader jumps from the thread index to a resolved thread
- **THEN** Files shows that thread's conversation

### Requirement: Thread Controls Follow the Conversation

In Files and in the thread index, a thread's Reply and Resolve or Unresolve conversation controls SHALL follow its last comment, never sit in its heading. The thread index SHALL separate one entry from the next, and SHALL draw no separator between the comments of one thread or inside a comment's body.

#### Scenario: Resolve follows the conversation
- **WHEN** the thread index shows an unresolved thread
- **THEN** Resolve conversation follows the thread's last comment, after its heading's Jump to thread
