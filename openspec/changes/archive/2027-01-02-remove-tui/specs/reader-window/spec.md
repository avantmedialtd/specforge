## MODIFIED Requirements

### Requirement: Reader Windows Are a Windowed-Host Capability

Reader windows SHALL be available in the SpecForge desktop application and in the served web UI, which both have a window system to open one in. In the served web UI a reader SHALL be opened as a browser window or tab identified by the document, so that requesting a reader for a document that already has one reuses and focuses it rather than opening a second.

#### Scenario: The desktop application opens a native reader window

- **WHEN** the user performs the open gesture in the SpecForge desktop application
- **THEN** a native reader window opens for that document

#### Scenario: The served web UI opens a reader window

- **WHEN** the user performs the open gesture in the served web UI
- **THEN** a browser window or tab opens showing that document as a reader
- **AND** repeating the gesture for the same document reuses and focuses it
