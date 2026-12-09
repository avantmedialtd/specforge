## ADDED Requirements

### Requirement: The GitHub Refresh Interval Is a Setting

The system SHALL let a frontend set `github.refreshSecs` through a `set_github_refresh_secs` command served on both the desktop and the web transport. The command SHALL accept a whole number of seconds $$s$$ with $$60 \le s \le 86400$$, SHALL persist it to the shared application settings, and SHALL refuse any other value without writing anything. The configuration getter SHALL report the stored interval.

The interval SHALL be GitHub's alone: setting it SHALL NOT change `bitbucket.refreshSecs`, and setting BitBucket's SHALL NOT change it. The poller SHALL follow a changed interval without a restart, measuring it from its last refresh. A changed interval SHALL NOT reset or shorten a rate-limit deadline (see *GitHub Polling With Caching and Backoff*), and SHALL cause no request while the feature is disabled.

#### Scenario: A set interval is stored and followed

- **WHEN** the interval is set to 600 seconds while the feature is enabled
- **THEN** `github.refreshSecs` is persisted as 600 and the configuration getter reports 600
- **AND** the next refresh is sent 600 seconds after the previous one, without a restart

#### Scenario: An interval below the floor is refused

- **WHEN** the interval is set to 59 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: An interval above one day is refused

- **WHEN** the interval is set to 86401 seconds
- **THEN** the command fails, nothing is persisted, and the stored interval remains in effect

#### Scenario: BitBucket's interval is untouched

- **WHEN** GitHub's interval is set to 600 seconds while BitBucket's is 300
- **THEN** `bitbucket.refreshSecs` is still 300
