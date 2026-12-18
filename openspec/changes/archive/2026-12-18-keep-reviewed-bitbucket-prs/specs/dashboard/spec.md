## ADDED Requirements

### Requirement: Reviewed Pull Requests Stay Listed

The Review requested group of *Waiting on You* SHALL keep a pull request for as long as its snapshot lists it as awaiting the account's review. The account's own approval or request for changes SHALL NOT remove it.

#### Scenario: Approved by the account
- **WHEN** BitBucket lists a pull request awaiting the account's review and the account has approved it
- **THEN** the card still shows it under Review requested

#### Scenario: The only row is one the account approved
- **WHEN** the one pull request any provider lists is a BitBucket pull request the account approved
- **THEN** the card shows it and does not say "Nothing waiting on you"

## MODIFIED Requirements

### Requirement: Recently Updated Pull Requests

The desktop and web Dashboard SHALL list each openable PR with unseen updates from enabled providers once under “Recently updated”, newest provider update first, using the *Pull-Request Update Badges* requirement in the `spec-browser` capability. The list SHALL show what changed, reuse the navigation and stale treatment of *Waiting on You*, and require no extra reads. It SHALL disappear when empty.

#### Scenario: Updates across providers

- **WHEN** a passing build replaces a pending one on an authored GitHub PR and a newer BitBucket PR already approved by the viewer receives a comment
- **THEN** both appear, BitBucket first, with their update reasons
- **AND** the BitBucket PR stays under Review requested in Waiting on you

#### Scenario: Updates and requests are independent

- **WHEN** a PR awaiting review receives commits and appears under multiple tree placements
- **THEN** it appears once in Recently updated and remains under Review requested
- **AND** viewing the Dashboard does not acknowledge it
- **AND** activating the update opens the PR and reading it removes the update without removing the review request

#### Scenario: No outstanding updates

- **WHEN** all PRs are first observations, unchanged, already seen or from disabled providers
- **THEN** the updates card is absent even if a provider still has review requests
