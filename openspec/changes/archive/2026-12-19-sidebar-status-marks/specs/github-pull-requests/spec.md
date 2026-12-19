## MODIFIED Requirements

### Requirement: Visible Pending Checks

The graphical pull-request row, detail header and linked pull-request chip SHALL show pending checks as the build mark's pending glyph, a ring around a dot in the theme's accent color (see *Build Mark* in the `spec-browser` capability), static and visible at rest. The detail header SHALL add the word "Pending" after the glyph; the row and the chip show the glyph alone and name the state in their tooltip and accessible name.

#### Scenario: Checks are in progress

- **WHEN** a GitHub pull request has pending checks
- **THEN** its row shows the pending build mark at the end of line 1 without hovering or waiting for motion
- **AND** the detail header's mark reads "Pending"
