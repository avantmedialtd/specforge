## ADDED Requirements

### Requirement: BitBucket Discovery Exclusions

Every authored page and reviewer repository listing SHALL request exclusion of hidden BitBucket destinations in its workspace. A reviewer scan SHALL skip hidden slugs before counting candidates or requesting their pull requests, even if returned despite the filter.

#### Scenario: A workspace has hidden destinations

- **WHEN** `acme/app` is hidden and an authored next link drops the query filter
- **THEN** the first and following pages both exclude `acme/app` and other workspaces retain their own filters

#### Scenario: A repository page includes a hidden slug

- **WHEN** a filtered repository listing returns hidden `app` and visible `api`
- **THEN** only `api` is eligible for a reviewer request
