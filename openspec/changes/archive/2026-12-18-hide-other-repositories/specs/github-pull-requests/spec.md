## ADDED Requirements

### Requirement: GitHub Discovery Exclusions

Hidden GitHub destinations SHALL be excluded from both lists in *One Constant Read-Only Query* before the first-page limit. When exclusions exist the poller SHALL use authored and review-requested searches in the same request with validated exclusions in variables only. With no exclusions the authored list SHALL use the viewer connection.

#### Scenario: Exclude a destination from both searches

- **WHEN** GitHub `acme/app` and Bitbucket `other/lib` are hidden
- **THEN** both GitHub searches include `-repo:acme/app` and neither names `other/lib`
- **AND** the unfiltered viewer pull-request connection is skipped
