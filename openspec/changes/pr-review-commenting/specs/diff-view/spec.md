## ADDED Requirements

### Requirement: Host Range Highlight

A host SHALL be able to name, per file, one range of one side's lines to highlight: a side, a start line and an end line. The diff view SHALL mark every rendered line of that side whose number falls in the range, in both layouts, with a background that keeps the line's own added, removed or context colouring legible, and SHALL expose no change to its text, numbers or copied content. A file whose host names no range SHALL render as before, and naming or clearing a range SHALL re-render only that file (see *Host Slot Updates Re-render Only Their File*).

#### Scenario: A range is highlighted
- **WHEN** the host names new lines 24 to 27 of `src/api.ts`
- **THEN** those four rows are highlighted in unified and in side by side
- **AND** no other file re-renders
