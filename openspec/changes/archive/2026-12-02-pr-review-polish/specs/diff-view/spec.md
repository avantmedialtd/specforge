## ADDED Requirements

### Requirement: Line Actions Cover No Line Number

A line action SHALL start in its number gutter's blank trailing padding and run over the line's marker, so it never covers a digit of a line number. While it shows, the line's marker MAY be covered, as GitHub covers it.

#### Scenario: A line action covers no line number

- **WHEN** the reader hovers line 108 of `src/api.ts` on a device with hover
- **THEN** its action shows over the line's marker at the gutter's edge
- **AND** every digit of 108 stays visible

### Requirement: Line Actions Without Hover

On a device that reports no hover capability, a line action SHALL show at rest (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability). The number gutter of a file that offers any line action SHALL widen beside the code by the action's width, with every row's code, hunk heading, hunk end row and line slot starting past it, so the action covers no number and no marker and the columns stay aligned. A file that offers none SHALL keep its gutter.

#### Scenario: A touch device shows line actions at rest

- **WHEN** a host supplies an action for every line of `src/api.ts` and the diff is shown on a device that reports no hover capability
- **THEN** each line's action is visible without being hovered
- **AND** the line numbers and the markers stay visible, and every row's code starts at the same column
- **AND** a file of the same diff that offers no action keeps its gutter unchanged

### Requirement: Line Actions Under a Coarse Pointer

Under a coarse pointer, a line action's hit area SHALL extend over its line's number gutter, bounded by the row's height so it never takes a tap meant for the line above or below, without changing the action's drawn size.

#### Scenario: Tapping beside the number
- **WHEN** the reader taps a line's new-side number on a phone, where the host supplies that line an action
- **THEN** the action is activated

### Requirement: Unified Line Slots Keep the Visible Width

In unified layout a line slot SHALL be as wide as the section's visible width, never as wide as the file's longest line, and SHALL stay in view at the section's leading edge while the lines are scrolled sideways, so its text wraps and its controls stay reachable however long the lines run.

#### Scenario: A thread beside long lines on a phone
- **WHEN** a thread renders beneath line 1 of a file whose lines run past a 390px-wide screen
- **THEN** its heading, Show conversation and its comments wrap within the visible width of the section
- **AND** scrolling the lines sideways leaves the thread in place

## MODIFIED Requirements

### Requirement: Line Actions in the Gutter

A diff host SHALL be able to provide one optional action for a rendered line, by the same side-qualified identity as a line slot. The diff view SHALL draw it at the edge between that line's number gutter and its code, and SHALL show it only while the line's row (side by side, that half of the row) is hovered or the action holds keyboard focus, or at rest where *Line Actions Without Hover* applies. A line action SHALL take no row and no column of its own, and SHALL change no line number, pairing, syntax token or copied text.

In unified layout a row SHALL show at most one action: the new side's when the host gives one, otherwise the old side's, so a context line offers one action on its one row. Side by side, each half SHALL show its own side's action. A filler SHALL never show an action. A host that supplies no line actions SHALL render exactly as before.

#### Scenario: A line offers its action on hover without a row

- **WHEN** a host supplies an action for every rendered line of `src/api.ts`
- **THEN** each line shows its action in its gutter while hovered or focused
- **AND** no line slot row is added for any line

#### Scenario: A unified context line offers one action

- **WHEN** a unified context line is old line 20 and new line 20, and the host supplies an action for both identities
- **THEN** the row shows only the new side's action
- **AND** it shows the old side's action when the host supplies none for the new side
