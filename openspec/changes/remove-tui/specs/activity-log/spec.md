## MODIFIED Requirements

### Requirement: Single Persisting Instance

When several SpecForge instances share the application's data directory, for example the desktop app beside a standalone web server or a worktree dev slot, at most one of them SHALL persist activity events at any moment. An instance SHALL persist only while it holds an exclusive advisory lock on the persisted log. An instance that does not hold the lock SHALL still record events in memory for its own session's views, and SHALL NOT write them to the persisted log. An instance that acquires the lock after another releases it SHALL persist only the events it records from then on. A process that exits SHALL release the lock without any clean-shutdown step.

#### Scenario: Two instances observing one achievement persist it once

- **WHEN** two instances share the data directory and watch the same workspace
- **AND** a task is checked off in that workspace
- **THEN** the persisted log gains exactly one task-completed achievement for it

#### Scenario: A non-persisting instance still shows its own session's activity

- **WHEN** an instance that does not hold the lock records an achievement
- **THEN** that instance's Dashboard reflects the achievement
- **AND** the persisted log is not written by that instance

#### Scenario: Persistence passes to a surviving instance

- **WHEN** the instance holding the lock exits
- **AND** another instance then records an achievement
- **THEN** that instance acquires the lock and appends the achievement to the persisted log
