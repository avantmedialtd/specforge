## ADDED Requirements

### Requirement: Hidden Context Can Be Expanded

A host that can read a file's text SHALL get expand controls: above each hunk with hidden lines before it, and below the last hunk until the file's end is known to be reached. A step SHALL reveal 20 hidden lines next to the hunk, or the whole gap when it holds 20 or fewer; a gap between two hunks SHALL be expandable from either edge and SHALL join the hunks when fully shown. The first step SHALL read the file's text once through the host; later steps SHALL read nothing. Revealed lines SHALL render as context lines with both numbers, the old number derived from the lines the hunks before it add and remove, so a hunk with an empty side numbers correctly:

$$\text{old} = \text{new} - \sum_{j<k} (\text{newCount}_j - \text{oldCount}_j)$$

highlighted as the new side, in both layouts. They SHALL take no line slot, line action, thread or draft anchor, SHALL be included in copied text as shown, and SHALL be marked for assistive technology as expanded context. A failed read SHALL leave the hunks as they were and say why beside the control. Expansion SHALL be view state, dropped with a new model. A host that cannot read text SHALL render as before.

#### Scenario: Expanding above a hunk
- **WHEN** the reader activates the expand control above a hunk starting at new line 41
- **THEN** new lines 21 to 40 appear above it as context lines with their old numbers
- **AND** the control remains while lines before 21 are hidden

#### Scenario: A small gap closes
- **WHEN** 12 lines separate two hunks and the reader expands the gap
- **THEN** all 12 lines appear and the two hunks read as one

#### Scenario: Expanded lines take no comment
- **WHEN** a pull-request reader expands context
- **THEN** the expanded lines offer no comment action
