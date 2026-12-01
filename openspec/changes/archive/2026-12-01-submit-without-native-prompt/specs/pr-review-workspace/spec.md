## MODIFIED Requirements

### Requirement: Persistent Finish-Review Sheet

PR presentations, native and in the browser skin, SHALL expose a Finish review control while reading any working view, labelled with the pending draft-item count. It SHALL open a sheet with pending comments/replies, local viewed/remaining/skipped progress, summary, explicit decision, existing action status and Submit. Loading or unavailable action state SHALL remain inspectable through the sheet. The browser SHALL render the control and the sheet and SHALL read draft/action state through the web transport's review-action commands. Where its server refuses those commands, the sheet SHALL say that the review state could not be read, with the server's reason, and SHALL offer no draft control.

The sheet SHALL share the existing draft editor with inline controls. Opening or closing SHALL NOT create, discard or submit a draft; closing SHALL invoke the existing save path, retain unsaved editor state and leave save failures discoverable from the persistent control. Draft-item navigation SHALL reveal the corresponding Files anchor; unplaced items SHALL lead to existing placement controls without inventing a location. Remaining files SHALL be informational and SHALL NOT add a submission eligibility restriction. Submission SHALL retain the *A Submission Freezes One Exact Draft Revision* requirement in the `pull-request-actions` capability. In the browser skin the sheet SHALL show that requirement's confirmation in place of Submit, as an alert-dialog region holding the confirmation's text, a Submit review action and a Cancel action, with focus placed on Cancel and the draft form locked until the reviewer answers. The byte limit SHALL remain enforced, with its indicator shown at 90% of the limit or on validation failure.

#### Scenario: Finishing from a deep diff
- **WHEN** a native reviewer opens Finish review while reading a diff far below its beginning
- **THEN** the sheet shows the same draft as inline editors without requiring a scroll to Overview
- **AND** submitting freezes and submits that draft's stored revision without a further prompt

#### Scenario: Closing while a save fails
- **WHEN** the sheet is dismissed and saving the edited summary fails
- **THEN** the unsaved editor content survives reopening and the failure remains discoverable outside the closed sheet

#### Scenario: An unplaced draft item
- **WHEN** the reviewer activates an unplaced draft item in the sheet
- **THEN** the sheet closes and Files reveals its existing placement controls
- **AND** no line is automatically assigned

#### Scenario: Browser presentation
- **WHEN** the PR is opened in the browser skin
- **THEN** the working views are available with the Finish review control and its sheet, showing the draft the desktop app shows
- **AND** Submit asks for confirmation in the sheet, with focus on Cancel, before anything is posted

#### Scenario: A server that refuses review actions
- **WHEN** the PR is opened in the browser skin of a server bound to a non-loopback address
- **THEN** the sheet says the review state could not be read, with the server's reason, and offers no draft control
- **AND** the working views remain readable
