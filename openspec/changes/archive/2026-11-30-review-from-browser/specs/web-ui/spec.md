## MODIFIED Requirements

### Requirement: Local Self-Served Web Server

The application SHALL be able to serve a browser-renderable web UI from a local HTTP server that reflects this machine's registered OpenSpec workspaces. The web UI is optional and off by default.

The **embedded** server (the desktop app's serve toggle) SHALL bind to the loopback interface (`127.0.0.1`) only and SHALL NOT expose itself on any non-loopback network interface. No persisted configuration value SHALL be capable of moving it off loopback.

The **standalone** server binary SHALL bind to the loopback interface by default, and MAY bind a non-loopback interface only when the operator explicitly requests one as a command-line argument to that invocation (or its documented environment-variable fallback). The requested bind address SHALL NOT be readable from, or persisted to, the shared application settings, so that a non-loopback bind is always an explicit act of the invocation rather than a stored state that outlives it. A bind address that cannot be parsed SHALL be a fatal startup error, never a silent fallback to the default.

When bound to a non-loopback interface the server SHALL announce, at startup, that the UI is reachable from the network and unauthenticated, so the operator is told what the invocation published. The announcement SHALL also state that the served UI discloses the content of the listed pull requests — their changed files and conversations — read with the serving host's credentials. The listed pull requests are those that GitHub or BitBucket pull-request tracking lists while it is enabled: on GitHub, the open pull requests the account authored and those awaiting its review; on BitBucket, those the account authored (see the *One Constant Read-Only Query* requirement in the `github-pull-requests` capability and the *Authored Pull-Request Discovery* requirement in the `bitbucket-pull-requests` capability). Their repositories need not be cloned on the serving host, so the warning that the UI is unauthenticated would not, on its own, tell the operator that their content is served. The announcement SHALL further state that review actions are not offered on this bind (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability).

#### Scenario: Web UI is disabled by default

- **WHEN** the application starts with no web-serving configuration enabled
- **THEN** no local HTTP server is listening
- **AND** the desktop and terminal frontends behave exactly as before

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
- **AND** they are the same data the desktop and terminal frontends render from the shared `AppService`

#### Scenario: The network-bind announcement says review actions are off

- **WHEN** the standalone server binary is started with a non-loopback bind address requested on the command line
- **THEN** it prints, before serving, that review actions are not offered on this bind

### Requirement: Command Transport Mirrors the In-Process Command Surface

The web server SHALL expose a single command endpoint accepting a command name and an arguments object, dispatching supported requests to the same `AppService` / settings / watcher operations the desktop frontend invokes, and returning the operation's result or a structured error. The wire shape SHALL mirror the corresponding `invoke(command, args)` contract so the frontend's shared command layer differs only in transport where an operation is deliberately supported.

The mirror contract SHALL cover reads, local review-progress operations, non-secret configuration operations and the review-action commands named below. Operations whose effect acts on the serving host's own machine — such as the artifact-link open operation (see *Link Handling in the Browser Skin*) — SHALL be deliberately absent from the dispatch surface rather than mirrored. Provider credential setters and clearers, the desktop's `submit_review`, and every provider mutation other than a review submitted through the review-action commands SHALL likewise be absent. Requests naming any absent operation SHALL be rejected as unsupported before action-store initialisation or any application-service mutation runs.

**Review-action commands.** The server SHALL answer seven commands under the desktop's names, with the desktop's argument keys and results: `get_review_action_state`, `create_review_draft`, `edit_review_draft`, `recover_review_draft`, `start_review_draft_over`, `resume_review_operation` and `abandon_review_operation`. It SHALL answer three more that exist on this transport alone and stand in for `submit_review`: `prepare_review_submission`, `confirm_review_submission` and `cancel_review_submission` (see the *Native Confirmation Freezes One Exact Draft Revision* requirement in the `pull-request-actions` capability). All ten SHALL be answered only inside the boundary of the *Browser Review Actions Hold to the Trusted Boundary* requirement in that capability. Outside it the server SHALL answer 403 with a plain error before any application-service method runs and before the action store is opened.

**Refusals.** A refused review action SHALL keep its structure over HTTP. The error envelope of a review-action refusal SHALL be `{ "error": <text>, "refusal": <the refusal> }`, the refusal serialised as the desktop command rejects with it, so that a revision conflict still carries the current draft. Every other error SHALL keep the envelope `{ "error": <text> }`. The shared frontend's web transport SHALL throw the `refusal` object itself when a response carries one, which is what a rejected desktop command hands the same code.

The shared frontend's wrappers for provider credential commands and for `submit_review` SHALL check that the host is Tauri and SHALL refuse locally before transport selection when it is not. Its wrappers for the three web-only commands SHALL refuse locally on Tauri, and its wrappers for the seven shared review-action commands SHALL make no host check. These frontend guards are defence in depth; the Rust dispatch surface and the review-action boundary SHALL remain the server boundary.

#### Scenario: A command is dispatched and its result returned

- **WHEN** the browser sends a command request naming a supported read, local-progress or non-secret configuration command with its arguments
- **THEN** the server invokes the corresponding shared operation
- **AND** returns its result serialized identically to the desktop frontend's result for that command

#### Scenario: A failing command returns a structured error

- **WHEN** a dispatched command returns an error
- **THEN** the server responds with an error envelope the frontend can surface
- **AND** does not crash the server or the stream for other requests

#### Scenario: An unknown command is rejected

- **WHEN** the browser sends a request naming a command the dispatch table does not know
- **THEN** the server responds with an error indicating the command is unsupported
- **AND** no operation is performed

#### Scenario: A host-side effectful command is not mirrored

- **WHEN** the browser sends a command request naming the artifact-link open operation
- **THEN** the server rejects it as unsupported
- **AND** no file or URL is opened on the serving host

#### Scenario: A provider credential setter is not mirrored

- **WHEN** the browser sends a command request naming the GitHub token setter or BitBucket credential setter
- **THEN** the server rejects it as unsupported
- **AND** neither application settings nor the operating-system credential store changes

#### Scenario: A review action is not mirrored

- **WHEN** the browser sends a command request naming the desktop's `submit_review`
- **THEN** the server rejects it as unsupported
- **AND** the action store is not opened or normalised and no provider request is created

#### Scenario: Native-only wrappers fail before HTTP

- **WHEN** browser code calls a credential API wrapper or the `submit_review` wrapper directly
- **THEN** the wrapper reports that the operation requires the desktop app
- **AND** it sends no HTTP command request

#### Scenario: A shared review-action command answers as the desktop's does

- **WHEN** a browser on a loopback-bound server sends `create_review_draft` with the desktop's arguments
- **THEN** the server runs the application-service operation the desktop command runs
- **AND** returns the draft serialized identically to the desktop command's result

#### Scenario: A refusal keeps its structure

- **WHEN** `edit_review_draft` expects revision 8 while the current draft is at revision 9
- **THEN** the error envelope holds `error` and a `refusal` carrying the current draft
- **AND** the frontend's web transport throws that refusal object, as a rejected desktop command does

#### Scenario: A review-action command outside the boundary answers 403

- **WHEN** a server bound to a non-loopback interface receives any of the ten review-action commands
- **THEN** it answers 403 with a plain error
- **AND** no application-service method runs and the action store is not opened

#### Scenario: The web-only wrappers refuse on the desktop

- **WHEN** desktop code calls the `prepare_review_submission`, `confirm_review_submission` or `cancel_review_submission` wrapper
- **THEN** the wrapper refuses locally and invokes no command

### Requirement: Event Transport Reproduces the Frontend Event Contract

The web server SHALL stream the shared cache-change and service-notice events that belong to the browser frontend contract as a one-way server-to-client stream (Server-Sent Events). Each streamed event's name and payload SHALL be identical to the corresponding named event the desktop frontend listens for, so shared event handlers require no change beyond their subscription transport.

The web server SHALL also subscribe to the review-action broadcast defined by the *Review Action State Synchronises Every Review Surface* requirement in the `pull-request-actions` capability and SHALL stream each invalidation as `review-action-changed`, with the name and payload the desktop forwards to its windows, both taken from one envelope in the application layer. That broadcast stays separate from the shared cache events and service notices. The streamed event SHALL carry the pull-request reference and the draft revision or operation phase only, never draft prose, and the server SHALL retain none of it. It SHALL reach every client the event stream serves: the boundary of the *Browser Review Actions Hold to the Trusted Boundary* requirement governs the review-action commands, not the stream.

#### Scenario: A filesystem change reaches the browser as the same event

- **WHEN** a registered workspace's OpenSpec files change while a browser is connected to the event stream
- **THEN** the browser receives an event whose name and payload match the desktop frontend's named event for that change
- **AND** the frontend's existing handler for that event runs unmodified

#### Scenario: Event name-and-payload mapping has a single source

- **WHEN** the mapping from a shared cache event or service notice to its event name and payload is needed by both the desktop forwarder and the web stream
- **THEN** both obtain it from one shared mapping in the application layer
- **AND** the two transports emit identical wire shapes for the same shared event

#### Scenario: Review-action events are not shared events

- **WHEN** a review draft or operation changes while browser clients are connected
- **THEN** the SSE stream emits `review-action-changed` from the review-action broadcast's own envelope, not as a cache event or service notice
- **AND** the event carries the pull-request reference and the revision or phase, and no draft content

#### Scenario: The stream reconnects without losing the session

- **WHEN** the event stream connection drops transiently
- **THEN** the browser re-establishes the stream automatically
- **AND** subsequent shared events continue to be delivered

#### Scenario: A review-action event matches the desktop's

- **WHEN** the same invalidation is forwarded to a native window and streamed to a browser tab
- **THEN** both carry the event name `review-action-changed` and an identical payload
- **AND** both obtained them from the one envelope in the application layer

### Requirement: Read-Only Parity With the Desktop Frontend

The web UI SHALL preserve read parity with the desktop frontend for OpenSpec state and provider data, together with the existing local configuration and local review-progress operations explicitly mirrored by *Command Transport Mirrors the In-Process Command Surface*. It SHALL NOT introduce write operations against OpenSpec artifacts or local git state. Its one provider write SHALL be the desktop's provider-review capability, reached through the review-action commands of that requirement: a review the reviewer drafted and explicitly confirmed. Reading a pull request in the browser SHALL never post, edit or delete a provider comment, reply, review or decision.

Review actions SHALL be offered on a loopback bind, which includes a server reached through Tailscale Serve, and SHALL be refused on a non-loopback bind (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability). Provider credential setters and clearers SHALL be absent on every bind. Network placement or trusted `Origin`/`Host` validation SHALL not enable them.

#### Scenario: No artifact mutation from the browser

- **WHEN** the user interacts with the web UI
- **THEN** OpenSpec artifact files and local git state are not modified through the web UI
- **AND** local review-progress and supported non-secret configuration operations remain available

#### Scenario: Pull-request reading cannot post a review

- **WHEN** the browser skin shows a pull request and its changed files
- **THEN** opening, refreshing or marking review progress sends no provider mutation
- **AND** a comment, reply, approval or request for changes is posted only by a review the reviewer drafted and confirmed

#### Scenario: Publishing the server does not widen review authority

- **WHEN** the server is explicitly bound off loopback
- **THEN** connected browsers are refused every review-action command and keep the commands for reading
- **AND** no provider credential command becomes available

#### Scenario: Tailscale Serve offers what loopback offers

- **WHEN** the server is reached through Tailscale Serve by a visitor the login allow-list admits
- **THEN** that browser receives the command surface a loopback client receives, the review-action commands included
- **AND** no provider credential command becomes available

### Requirement: Tailscale Serve Access

The web server SHALL support being reached over a Tailscale tailnet via `tailscale serve` without binding any non-loopback interface itself. When Tailscale Serve support is enabled, the server SHALL add the host's own Tailscale (MagicDNS) name to the request-authority allowlist (for both `Origin` and `Host`, because `tailscale serve` preserves the original `Host`), and SHALL continue to reject every other non-loopback authority. Tailscale Serve support SHALL be off by default.

The server SHALL NOT bind a non-loopback interface to provide this access; reachability beyond the machine is provided exclusively by the external `tailscale serve` proxy, which connects to the loopback port. An explicitly requested non-loopback bind (see *Local Self-Served Web Server*) is a separate, independent mechanism and is never required for, nor implied by, Tailscale Serve access. Tailscale Funnel (public-internet exposure) is explicitly not supported.

The server SHOULD determine its own Tailscale name from the local Tailscale state rather than requiring the user to enter it, and SHALL allow a manually configured name as an override and as a fallback when the name cannot be determined. When no Tailscale name is available, the server SHALL trust no non-loopback authority (fail closed).

The server MAY enforce per-user authorization for Tailscale-proxied requests: when an allow-list of Tailscale user logins is configured, a request that reached the server through the proxy SHALL be accepted only if it also carries a Tailscale identity (`Tailscale-User-Login`) present in that list; when the allow-list is empty, the tailnet itself is the trust boundary. A request reached the server through the proxy when it bears the trusted Tailscale name, or when it carries any header the proxy adds to what it forwards (`X-Forwarded-For`, `X-Forwarded-Host`, `X-Forwarded-Proto`, `Forwarded`, or a `Tailscale-` identity header), whatever host it names: `Host` is the client's to choose, so a tailnet client naming a loopback host SHALL NOT be taken for a local one. The identity SHALL be trusted only on the basis that the server binds loopback (so the header cannot be forged by a remote peer, only by an already-trusted local process). A request made directly on the serving machine, naming a loopback host and carrying none of those headers, SHALL never require a login.

Because that basis does not survive a non-loopback bind — any peer able to reach the port could then supply the header itself — the server SHALL refuse to start when a non-loopback bind is requested while a non-empty login allow-list is configured, naming both inputs in the error. It SHALL NOT start with the login gate silently disabled, so a configured restriction can never appear to be in force while it is not. An enabled Tailscale integration with an *empty* login allow-list SHALL NOT block startup, since it only widens the authority allowlist that an explicit network bind already sets aside.

Tailscale Serve reaches the server while it stays bound to loopback, so the network-bind announcement (see *Local Self-Served Web Server*) never prints for it. The Tailscale Serve setting's description SHALL therefore make that disclosure itself: it SHALL state that, while GitHub or BitBucket pull-request tracking is enabled and no logins are listed, every device on the tailnet can read the content of the listed pull requests and post reviews on them, with the serving host's credentials, and it SHALL suggest a login allow-list to restrict that access.

#### Scenario: Disabled by default

- **WHEN** the server starts with Tailscale Serve support not enabled
- **THEN** no Tailscale name is in the authority allowlist
- **AND** a request bearing a tailnet `Host`/`Origin` is refused

#### Scenario: A serve-proxied request is accepted when enabled

- **WHEN** Tailscale Serve support is enabled with the host's tailnet name resolved, and a request arrives (via `tailscale serve`) whose `Host` and `Origin` are that tailnet name
- **THEN** the request passes the authority check and is dispatched

#### Scenario: Cross-origin is still refused with Tailscale enabled

- **WHEN** Tailscale Serve support is enabled and a request arrives whose `Origin` is a third-party site (e.g. a page the user opened on a tailnet device's browser)
- **THEN** the server refuses it, exactly as in the loopback-only configuration

#### Scenario: The app does not bind a non-loopback interface

- **WHEN** Tailscale Serve support is enabled
- **THEN** the server still binds only the loopback interface
- **AND** it does not accept connections addressed directly to a non-loopback interface (only `tailscale serve`, connecting from loopback, reaches it)

#### Scenario: Per-user authorization restricts to allowed logins

- **WHEN** an allow-list of Tailscale logins is configured and a serve-proxied request carries a `Tailscale-User-Login` that is in the list
- **THEN** the request is accepted
- **AND** an otherwise-identical request whose login is not in the list is refused

#### Scenario: A network bind with a configured login allow-list refuses to start

- **WHEN** the standalone server is started with a non-loopback bind requested while a non-empty Tailscale login allow-list is configured
- **THEN** it exits with a non-zero status and an error naming both the requested bind and the configured allow-list
- **AND** it does not begin serving with the login gate disabled

#### Scenario: An enabled integration without a login allow-list does not block a network bind

- **WHEN** the standalone server is started with a non-loopback bind requested while Tailscale Serve support is enabled but the login allow-list is empty
- **THEN** the server starts and serves

#### Scenario: The resolved Tailscale name is discoverable to the user

- **WHEN** Tailscale Serve support is enabled
- **THEN** the user can see which Tailscale name the server has resolved and trusted (so a wrong or stale name is diagnosable)

#### Scenario: The setting discloses the listed pull requests to the tailnet

- **WHEN** the Settings view renders the Tailscale Serve setting in the desktop app
- **THEN** its description states that, while GitHub or BitBucket pull-request tracking is enabled and no logins are listed, every device on the tailnet can read the listed pull requests' content and post reviews on them, with the serving host's credentials
- **AND** it suggests listing logins to restrict that access

#### Scenario: A forged loopback host does not skip the login allow-list

- **WHEN** an allow-list of Tailscale logins is configured and a request forwarded by the proxy names a loopback `Host` while carrying a `Tailscale-User-Login` that is not in the list, or no login at all
- **THEN** the request is refused, because the headers the proxy added mark it as forwarded
- **AND** the same request made directly on the serving machine, with none of those headers, is accepted without a login
