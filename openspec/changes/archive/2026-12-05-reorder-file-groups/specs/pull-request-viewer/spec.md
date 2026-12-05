## ADDED Requirements

### Requirement: Review File Groups Can Be Reordered

In Settings, while a repository's block of *Review File Groups* holds more than one group, each group SHALL have two controls that move it one place up or down the list. A move SHALL store the repository's whole list in its new order, as every other edit of the groups does. After a move, keyboard focus SHALL stay with the moved group and its new place SHALL be announced.

#### Scenario: A group is moved up

- **WHEN** a repository's groups are "Tests" then "Docs" and the reader moves "Docs" up
- **THEN** the list is stored as "Docs" then "Tests", each with its patterns
- **AND** a file both groups match now belongs to "Docs", and the navigator lists the "Docs" section first

#### Scenario: The ends of the list

- **WHEN** a repository has several groups
- **THEN** the first cannot be moved up and the last cannot be moved down
- **AND** a repository with one group offers no move controls

#### Scenario: A group is moved several places

- **WHEN** the reader moves a group up with the keyboard and it is not yet first
- **THEN** focus is on that group's control for moving up, so pressing it again moves the group again
- **AND** once the group is first, focus is on its control for moving down

#### Scenario: A move that cannot be stored

- **WHEN** the reader moves a group and the list cannot be stored
- **THEN** the groups keep their order and the failure is reported on that group
