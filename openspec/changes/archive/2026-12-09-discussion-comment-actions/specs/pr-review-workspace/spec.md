## ADDED Requirements

### Requirement: The Thread Index Acts as Files Does

Every action Files offers on a review thread SHALL be offered on that thread in the thread index, from the same draft editor and under the same conditions: the reader's draft replies with Edit, Delete and Move, then Reply or Place reply here, then Resolve or Unresolve conversation, after its last comment. Draft replies without an available thread SHALL be listed after the index. No provider read SHALL be added.

#### Scenario: Replying from Discussion
- **WHEN** the reader activates Reply on an unresolved thread in the thread index, writes a body and activates Add reply
- **THEN** the reply joins the draft and shows under that thread's comments in the index, with Edit, Delete and Move
- **AND** the same draft reply shows under the thread in Files

#### Scenario: Placing a reply from Discussion
- **WHEN** a draft reply is being placed
- **THEN** each replyable thread in the index offers Place reply here in place of Reply
- **AND** activating it moves the reply onto that thread

#### Scenario: A blocked review offers no reply in Discussion
- **WHEN** the action state names a blocking reason
- **THEN** no thread in the index offers Reply, while Resolve and Unresolve conversation stay as the thread allows

#### Scenario: A thread-less draft reply in Discussion
- **WHEN** the draft holds a reply whose thread is gone or not in the displayed detail
- **THEN** it is listed after the thread index with Choose a replyable thread
