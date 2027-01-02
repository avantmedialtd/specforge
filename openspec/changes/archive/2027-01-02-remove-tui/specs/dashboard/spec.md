## MODIFIED Requirements

### Requirement: Dashboard Section Order

The Dashboard SHALL keep this vertical order even in quiet states: developer
profile and streak, today's progress counts, “Recently updated” when present
(see *Recently Updated Pull Requests*), "Waiting on you" while a pull-request
provider is enabled (see *Waiting on You*), today's ships feed, contribution
heatmap, then commit garden.

#### Scenario: Updates precede the review queue

- **WHEN** there are unseen PR updates
- **THEN** Recently updated precedes Waiting on you, including above an empty or failed Dashboard

#### Scenario: Today's ships precedes the heatmap

- **WHEN** the Dashboard renders
- **THEN** the today's ships feed appears above the contribution heatmap
- **AND** it appears below today's progress counts and, when shown, the "Waiting on you" card

#### Scenario: A quiet section does not move its neighbours

- **WHEN** no change has been archived on the viewer's local today
- **THEN** the today's ships feed still occupies its position between the
  sections above it (today's progress counts, then the PR cards
  when shown) and the contribution heatmap
- **AND** no section below it moves up the page

#### Scenario: The commit garden is last

- **WHEN** the Dashboard renders
- **THEN** the commit garden is the final section of the Dashboard's content
- **AND** no analytics band is rendered between the heatmap and the garden
