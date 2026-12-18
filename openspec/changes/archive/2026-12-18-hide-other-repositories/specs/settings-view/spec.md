## ADDED Requirements

### Requirement: Hidden Pull-Request Repositories

Desktop and browser Integrations SHALL let readers restore individual hidden destinations even without listed rows. Exclusions SHALL persist by case-insensitive provider/owner/repository until restored, default to empty and leave draft preferences independent. A hidden repository SHALL remain absent from snapshots even after late replies and SHALL NOT receive further pull-request reads.

#### Scenario: Restore after restarting

- **WHEN** GitHub `acme/app` was hidden before restarting
- **THEN** it is available to restore in Integrations and Bitbucket `acme/app` remains eligible
- **AND** restoring GitHub `acme/app` permits discovery on the next applicable poll

#### Scenario: Hide during refresh

- **WHEN** a reply arrives after its destination was hidden
- **THEN** the destination remains unlisted and cannot trigger a detail request
