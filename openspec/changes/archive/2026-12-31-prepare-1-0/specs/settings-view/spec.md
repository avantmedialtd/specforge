## ADDED Requirements

### Requirement: The Appearance Group Shows the Font Licences

The Appearance group SHALL end with a **Font licences** settings row whose control shows and hides the licence text of the bundled typefaces (see the *Bundled Typefaces Carry Their Licences* requirement in the `visual-identity` capability). The text SHALL be hidden until asked for, and SHALL be available offline and on every transport that renders the Settings view.

#### Scenario: Reading the font licences

- **WHEN** the user activates the Font licences control in the Appearance group
- **THEN** the licence text appears in the Settings view
- **AND** activating the control again hides it

#### Scenario: Reading the licences offline

- **WHEN** the desktop app has no network connection and the user activates the control
- **THEN** the licence text appears

#### Scenario: The browser shows the same text

- **WHEN** the Settings view is open in a browser served by `specforge-serve` and the user activates the control
- **THEN** the same licence text appears

### Requirement: The Font Licences Control Is Accessible

The Font licences control SHALL be operable from the keyboard and SHALL expose to assistive technology whether the text is shown. The text SHALL be selectable and SHALL stay within the width set by the *Settings Rows* requirement.

#### Scenario: Opening the licences from the keyboard

- **WHEN** the user moves focus to the control with the keyboard and activates it
- **THEN** the licence text appears
- **AND** assistive technology is told that the text is shown

#### Scenario: Long lines stay inside the group

- **WHEN** the licence text is shown in a narrow Settings view
- **THEN** its lines wrap and the view does not scroll sideways
