# line-coverage Specification

## Purpose

Defines how SpecForge measures the *extent* of its test suite over the two
headless crates, `openspec-core` and `openspec-app`: every production line is
executed by a test, or is excused where it stands with a written reason. This
capability covers what counts as a production line, how a line no test can run
is excused and what keeps that excuse honest, and the continuous-integration
job that fails a push leaving a line uncovered. Coverage says a line ran, not
that anything checked what it did; that is the `mutation-testing` capability.

## Requirements

### Requirement: Full line coverage of the headless crates

Every production line of `openspec-core` and `openspec-app` SHALL be executed
by the two crates' test suites, or be excused under the *Reasoned coverage
exclusions* requirement. Stated as the quantity the gate holds:

$$\mathit{uncovered} = \mathit{production\ lines} - \mathit{covered} - \mathit{excused} = 0$$

A production line is any instrumented line of the two crates' `src/` trees that
is not part of an item compiled only for tests (`#[cfg(test)]`). Test-only
items SHALL be exempt: an unexecuted line there is a helper's failure arm,
which runs only when a test fails.

The three shell crates and the TypeScript frontend are out of scope, on the
grounds given by the *Mutation-testing scope* requirement in the
`mutation-testing` capability.

#### Scenario: An untested production line fails the gate
- **WHEN** a production line of `openspec-app` is executed by no test and sits in no exclusion
- **THEN** the coverage gate exits non-zero and names the file and line

#### Scenario: Test-only code is not measured
- **WHEN** a line inside a `#[cfg(test)]` module or test-only helper is never executed
- **THEN** the gate does not report it

#### Scenario: A fully covered tree passes
- **WHEN** every production line is covered or excused
- **THEN** the gate exits zero and prints the covered, excused and uncovered totals

#### Scenario: An empty report does not pass
- **WHEN** the coverage report names no source file
- **THEN** the gate exits non-zero rather than reporting zero uncovered lines

### Requirement: Reasoned coverage exclusions

A line that no test can execute MAY be excused by enclosing it in an exclusion
block in the source: a `// coverage:off` comment carrying a written reason on
the same line, closed by a `// coverage:on` comment. The reason SHALL state why
no test can run the code. Laborious is not a reason; code whose decisions can
be separated from its I/O SHALL be restructured and tested instead.

A block SHALL be closed, and blocks SHALL NOT nest. A marker that is missing
its reason, unclosed, unopened or nested SHALL fail the gate.

An exclusion SHALL earn its place: a block in which every instrumented line is
executed SHALL fail the gate as stale. A block containing no instrumented line,
as when its code is compiled out on the platform that produced the report,
SHALL NOT be judged stale.

#### Scenario: An excluded line does not fail the gate
- **WHEN** an unexecuted production line sits inside a closed exclusion block that carries a reason
- **THEN** the gate does not report the line and counts it as excused

#### Scenario: An exclusion without a reason is rejected
- **WHEN** a `// coverage:off` marker has no text after it
- **THEN** the gate exits non-zero and names the marker's line

#### Scenario: A stale exclusion is rejected
- **WHEN** every instrumented line inside an exclusion block is executed by a test
- **THEN** the gate exits non-zero and says the markers can be removed

#### Scenario: A platform-only block is left alone
- **WHEN** an exclusion block encloses code that is not compiled on the reporting platform
- **THEN** the gate neither counts it nor reports it as stale

### Requirement: Coverage gate in continuous integration

The system SHALL measure line coverage on every push, in a job of the
`continuous-integration` pipeline that builds only `openspec-core` and
`openspec-app`, and SHALL fail the build when the gate fails. The job SHALL NOT
require the frontend bundle or the Tauri system libraries. Its verdict on the
Linux runner is authoritative; a local run on another platform is a preview.

The local command SHALL be documented in the `README.md` and `CLAUDE.md`
command tables and SHALL be the command continuous integration runs.

#### Scenario: A push that adds an untested line is failed
- **WHEN** a push adds a production line to `openspec-core` that no test executes
- **THEN** the coverage job fails and its log names the file and line

#### Scenario: The job needs no frontend build
- **WHEN** the coverage job runs in a checkout without the gitignored `dist/` directory
- **THEN** it builds, tests and reports without compiling a shell crate

#### Scenario: Developer reproduces the verdict locally
- **WHEN** a developer runs the documented coverage command
- **THEN** the same measurement and the same rule are applied as in continuous integration
