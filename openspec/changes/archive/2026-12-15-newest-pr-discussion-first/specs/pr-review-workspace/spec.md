## MODIFIED Requirements

### Requirement: Discussion Index and Contextual Jumps

Discussion SHALL show general conversation newest submission first and provide, below the conversation, a separate thread index filtered by All, Unresolved or Outdated. Under each filter, threads SHALL be ordered by the time of their latest posted comment, including replies, newest first. Each entry SHALL identify path, available location, reply count and resolved/outdated state, and SHALL show the thread's whole conversation (see *The Thread Index Shows Whole Conversations*). Thread filtering SHALL NOT filter general conversation.

Thread jumps SHALL switch to Files and reveal the existing side-qualified anchor, expanding the necessary file/hunk. Outdated, ranged or unavailable line locations SHALL use the existing file preamble; unlisted paths SHALL use the unlisted-thread section. Jumps SHALL reveal out-of-filter targets without changing filter settings. If a refresh removes the target, the UI SHALL explain its absence and reveal the thread index in Discussion. Next unresolved SHALL follow file order then unlisted-thread order and wrap once. Its control SHALL sit at the trailing edge of the Files toolbar and SHALL be offered only while at least one thread is unresolved.

#### Scenario: A reply brings an older thread to the top
- **WHEN** two unresolved threads start at 10:00 and 10:05 and the first gets a reply at 10:10
- **THEN** both All and Unresolved show the 10:00 thread first, with its root followed by the 10:10 reply

#### Scenario: Jump to a folded thread
- **WHEN** an unresolved thread belongs to a folded file/hunk outside the current navigator filter
- **THEN** its jump reveals the thread in Files with the needed folds opened
- **AND** navigator filter settings remain unchanged

#### Scenario: Outdated or unlisted location
- **WHEN** the selected thread has an outdated line or an unlisted path
- **THEN** navigation reveals its preamble or unlisted-thread presentation rather than a guessed line

#### Scenario: Minimized content in the index
- **WHEN** a thread's initial comment is minimized by the provider
- **THEN** its index entry shows the minimized reason with the body collapsed behind it, as Files does
- **AND** the thread's other comments show in full
