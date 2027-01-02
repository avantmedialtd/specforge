## MODIFIED Requirements

### Requirement: Full line coverage of the headless crates

Every production line of `openspec-core` and `openspec-app` SHALL be executed
by the two crates' test suites, or be excused under the *Reasoned coverage
exclusions* requirement. Stated as the quantity the gate holds:

$$\mathit{uncovered} = \mathit{production\ lines} - \mathit{covered} - \mathit{excused} = 0$$

A production line is any instrumented line of the two crates' `src/` trees that
is not part of an item compiled only for tests (`#[cfg(test)]`). Test-only
items SHALL be exempt: an unexecuted line there is a helper's failure arm,
which runs only when a test fails.

The two shell crates and the TypeScript frontend are out of scope, on the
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
