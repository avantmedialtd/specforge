## ADDED Requirements

### Requirement: Aligned Pull Request Overview

The title, metadata, status, tab strip and Overview SHALL share a horizontal frame that follows the reading width and includes the side column when present. The header SHALL omit zero review categories, distinguish no decisions from unknown status and link to the full counts. Overview SHALL visually separate Reviews, Checks and Merge and group the merge method with Merge apart from Close or Decline.

#### Scenario: A wide review
- **WHEN** a pull request opens in a pane wide enough for the side column
- **THEN** the description starts under the title and tabs, and the side column ends in line with the header controls and Finish review
- **AND** switching tabs keeps the header controls in place

#### Scenario: No review decisions
- **WHEN** approvals, change requests and pending reviews are all zero
- **THEN** the header indicates no decisions and Reviews shows all three counts
- **AND** a missing summary instead reports unknown status

#### Scenario: A narrow review
- **WHEN** the pane narrows to a single column
- **THEN** the sections follow the description, with counts and actions readable without scrolling the page sideways
- **AND** the folded header line and tabs can still scroll independently
