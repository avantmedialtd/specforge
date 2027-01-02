## MODIFIED Requirements

### Requirement: Plot Caption

Each plot SHALL carry a caption naming the entry and summarising its day: the entry's Dashboard display label, its count of commits today, its count of distinct authors today, and its count of active changes.

Both counts SHALL be suppressed at the floor at which they stop carrying information: the distinct-author count only when the day's commits carry more than one author, and the active-change count only when the entry holds at least one active change. The two segments SHALL follow the same rule, so the caption never states a count that cannot vary.

The active-change count SHALL be that entry's **registry-wide** count of active (non-archived) changes, the same figure the `dashboard` capability's *Cross-Workspace Summary Metrics* requirement retains per top-level item. It is a live state count, not a today-scoped one, and it is therefore not comparable with the today's-progress hero's in-flight count, which is scoped to the canonical developer.

The caption SHALL keep the entry's label legible when the available width cannot hold the whole caption: the label SHALL NOT be the element that collapses, since the commit garden is the only Dashboard surface that names these entries.

Every frontend that renders the commit garden SHALL present the same caption, from the plot data the shared application service returns.

#### Scenario: Caption names the entry and its day

- **WHEN** a plot renders for an entry with commits today and at least one active change
- **THEN** its caption presents that entry's display label, its count of commits today, and its count of active changes

#### Scenario: Author count appears only when authors differ

- **WHEN** every one of an entry's commits today carries the same author
- **THEN** the caption does not present a distinct-author count

#### Scenario: Active count appears only when work is in flight

- **WHEN** an entry has commits today and holds no active changes
- **THEN** the caption does not present an active-change count
- **AND** it still presents the entry's label and its count of commits today

#### Scenario: Two identities count as two authors

- **WHEN** an author other than the canonical developer committed today under two different git identities
- **THEN** the caption counts them as two distinct authors

#### Scenario: The active count is registry-wide

- **WHEN** an entry holds active changes that the canonical developer did not create
- **THEN** the caption's active-change count includes them

#### Scenario: A narrow pane does not collapse the entry's name

- **WHEN** the available width cannot hold a plot's whole caption
- **THEN** the entry's label remains legible rather than being the element truncated away
