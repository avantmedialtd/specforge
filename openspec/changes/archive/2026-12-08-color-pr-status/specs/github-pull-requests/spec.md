## ADDED Requirements

### Requirement: Visible Pending Checks

The graphical pull-request row, detail header and linked pull-request chip SHALL show pending checks as a static `Pending` label in the theme's accent color.

#### Scenario: Checks are in progress

- **WHEN** a GitHub pull request has pending checks
- **THEN** its checks indicator reads "Pending" without hovering or waiting for motion
