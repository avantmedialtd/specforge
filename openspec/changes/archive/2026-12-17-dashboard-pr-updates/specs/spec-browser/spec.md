## ADDED Requirements

### Requirement: Collapsed Sidebar PR Update Badge

In the desktop and browser icon strip, the Dashboard button SHALL carry a passive badge exactly while the list defined by the *Recently Updated Pull Requests* requirement in the `dashboard` capability is nonempty. The button's tooltip and accessible name SHALL include the count of PRs with updates while badged.

#### Scenario: Updates during review

- **WHEN** the sidebar is collapsed and another PR gets both new commits and new comments
- **THEN** the Dashboard icon shows a badge counting that PR once
- **AND** the same button opens the Dashboard

#### Scenario: Reading clears the last update

- **WHEN** a visible PR view acknowledges the only remaining update
- **THEN** the badge and update count disappear without expanding the sidebar
