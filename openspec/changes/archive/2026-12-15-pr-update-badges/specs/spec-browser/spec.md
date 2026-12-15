## ADDED Requirements

### Requirement: Pull-Request Update Badges

The desktop and browser tree SHALL show one passive “Updated” badge on each openable PR row whose build or feedback differs from its local baseline. The badge SHALL identify build, feedback or both on hover and to assistive technology. The first observation SHALL establish the baseline quietly. Showing the PR in a visible view SHALL acknowledge its current signals across all placements sharing that local storage.

#### Scenario: Build changes without a timestamp change

- **WHEN** a listed PR's checks move from pending to failing with the same update time
- **THEN** its ordinary and merged rows show a build update without moving or taking focus

#### Scenario: Review activity changes

- **WHEN** approvals, requested changes, pending reviews, unresolved conversations or open tasks change
- **THEN** the badge reports feedback, including under Other repositories
- **AND** if checks also changed the same badge reports both

#### Scenario: No news

- **WHEN** a PR first appears or only metadata, freshness or list order changes
- **THEN** no update is created and no extra provider read is made

#### Scenario: Updates survive until seen

- **WHEN** an updated PR is still different after a refresh, tree collapse, keyboard focus or reload with local storage available
- **THEN** the badge remains on all copies of that PR
- **AND** another repository or provider with the same PR number is unaffected

#### Scenario: Reading the PR

- **WHEN** the reader sees the PR in the center pane or a detached PR view
- **THEN** its badge clears and signals received while that view is visible are acknowledged
- **AND** a hidden tab does not acknowledge changes until it becomes visible
