## MODIFIED Requirements

### Requirement: Visible Pending Checks

The graphical pull-request row and linked pull-request chip SHALL show pending checks as the pending wash, a faint fill in the theme's accent color behind the row or the chip, with no build mark (see *Build Mark* in the `spec-browser` capability), static and visible at rest; they SHALL name the state in their tooltip and accessible name. The detail header SHALL show the build mark's pending glyph, a ring around a dot in the accent, followed by the word "Pending".

#### Scenario: Checks are in progress

- **WHEN** a GitHub pull request has pending checks
- **THEN** its row carries the pending wash without hovering or waiting for motion, and line 1 ends with no build mark
- **AND** the detail header's mark reads "Pending"
