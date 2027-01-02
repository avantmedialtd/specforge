## MODIFIED Requirements

### Requirement: Local Self-Served Web Server

The application SHALL be able to serve a browser-renderable web UI from a local HTTP server that reflects this machine's registered OpenSpec workspaces. The web UI is optional and off by default.

The **embedded** server (the desktop app's serve toggle) SHALL bind to the loopback interface (`127.0.0.1`) only and SHALL NOT expose itself on any non-loopback network interface. No persisted configuration value SHALL be capable of moving it off loopback.

The **standalone** server binary SHALL bind to the loopback interface by default, and MAY bind a non-loopback interface only when the operator explicitly requests one as a command-line argument to that invocation (or its documented environment-variable fallback). The requested bind address SHALL NOT be readable from, or persisted to, the shared application settings, so that a non-loopback bind is always an explicit act of the invocation rather than a stored state that outlives it. A bind address that cannot be parsed SHALL be a fatal startup error, never a silent fallback to the default.

When bound to a non-loopback interface the server SHALL announce, at startup, that the UI is reachable from the network and unauthenticated, so the operator is told what the invocation published. The announcement SHALL also state that the served UI discloses the content of the listed pull requests — their changed files and conversations — read with the serving host's credentials. The listed pull requests are those that GitHub or BitBucket pull-request tracking lists while it is enabled: on GitHub, the open pull requests the account authored and those awaiting its review; on BitBucket, those the account authored (see the *One Constant Read-Only Query* requirement in the `github-pull-requests` capability and the *Authored Pull-Request Discovery* requirement in the `bitbucket-pull-requests` capability). Their repositories need not be cloned on the serving host, so the warning that the UI is unauthenticated would not, on its own, tell the operator that their content is served. The announcement SHALL further state that review actions are not offered on this bind (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability).

#### Scenario: Web UI is disabled by default

- **WHEN** the application starts with no web-serving configuration enabled
- **THEN** no local HTTP server is listening
- **AND** the desktop app behaves exactly as before

#### Scenario: Enabled embedded server binds loopback only

- **WHEN** the web UI is enabled on a configured port from the desktop app
- **THEN** the server accepts connections on `127.0.0.1:<port>`
- **AND** the server does not accept connections addressed to a non-loopback interface

#### Scenario: The embedded server cannot be moved off loopback

- **WHEN** the shared application settings are edited by any means available to a user
- **THEN** there is no setting whose value causes the embedded server to bind a non-loopback interface

#### Scenario: Standalone server binds loopback by default

- **WHEN** the standalone server binary is started with no bind address requested
- **THEN** it binds the loopback interface, exactly as before this capability existed
- **AND** it does not accept connections addressed to a non-loopback interface

#### Scenario: Standalone server binds a requested network interface

- **WHEN** the standalone server binary is started with a non-loopback bind address requested on the command line
- **THEN** it accepts connections addressed to that interface
- **AND** it prints, before serving, that the UI is reachable from the network and unauthenticated

#### Scenario: The network-bind announcement names the listed pull requests

- **WHEN** the standalone server binary is started with a non-loopback bind address requested on the command line
- **THEN** it prints, before serving, that the served UI also discloses the listed pull requests' content
- **AND** it states that this content is read with the serving host's credentials

#### Scenario: A malformed bind address is fatal

- **WHEN** the standalone server binary is started with a bind address that cannot be parsed
- **THEN** it exits with a non-zero status and a message naming the offending value
- **AND** it does not fall back to the default bind and does not begin serving

#### Scenario: Served UI reflects this machine's workspaces

- **WHEN** a browser loads the served UI
- **THEN** the workspaces, changes, and dashboard rendered are those of the registered workspaces on the machine running the server
- **AND** they are the same data the desktop app renders from the shared `AppService`

#### Scenario: The network-bind announcement says review actions are off

- **WHEN** the standalone server binary is started with a non-loopback bind address requested on the command line
- **THEN** it prints, before serving, that review actions are not offered on this bind
