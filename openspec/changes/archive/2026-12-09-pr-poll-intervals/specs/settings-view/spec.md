## ADDED Requirements

### Requirement: Each Pull-Request Card Sets Its Own Refresh Interval

While a pull-request integration is on, its card in the Integrations group SHALL offer a numeric field holding that provider's refresh interval in seconds, on the desktop and in the browser skin alike: an interval is not a credential. The GitHub card's field SHALL write only GitHub's interval and the BitBucket card's only BitBucket's (see the *The GitHub Refresh Interval Is a Setting* requirement in the `github-pull-requests` capability and the *The BitBucket Refresh Interval Is a Setting* requirement in the `bitbucket-pull-requests` capability). The field SHALL NOT be shown while the integration is off.

The field SHALL persist by the *Settings Persist by One Rule* requirement. A committed value outside 60 to 86400 seconds, or one that is not a whole number, SHALL be refused on the field without a write.

#### Scenario: Each card shows its own stored interval

- **WHEN** both pull-request integrations are on, with GitHub's interval at 120 seconds and BitBucket's at 300
- **THEN** the GitHub card's field shows 120 and the BitBucket card's shows 300

#### Scenario: Committing one card's interval writes that provider only

- **WHEN** the user commits 600 in the GitHub card's field
- **THEN** exactly one write is made, setting GitHub's interval to 600
- **AND** BitBucket's interval is not written and its field still shows its stored value

#### Scenario: An interval below one minute is refused on the field

- **WHEN** the user commits 30 in either card's field
- **THEN** nothing is persisted
- **AND** the field reports that the interval must be from 60 to 86400 seconds

#### Scenario: The browser skin offers the interval

- **WHEN** the BitBucket pull-request integration is on in the browser skin
- **THEN** its card offers the refresh-interval field while still offering no credential control

#### Scenario: A card that is off offers no interval

- **WHEN** the GitHub pull-request integration is off
- **THEN** its card shows no refresh-interval field
