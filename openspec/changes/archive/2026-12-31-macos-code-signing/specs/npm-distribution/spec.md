## MODIFIED Requirements

### Requirement: Publication Attaches Build Provenance

Publication SHALL attach npm build provenance, established from the release workflow's OIDC identity, to every package the release pipeline publishes. Provenance states where a package was built; it SHALL NOT be described as code signing. The published README SHALL state whether that version's macOS binaries are signed. The one-time placeholder publications (*Package Names Are Bootstrapped Before Automated Publication*) SHALL be the only unattested versions of these packages.

#### Scenario: Published packages carry provenance

- **WHEN** a package published by the pipeline is inspected on the registry
- **THEN** it reports verified build provenance linking it to this repository and the workflow run that produced it

#### Scenario: Provenance does not imply a signed binary

- **WHEN** documentation or release notes describe the npm channel
- **THEN** they do not present provenance as code signing, and claim a signature only for the macOS binaries of a signed release
