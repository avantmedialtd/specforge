## ADDED Requirements

### Requirement: An Environment Pair Leaves the Credential Store Unread

While both `BITBUCKET_USERNAME` and `BITBUCKET_API_TOKEN` hold non-empty values, the system SHALL NOT read the stored BitBucket pair, secure or legacy, to resolve a credential or to answer the configuration getter. The getter SHALL still report `environment` as the active source and SHALL take the stored source from settings metadata alone.

#### Scenario: A poll under an environment pair does not touch the store

- **WHEN** both environment variables are set and a secure pair is stored
- **THEN** a refresh authenticates with the environment pair
- **AND** the operating-system credential store is not read

#### Scenario: The configuration getter under an environment pair does not touch the store

- **WHEN** both environment variables are set and a secure pair is stored
- **THEN** the configuration reports `environment` as the active source and `secure` as the stored source
- **AND** the operating-system credential store is not read

#### Scenario: A partial environment pair still reads the store

- **WHEN** only `BITBUCKET_API_TOKEN` is set and a secure pair is stored
- **THEN** the secure pair is read and used

#### Scenario: Saving a pair may read the entries it retires

- **WHEN** both environment variables are set and the user saves a new pair in native Settings
- **THEN** the save MAY read the secure entries it replaces, to roll back safely
