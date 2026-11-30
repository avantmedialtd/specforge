## ADDED Requirements

### Requirement: Review File Groups

SpecForge SHALL keep, as an application setting, one ordered list of **file groups** per repository: the repository a pull request targets, identified by its provider, owner and name without regard to case, whether or not a workspace of it is registered. A repository's list SHALL apply to its pull requests alone. A group is a name and a list of patterns in the syntax of *Review Skip Patterns*, matched against the same paths: a file's new path and, when it was renamed or deleted, its old path. A repository SHALL have no groups until the reader stores some, and no list SHALL ship with SpecForge.

**Membership.** A file SHALL belong to the first group of the list with a pattern that matches it, and to none when no group's does. Membership SHALL be presentation alone: it SHALL NOT change a file's review state, its inclusion, or any count.

**What a list is accepted with.** At most 16 groups. Each name, once its surrounding whitespace is removed, SHALL be 1 to 40 characters, SHALL differ from every earlier name without regard to case, and SHALL NOT be "Skipped" in any case. Each pattern SHALL be one a list of skip patterns would be accepted with. A group MAY hold no patterns, and then holds no file. A list that is not accepted SHALL be refused whole, naming every refused name and pattern by its place and why, and nothing SHALL be stored. An accepted list SHALL be stored for its repository with each name and pattern trimmed; storing the empty list SHALL leave the repository with no groups and remove it from the settings. A list sent for a name that identifies no repository SHALL be an error, storing nothing.

**A hand-edited settings file.** A name or pattern the stored list holds that a list would not be accepted with SHALL be reported on its own field in Settings and kept in the file; grouping SHALL leave out a group with such a name, and such a pattern of any other group.

**Reading.** `get_review_progress` SHALL name each file's group, or none, and the accepted groups' names in the reader's order, against the list of the pull request's repository in effect at the read.

**Commands and event.** `get_review_file_groups` and `set_review_file_groups` SHALL be served on both transports. Storing a list SHALL emit `review-file-groups-changed` carrying the repository and the list now stored for it, on the transport that stored it, to every window or tab; a refused list SHALL emit nothing. Every pull-request view SHALL read its review progress again on that event, and an open Settings view SHALL show the list now stored.

**In Settings.** The groups SHALL be edited under Integrations, after the skip patterns and only while a pull-request provider is on, in one block per repository under the repository's name. Every repository with stored groups SHALL have a block, and Settings SHALL offer the repositories of the listed pull requests that have none, adding a block for the one chosen, which is stored with its first group. Within a block: per group a name field and a control that removes the group, one field per pattern with a control that removes it, an empty field that adds a pattern, and an empty field that adds a group. Every field SHALL persist by the one rule of `settings-view`, each commit and removal SHALL store the whole list, an emptied name SHALL remove its group, and a refusal SHALL be reported on the field that sent it.

#### Scenario: The list starts empty

- **WHEN** a settings file from before the groups is read
- **THEN** the groups are the empty list, no file belongs to a group, and the file's other settings are kept

#### Scenario: A file belongs to the first group that matches it

- **WHEN** a repository's groups are "Tests" with `**/tests/**` and "Docs" with `*.md`, and a pull request of it changes `src/tests/README.md`
- **THEN** the review progress names "Tests" as that file's group

#### Scenario: A renamed file is matched by its old path

- **WHEN** a pull request renames `tests/parse.rs` to `checks/parse.rs` and a group "Tests" holds `**/tests/**`
- **THEN** the review progress names "Tests" as the group of `checks/parse.rs`

#### Scenario: Groups belong to one repository

- **WHEN** the reader stores a group "Tests" for `acme/api` on GitHub
- **THEN** the review progress of that repository's pull requests names "Tests" on matching files
- **AND** the review progress of every other repository's pull requests names no group

#### Scenario: A repository is offered from the listed pull requests

- **WHEN** a pull request of `acme/cli` is listed and `acme/cli` has no groups
- **THEN** Settings offers `acme/cli`, and choosing it shows an empty block where its first group can be added
- **AND** nothing is stored until a group is added

#### Scenario: A repository's last group is removed

- **WHEN** the reader removes the only group of a repository
- **THEN** that repository has no groups and the settings file no longer names it

#### Scenario: Grouping moves no count

- **WHEN** a list of groups is stored for a repository
- **THEN** the viewed, skipped and total counts of its pull requests read as before

#### Scenario: A refused name

- **WHEN** a list is sent with a group named "Skipped", an empty name, or a name an earlier group has in another case
- **THEN** the list is refused naming that group and why, nothing is stored and no event is emitted

#### Scenario: A refused pattern

- **WHEN** a list is sent whose second group holds a pattern that does not compile
- **THEN** the list is refused naming that group and that pattern's place, and nothing is stored

#### Scenario: Another window stores a list

- **WHEN** a repository's list is stored in one window
- **THEN** every pull-request view of that transport reads its progress again, and those of that repository list files under the new groups
- **AND** an open Settings view shows the list without being reopened

#### Scenario: A hand-edited file degrades

- **WHEN** the settings file holds a group with an empty name and another whose first pattern does not compile
- **THEN** Settings reports each on its own field, the file keeps both, and the second group still groups by its other patterns
