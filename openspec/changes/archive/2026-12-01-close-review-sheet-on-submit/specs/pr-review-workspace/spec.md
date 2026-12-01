## ADDED Requirements

### Requirement: A Submitted Review Closes Its Sheet

When a submission started from the Finish review sheet ends with the review submitted, the sheet SHALL close, saving nothing further, and focus SHALL return to the Finish review control, which SHALL announce the submitted review to assistive technology. A submission that stops paused, is refused or cancelled, or whose result cannot be read SHALL leave the sheet open with its status.

#### Scenario: Submitting closes the sheet
- **WHEN** a native reviewer submits from the sheet and the provider confirms the review
- **THEN** the sheet closes and focus returns to Finish review
- **AND** the submitted review and its decision are announced, and Overview reads the pull request again

#### Scenario: Confirming in the browser closes the sheet
- **WHEN** a reviewer in the browser skin answers Submit review in the sheet's confirmation and the review is submitted
- **THEN** the sheet closes and focus returns to Finish review

#### Scenario: A paused submission keeps the sheet open
- **WHEN** a submission stops paused before the provider confirmed every write
- **THEN** the sheet stays open, showing the partial result with Resume and Abandon

#### Scenario: Cancelling keeps the sheet open
- **WHEN** a reviewer in the browser skin answers Cancel in the sheet's confirmation
- **THEN** the sheet stays open with Submit, and nothing is posted
