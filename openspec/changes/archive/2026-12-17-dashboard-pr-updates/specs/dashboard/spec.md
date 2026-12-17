## ADDED Requirements

### Requirement: Recently Updated Pull Requests

The desktop and web Dashboard SHALL list each openable PR with unseen updates from enabled providers once under “Recently updated”, newest provider update first, using the *Pull-Request Update Badges* requirement in the `spec-browser` capability. The list SHALL show what changed, reuse the navigation and stale treatment of *Waiting on You*, and require no extra reads. It SHALL disappear when empty.

#### Scenario: Updates across providers

- **WHEN** a passing build replaces a pending one on an authored GitHub PR and a newer BitBucket PR already approved by the viewer receives a comment
- **THEN** both appear, BitBucket first, with their update reasons
- **AND** neither requires a place in Waiting on you

#### Scenario: Updates and requests are independent

- **WHEN** a PR awaiting review receives commits and appears under multiple tree placements
- **THEN** it appears once in Recently updated and remains under Review requested
- **AND** viewing the Dashboard does not acknowledge it
- **AND** activating the update opens the PR and reading it removes the update without removing the review request

#### Scenario: No outstanding updates

- **WHEN** all PRs are first observations, unchanged, already seen or from disabled providers
- **THEN** the updates card is absent even if a provider still has review requests

## MODIFIED Requirements

### Requirement: Dashboard Section Order

The Dashboard SHALL keep this vertical order even in quiet states: developer
profile and streak, today's progress counts, “Recently updated” when present
(see *Recently Updated Pull Requests*), "Waiting on you" while a pull-request
provider is enabled (see *Waiting on You*), today's ships feed, contribution
heatmap, then commit garden. The terminal frontend SHALL present the sections
it renders in the same relative order.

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

#### Scenario: The terminal frontend agrees on the order

- **WHEN** the terminal frontend renders its dashboard screen
- **THEN** its ships-today section appears above its activity section
