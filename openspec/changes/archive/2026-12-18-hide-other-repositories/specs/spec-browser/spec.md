## ADDED Requirements

### Requirement: Hide an Other Repository

Each Other repositories row SHALL offer a pointer and keyboard action to hide its provider and destination without toggling disclosure or opening a pull request. Saving SHALL remove the destination's rows and links immediately across the service. A failed save SHALL leave the rows available and show an error.

#### Scenario: Hide the last other repository

- **WHEN** the reader hides the only other repository
- **THEN** the section disappears and registered workspaces stay available

#### Scenario: A failed save

- **WHEN** the setting cannot be saved
- **THEN** the row remains and reports the failure
