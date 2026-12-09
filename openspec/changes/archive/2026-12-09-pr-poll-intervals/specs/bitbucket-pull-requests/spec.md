## ADDED Requirements

### Requirement: The BitBucket Refresh Interval Is a Setting

The system SHALL let a frontend set `bitbucket.refreshSecs` through a `set_bitbucket_refresh_secs` command served on both the desktop and the web transport. The command SHALL accept a whole number of seconds $$s$$ with $$60 \le s \le 86400$$, SHALL persist it to the shared application settings, and SHALL refuse any other value without writing anything. The configuration getter SHALL report the stored interval.

The interval SHALL be BitBucket's alone: setting it SHALL NOT change `github.refreshSecs`, and setting GitHub's SHALL NOT change it. The poller SHALL follow a changed interval without a restart, measuring it from its last refresh. A changed interval SHALL NOT reset or shorten the rate-limit deadline (see *Polling With Caching and Backoff*), and SHALL cause no request while the feature is disabled.

#### Scenario: A set interval is stored and followed

- **WHEN** the interval is set to 300 seconds while the feature is enabled
- **THEN** `bitbucket.refreshSecs` is persisted as 300 and the configuration getter reports 300
- **AND** the next refresh is sent 300 seconds after the previous one, without a restart

#### Scenario: An interval below the floor is refused

- **WHEN** the interval is set to 59 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: An interval above one day is refused

- **WHEN** the interval is set to 86401 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: GitHub's interval is untouched

- **WHEN** BitBucket's interval is set to 300 seconds while GitHub's is 120
- **THEN** `github.refreshSecs` is still 120
