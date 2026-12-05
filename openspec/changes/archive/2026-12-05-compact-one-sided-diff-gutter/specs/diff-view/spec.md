## ADDED Requirements

### Requirement: Compact One-Sided Unified Gutter

A unified file whose lines are all additions or all removals SHALL reserve only one number column. Mixed files SHALL retain both columns for the whole file.

#### Scenario: Reading a newly added file

- **WHEN** every line in the file is an addition
- **THEN** the new line number and its available action occupy one gutter beside the change marker
- **AND** hunk headings and line-slot content align with the source text.

#### Scenario: Reading a deleted file

- **WHEN** every line in the file is a removal
- **THEN** only the old number column is displayed and its action addresses the old line.
