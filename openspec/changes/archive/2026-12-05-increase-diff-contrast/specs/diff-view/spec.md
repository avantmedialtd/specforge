## ADDED Requirements

### Requirement: Dark Diff Contrast

In the dark scheme the diff SHALL use deep green and red row tints, stronger corresponding gutter tints, and brighter source ink than the theme's ordinary code palette.

#### Scenario: Reading changed source in either layout

- **WHEN** the reader views additions and removals in a dark unified or side-by-side diff
- **THEN** the source and its syntax colours, including comments, appear bright against their tinted rows
- **AND** the line-number gutters and change markers distinguish the sides.
