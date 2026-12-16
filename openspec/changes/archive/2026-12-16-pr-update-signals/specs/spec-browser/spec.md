## MODIFIED Requirements

### Requirement: Pull-Request Update Badges

The desktop and browser tree SHALL show one passive “Updated” badge on each openable PR row whose build, feedback, head commit or comment count differs from its local baseline. On hover and to assistive technology the badge SHALL name each kind of news, in this order and joined by " · ": new commits, counted ("2 new commits") when the row carries a commit count and otherwise "New commits"; new comments, counted ("3 new comments"); then "Build updated" and "Feedback updated" as before. Any change of head commit SHALL be named as new commits, counted only when the commit count rose. A comment count that fell, such as comments deleted, SHALL be named as feedback updated rather than counted. A baseline stored before these signals existed SHALL be read, and its first comparison SHALL take the missing signals quietly as the new baseline. The first observation SHALL establish the baseline quietly. Showing the PR in a visible view SHALL acknowledge its current signals across all placements sharing that local storage, taking a signal the view has read more recently than the row (its head after a push, the comments after the reader's own action) as unknown rather than as the row's older value, so the next poll adopts it quietly.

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

#### Scenario: A push is news
- **WHEN** a listed GitHub PR receives two commits and three comments while its checks stay the same
- **THEN** its row shows Updated, named "2 new commits · 3 new comments"

#### Scenario: An older baseline stays quiet
- **WHEN** a PR's baseline was stored before head commits and comment counts were compared
- **THEN** the first refresh after the update adopts them without showing Updated
