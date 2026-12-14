## ADDED Requirements

### Requirement: Scheduled full sweep

The system SHALL run mutation testing over every mutant in scope on a nightly
schedule and on manual dispatch, and SHALL fail that run when any mutant
survives or times out. A surviving mutant anywhere in scope is therefore a
failure to be resolved, by an assertion that catches it or by an exclusion in
`.cargo/mutants.toml` with a written reason, and not a backlog.

The sweep SHALL be split into shards that are disjoint and together cover every
mutant exactly once, each shard reporting independently so that one shard's
survivors do not hide another's. Scope, exclusions, build profile and timeouts
SHALL come from `.cargo/mutants.toml`, as for the changed-lines gate.

The sweep SHALL be skipped when everything a verdict depends on (the two
in-scope crates, the mutation configuration, the dependency lock, the workspace
manifest and the sweep workflow itself) is unchanged since a sweep in which
every shard passed. A record of a green sweep SHALL be written only after every
shard passed. A manual dispatch SHALL be able to force a sweep regardless.

The sweep SHALL run in its own workflow, separate from the changed-lines gate
and from the `continuous-integration` pipeline, so that neither is delayed or
cancelled by it.

#### Scenario: A survivor on an untouched line fails the sweep
- **WHEN** a mutant of a line that no recent push changed is caught by no test
- **THEN** the nightly sweep fails and lists the mutant in the job summary

#### Scenario: Every mutant is tested exactly once
- **WHEN** a sweep runs across its shards
- **THEN** each mutant in scope is tested by exactly one shard

#### Scenario: An unchanged tree is not swept again
- **WHEN** the nightly run starts and the in-scope tree already has a green sweep on record
- **THEN** no shard runs and the run succeeds

#### Scenario: A failed sweep leaves no record
- **WHEN** any shard reports a survivor or a timeout
- **THEN** no green-sweep record is written and the next nightly run sweeps again

#### Scenario: A manual dispatch can force a sweep
- **WHEN** a maintainer dispatches the workflow with the force option
- **THEN** every shard runs even though a green sweep is on record

## MODIFIED Requirements

### Requirement: Local invocation and recorded baseline

The system SHALL document, in both the `README.md` and `CLAUDE.md` command
tables, how a developer reproduces the gate's verdict locally before pushing,
how to list the mutants in scope without building, and how to mutate a single
file. The documented local command SHALL match what continuous integration runs,
so that a green local result predicts a green gate.

The full mutation picture is produced by the scheduled sweep (see the
*Scheduled full sweep* requirement), and the command that reproduces it locally
SHALL be documented. The result of the most recent recorded sweep SHALL be kept
in `README.md` as a dated table giving the scope and the caught, missed,
timed-out and unviable counts. A recorded sweep SHALL show no missed and no
timed-out mutant.

#### Scenario: Developer reproduces the gate before pushing
- **WHEN** a developer runs the documented local command on a branch with in-scope changes
- **THEN** the mutants tested are the same ones the gate would test for that branch

#### Scenario: Scope is verifiable without a build
- **WHEN** a developer lists the mutants in scope after editing the configuration
- **THEN** the list is produced without compiling the workspace

#### Scenario: The recorded baseline is dated and reproducible
- **WHEN** a full sweep is completed
- **THEN** `README.md` carries its date, scope, counts, and the command that produced it
