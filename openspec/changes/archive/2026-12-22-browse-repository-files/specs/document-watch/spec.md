## MODIFIED Requirements

### Requirement: Per-Document Watch Registration

The application SHALL provide a way for a surface rendering one document or file preview to register interest in that document's file, and to release it. A registration SHALL be identified by the pair of an authorized browse root and a root-relative path — the same pair the guarded file read takes (see the *Guarded Workspace File Read* requirement in the `workspace-file-browser` capability).

Registration SHALL authorize the browse root against the workspace registry before any filesystem watch is established, refusing a root that is neither a registered or registry-discovered workspace nor a path inside a registered repository. Registration SHALL apply the same path guard the read applies — rejecting absolute paths, parent-directory components, resolved paths that escape the canonicalised root including through a symlink, and paths excluded by the guarded read. A registration SHALL NOT be able to establish a watch anywhere the corresponding read would be refused.

Registration SHALL be keyed by canonical root and relative path, using the same canonicalization the registry keys on, so two callers naming one file through different but equivalent paths hold the same registration.

#### Scenario: Registration for an unregistered root is refused

- **WHEN** a document watch is requested for a root that is neither a registered workspace nor inside a registered repository
- **THEN** the registration is refused
- **AND** no filesystem watch is established

#### Scenario: A traversal path is refused

- **WHEN** a document watch is requested for a relative path containing parent-directory components that would resolve outside the browse root
- **THEN** the registration is refused
- **AND** no filesystem watch is established

#### Scenario: A non-markdown path is refused

- **WHEN** a document watch is requested for an ignored untracked `.env` file
- **THEN** the registration is refused

#### Scenario: A listed source file can be watched

- **WHEN** a document watch is requested for a listed regular source or image file
- **THEN** the registration is accepted

#### Scenario: Equivalent paths share one registration

- **WHEN** two surfaces register the same file through browse-root paths that canonicalise to the same location
- **THEN** both hold the same registration
