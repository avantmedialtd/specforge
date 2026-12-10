## ADDED Requirements

### Requirement: An Environment Token Leaves the Credential Store Unread

While `GH_TOKEN` or `GITHUB_TOKEN` holds a non-empty value, the system SHALL NOT read the stored GitHub token, secure or legacy, to resolve a credential or to answer the configuration getter. The getter SHALL still report `environment` as the active source and SHALL take the stored source from settings metadata alone.

#### Scenario: A poll under an environment token does not touch the store

- **WHEN** `GH_TOKEN` is set and a secure entry is stored
- **THEN** a refresh authenticates with `GH_TOKEN`
- **AND** the operating-system credential store is not read

#### Scenario: The configuration getter under an environment token does not touch the store

- **WHEN** `GITHUB_TOKEN` is set and a secure entry is stored
- **THEN** the configuration reports `environment` as the active source and `secure` as the stored source
- **AND** the operating-system credential store is not read

#### Scenario: Without an environment token the store is read

- **WHEN** neither `GH_TOKEN` nor `GITHUB_TOKEN` holds a non-empty value and a secure entry is stored
- **THEN** the secure entry is read and used, as the precedence rules state

#### Scenario: Saving a token may read the entry it retires

- **WHEN** `GH_TOKEN` is set and the user saves a new token in native Settings
- **THEN** the save MAY read the secure entry it replaces, to roll back safely
