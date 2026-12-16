## ADDED Requirements

### Requirement: Files Offers What Changed Since Viewed

When the displayed review progress, for the displayed commits, counts files changed since they were viewed, Files SHALL show a notice above the diff naming how many ("3 files changed since you viewed them") with a Show them control. Show them SHALL apply the Changed since review filter and select the first such file in the navigator's order. The notice SHALL be dismissible for the displayed commits and SHALL not return for them in that view. Opening the pull request SHALL NOT itself change the tab, the filter or the selection (see *PR Working Views and Resumption* and *A Default File Filter*). The notice SHALL add no request.

#### Scenario: Returning after a push
- **WHEN** the reviewer opens Files on a PR where three viewed files changed in a push
- **THEN** a notice says 3 files changed since you viewed them
- **AND** Show them filters to those files and selects the first

#### Scenario: Opening moves nothing
- **WHEN** a PR with changed-since-viewed files opens at its saved Overview tab
- **THEN** it opens at Overview with its saved filter and file
