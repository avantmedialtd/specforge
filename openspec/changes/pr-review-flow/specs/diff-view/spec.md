## ADDED Requirements

### Requirement: Line Actions Are One Tab Stop per File

A file section whose host supplies line actions SHALL make them a single Tab stop: exactly one of the file's rendered line actions SHALL be in the Tab order, the one last focused, else the first, and every other SHALL be reachable by keys. With focus on a line action:

- ArrowDown and ArrowUp SHALL move focus to the next and previous line action in reading order, staying on the focused half in side by side, stopping at either end;
- Home and End SHALL move focus to the file's first and last line action;
- side by side, ArrowLeft and ArrowRight SHALL move focus to the line action of the other half of the same row, when it has one;
- Enter and Space SHALL keep the action's own activation.

Moving focus SHALL scroll the focused line into view and SHALL show its action as focus shows it today. Controls inside line slots, such as a thread's or a draft's, SHALL keep their own Tab stops. A file whose host supplies no line action SHALL render and behave exactly as before.

#### Scenario: A file costs one Tab
- **WHEN** a keyboard reader tabs into a 14-line file whose host offers a comment action on every line
- **THEN** focus lands on one line's comment action, and the next Tab leaves the file's line actions
- **AND** ArrowDown moves focus to the next line's action

#### Scenario: The last focused line is remembered
- **WHEN** the reader moves focus to line 9's action with the arrow keys, tabs away and tabs back
- **THEN** focus returns to line 9's action

#### Scenario: Crossing halves side by side
- **WHEN** side by side is in effect and focus is on a removed line's action whose row also holds an added line with an action
- **THEN** ArrowRight moves focus to the added line's action

#### Scenario: Hosts without line actions are untouched
- **WHEN** commit detail renders a diff
- **THEN** its Tab order and key handling are unchanged
