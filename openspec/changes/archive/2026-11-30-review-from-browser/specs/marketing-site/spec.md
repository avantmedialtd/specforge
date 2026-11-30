## MODIFIED Requirements

### Requirement: Read-only is framed as a design choice

The site's dedicated safety section SHALL replace the obsolete blanket read-only claim with the precise design boundary: SpecForge never edits specs, never toggles task checkboxes, never changes local work or git state; the desktop app and the browser skin can post a pull-request review, each only after the reviewer explicitly confirms one frozen draft; the terminal does not post reviews; and SpecForge never merges a pull request. It SHALL state that GitHub and BitBucket access remains off until configured and SHALL state that a server published on a non-loopback address offers no review actions.

The section SHALL frame these boundaries as deliberate design choices and SHALL NOT hedge them with "yet", "for now" or "v1 only". It SHALL not call the whole product read-only, because a confirmed review is a provider write.

#### Scenario: The read-only section reads as intent, not limitation

- **WHEN** the landing page renders
- **THEN** a dedicated section SHALL describe the local-work, explicit-review and never-merge boundaries as design choices
- **AND** it SHALL contain no hedging language implying those boundaries are temporary

#### Scenario: The read-only section covers pull requests

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that GitHub and BitBucket access remains off until configured
- **AND** it SHALL state that the desktop app and the browser skin post a review, and only after explicit confirmation of the exact draft
- **AND** it SHALL state that the terminal never posts one
- **AND** it SHALL state that a server published on a network address offers no review actions

#### Scenario: The safety section covers local work and merges

- **WHEN** the landing page's safety section renders
- **THEN** it SHALL state that SpecForge never changes local work or git state
- **AND** it SHALL state that SpecForge never merges a pull request

#### Scenario: The site no longer makes a blanket read-only claim

- **WHEN** the hero, safety section and pull-request documentation are read together
- **THEN** none describes all of SpecForge as read-only
- **AND** any use of "read-only" is scoped to a specific browser, terminal, token or data-reading behaviour
