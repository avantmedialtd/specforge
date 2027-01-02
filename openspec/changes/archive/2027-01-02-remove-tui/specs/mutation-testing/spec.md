## MODIFIED Requirements

### Requirement: Mutation-testing scope

The system SHALL generate mutants only from the headless crates
`openspec-core` and `openspec-app`, and SHALL express that scope in
`.cargo/mutants.toml` rather than on the command line, so that `cargo mutants`
invoked with no arguments from the repository root is already correctly scoped.

The two shell crates, `specforge` and `specforge-web`, SHALL be out of scope. They
cannot be built in a mutation scratch tree at all: both require the built
frontend at compile time — Tauri's `generate_context!` validates `frontendDist`
and `specforge-web` embeds the same directory via `RustEmbed` — and that
directory is gitignored, which the scratch-tree copy honours.

Individual files and mutant patterns MAY be excluded, and every exclusion SHALL
carry a written reason in `.cargo/mutants.toml` stating why a mutant there
would measure something other than product behaviour. Test instrumentation that
is deliberately compiled into the library rather than `#[cfg(test)]`-gated —
because integration tests link the crate as an ordinary dependency — SHALL be
excluded on those grounds.

The configured scope SHALL be expressed such that a single-file command-line
filter still narrows the run to that file. A configured file allowlist is
unioned with the command-line filter rather than intersected with it, which
would silently expand a single-file invocation into a full sweep; the scope is
therefore expressed as exclusions.

#### Scenario: Bare invocation is already scoped
- **WHEN** a developer runs `cargo mutants` with no arguments from the repository root
- **THEN** every generated mutant is in `crates/openspec-core/src/` or `crates/openspec-app/src/`
- **AND** no mutant is generated from `specforge` or `specforge-web`

#### Scenario: The Tauri dependency graph is never built
- **WHEN** a mutation run builds its baseline in a scratch tree that lacks the gitignored `dist/` directory
- **THEN** the baseline builds and passes
- **AND** no shell crate is compiled, so the absent `dist/` cannot fail the build

#### Scenario: A single-file filter narrows to that file
- **WHEN** a developer runs `cargo mutants -f crates/openspec-core/src/git.rs`
- **THEN** only mutants from that file are tested
- **AND** the run does not silently expand to the full configured scope
