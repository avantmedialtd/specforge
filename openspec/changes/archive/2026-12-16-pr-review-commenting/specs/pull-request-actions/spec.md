## ADDED Requirements

### Requirement: A Range Is Chosen on Its Lines

Wherever a new inline comment can be opened under a fine pointer, the reviewer SHALL be able to choose its range on the diff itself:

- **dragging** from one line's comment control over other lines' controls or number cells of the same side SHALL select from the pressed line to the line under the pointer, and releasing SHALL open a new comment on the later line with the earlier as its start;
- **shift-clicking** another line's comment control on the same side while a new comment is open SHALL set its range from the open comment's earlier end to the clicked line, the comment moving to the later of the two.

Either gesture SHALL clamp to the lines the existing range rule allows for the resulting line (see *Draft Items and Decisions Are Explicit and Valid*): a line outside them SHALL end the range at the nearest allowed line, and a line of the other side SHALL be ignored. A plain click SHALL open a single-line comment as before. The existing start-line choice SHALL remain in the comment's editor as the keyboard path, and SHALL show the range a gesture chose. While a new comment is open, the diff SHALL highlight the lines it covers (see the *Host Range Highlight* requirement in the `diff-view` capability). The gestures SHALL send nothing and SHALL store nothing until the comment is added, as today.

#### Scenario: Dragging across lines
- **WHEN** the reviewer presses new line 24's comment control and releases over new line 27 of the same hunk
- **THEN** a new comment opens on new line 27 starting at line 24
- **AND** new lines 24 to 27 are highlighted until the comment is added or cancelled

#### Scenario: Shift-clicking widens an open comment
- **WHEN** a new comment is open on new line 24 and the reviewer shift-clicks new line 30's comment control in the same hunk
- **THEN** the comment moves to new line 30 starting at line 24
- **AND** its start-line choice shows 24

#### Scenario: A drag past the hunk stops at its edge
- **WHEN** the reviewer drags from new line 24 to a line of the next hunk
- **THEN** the range ends at the last allowed line before the hunk's edge

#### Scenario: A plain click is unchanged
- **WHEN** the reviewer clicks a line's comment control without dragging or Shift
- **THEN** a single-line comment opens on that line
