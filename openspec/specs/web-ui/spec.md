# web-ui Specification

## Purpose

Defines an optional, local, self-served browser skin for SpecForge that renders the same OpenSpec state the desktop and terminal frontends do — a transport adapter over the shared headless application service rather than new behaviour. It covers the loopback HTTP command endpoint (mirroring the in-process `invoke(command, args)` surface), the one-way SSE event stream (reproducing the desktop's named cache events), the single host-detected frontend bundle, the two entry points (an embedded toggle in the desktop app and a standalone headless server), the localhost trust boundary, and the web-flavoured affordances (path-based workspace registration, hidden desktop-only settings). Parallels the `terminal-ui` capability: a thin presentation transport with no parsing, watching, git, or dashboard computation of its own.

## Requirements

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

**Review-action commands.** The server SHALL answer eight commands under the desktop's names, with the desktop's argument keys and results: `get_review_action_state`, `create_review_draft`, `edit_review_draft`, `recover_review_draft`, `start_review_draft_over`, `resume_review_operation`, `abandon_review_operation` and `act_on_pull_request`. It SHALL answer three more that exist on this transport alone and stand in for `submit_review`: `prepare_review_submission`, `confirm_review_submission` and `cancel_review_submission` (see the *A Submission Freezes One Exact Draft Revision* requirement in the `pull-request-actions` capability). All eleven SHALL be answered only inside the boundary of the *Browser Review Actions Hold to the Trusted Boundary* requirement in that capability. Outside it the server SHALL answer 403 with a plain error before any application-service method runs and before the action store is opened.

**Refusals.** A refused review action SHALL keep its structure over HTTP. The error envelope of a review-action refusal SHALL be `{ "error": <text>, "refusal": <the refusal> }`, the refusal serialised as the desktop command rejects with it, so that a revision conflict still carries the current draft. Every other error SHALL keep the envelope `{ "error": <text> }`. The shared frontend's web transport SHALL throw the `refusal` object itself when a response carries one, which is what a rejected desktop command hands the same code.

The shared frontend's wrappers for provider credential commands and for `submit_review` SHALL check that the host is Tauri and SHALL refuse locally before transport selection when it is not. Its wrappers for the three web-only commands SHALL refuse locally on Tauri, and its wrappers for the eight shared review-action commands SHALL make no host check. These frontend guards are defence in depth; the Rust dispatch surface and the review-action boundary SHALL remain the server boundary.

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

- **WHEN** a server bound to a non-loopback interface receives any of the eleven review-action commands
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

### Requirement: Single Frontend Bundle, Host-Detected Transport

The browser SHALL render from the same frontend bundle the desktop app uses, selecting its backend transport at runtime by detecting whether it is hosted inside the native shell. When hosted natively it SHALL use in-process invocation and native event subscription; when served over HTTP it SHALL use the HTTP command endpoint and the event stream.

#### Scenario: Same bundle runs natively

- **WHEN** the bundle runs inside the native desktop shell
- **THEN** it uses the in-process command and event mechanisms
- **AND** native-only affordances (window controls, native folder dialog) are active

#### Scenario: Same bundle runs in a browser

- **WHEN** the bundle runs in a browser served by the local web server
- **THEN** it uses the HTTP command endpoint and the event stream
- **AND** native-only affordances are replaced by their web equivalents or hidden

### Requirement: Two Entry Points Over One Server Core

The web server SHALL be implemented as a library that accepts an existing `AppService` and serves it, with two entry points: an embedded mode in which the running desktop app serves the web UI from the same `AppService` it already holds, and a standalone mode in which a headless binary bootstraps its own `AppService` from the shared configuration directory and serves only the web UI.

#### Scenario: Embedded mode shares the desktop's live state

- **WHEN** the desktop app enables web serving
- **THEN** the web server is driven by the same `AppService` instance as the desktop UI
- **AND** the browser observes the same live state and the same single watcher, with no second writer of application state

#### Scenario: Standalone mode serves without a GUI

- **WHEN** the standalone server binary is started against the shared configuration directory
- **THEN** it bootstraps its own `AppService`, populates it, and serves the web UI
- **AND** requires no tray, dock, or native window

### Requirement: Localhost Trust Boundary

The web server SHALL treat reachability and authorization as separate concerns: the bound interface controls *who can open a socket*, while a request-authority allowlist controls *which page may drive the API*.

While the server is bound to the loopback interface it SHALL validate every request's `Origin` and `Host` headers against an allowlist of trusted authorities and reject any request that does not match, so that an unrelated web page in the user's browser cannot drive workspace-registration or artifact-reading commands against the user's local filesystem.

The allowlist SHALL always include the loopback authorities (`localhost`, `127.0.0.1`, `::1`). It MAY additionally include the host's own Tailscale (MagicDNS) name when Tailscale Serve support is enabled (see *Tailscale Serve Access*). While the server is bound to loopback the allowlist SHALL contain only specific, known authorities — never a wildcard and never "any non-loopback host" — so that relaxing reachability through the Tailscale proxy never relaxes the cross-origin defense.

When, and only when, the operator has explicitly requested a non-loopback bind (see *Local Self-Served Web Server*), the server SHALL accept any `Host` and any `Origin`. This is a deliberate trade, not an oversight: an allowlist that rejected the address the server was just told to publish on would refuse every request the flag exists to serve. In this mode the allowlist provides no cross-origin and no DNS-rebinding defense, and the network the server is published on — together with every site any browser on that network visits — is the entire trust boundary. The mode SHALL remain unreachable except by explicit request on the invocation, and SHALL NOT be available to the embedded server at all.

Separately from the authority check, every response that serves the application shell (see *Deep-Link Durability of the Served Bundle*) SHALL carry `Content-Security-Policy: frame-ancestors 'none'` and `X-Frame-Options: DENY`, so that no other page can host the served UI in a frame, and `X-DNS-Prefetch-Control: off`, so that the browser does not resolve the hosts of the links in rendered content, such as a pull request's description and comments, before any of them is followed. Both entry points SHALL send these headers in every configuration: unlike the allowlist, they are neither set aside by an explicit network bind nor relaxed by Tailscale Serve support. The content-security policy the server sends SHALL consist of the `frame-ancestors` directive alone: it governs which pages may frame the shell, never what the shell loads, so remote images in the user's own artifacts still load.

#### Scenario: A cross-origin page is refused

- **WHEN** the server is bound to loopback and a request arrives whose `Origin` is not in the allowlist
- **THEN** the server refuses to dispatch the command
- **AND** no workspace is registered and no artifact is read as a result

#### Scenario: The application's own served UI is accepted

- **WHEN** a request originates from the UI the server itself serves (a loopback origin, or an enabled-and-trusted Tailscale origin)
- **THEN** the request passes the origin check
- **AND** the command is dispatched normally

#### Scenario: Loopback is always trusted

- **WHEN** a request arrives with a loopback `Host` and `Origin`
- **THEN** it passes the authority check regardless of whether Tailscale support is enabled

#### Scenario: A non-loopback authority that is not the configured one is refused

- **WHEN** the server is bound to loopback and a request arrives whose `Host` or `Origin` is a non-loopback authority that is not the server's own trusted Tailscale name
- **THEN** the server refuses the request
- **AND** does so even if the authority is some other `.ts.net` name

#### Scenario: An explicit network bind accepts any authority

- **WHEN** the standalone server is bound to a non-loopback interface at the operator's request, and a request arrives whose `Host` and `Origin` are arbitrary values
- **THEN** the authority check does not reject it
- **AND** the command is dispatched

#### Scenario: The default configuration is unchanged by the existence of the flag

- **WHEN** the server is started without requesting a non-loopback bind
- **THEN** the authority allowlist behaves exactly as it did before this capability existed
- **AND** a request bearing an arbitrary `Host` is refused

#### Scenario: The served shell refuses to be framed

- **WHEN** a browser requests the application shell, at the root or at a deep address
- **THEN** the response carries `Content-Security-Policy: frame-ancestors 'none'` and `X-Frame-Options: DENY`
- **AND** the browser refuses to display the served UI inside a frame on any page, whatever that page's origin

#### Scenario: The served shell turns off DNS prefetching

- **WHEN** a browser requests the application shell, at the root or at a deep address
- **THEN** the response carries `X-DNS-Prefetch-Control: off`

#### Scenario: The served policy governs framing only

- **WHEN** a browser requests the application shell
- **THEN** the response's `Content-Security-Policy` header carries the `frame-ancestors 'none'` directive and no other
- **AND** a remote image in a workspace artifact still loads when that artifact is rendered in the browser skin

#### Scenario: The shell headers hold in every configuration

- **WHEN** the application shell is served by the embedded server, by the standalone server on loopback, by the standalone server under an explicit network bind, or with Tailscale Serve support enabled
- **THEN** the response carries `Content-Security-Policy: frame-ancestors 'none'`, `X-Frame-Options: DENY` and `X-DNS-Prefetch-Control: off` in every case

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

### Requirement: Web-Flavoured Workspace Registration

In the web UI the user SHALL be able to register a workspace by supplying its path without a native OS folder dialog, and the supplied path SHALL flow into the same registration operation the desktop frontend uses. The web UI SHALL apply no acceptance rule of its own. A path is accepted or rejected only by the shared operation (see the *Manual Workspace Registration* requirement in the `workspace-registry` capability), and the web UI SHALL show the shared operation's rejection message unaltered.

#### Scenario: Registering a workspace by path in the browser

- **WHEN** the user supplies a workspace path in the web UI and confirms registration
- **THEN** the path is passed to the shared workspace-registration operation
- **AND** registration succeeds or fails by the same rules as the desktop frontend (a folder containing an `openspec/` subdirectory, or a folder inside a git working tree, is accepted)

#### Scenario: Registering a git repository without OpenSpec in the browser

- **WHEN** the user supplies the path of a git repository that has no `openspec/` subdirectory
- **THEN** the repository is registered
- **AND** its top-level row appears in the web UI's tree with the "no OpenSpec" marker (see the *Workspace Tree Hierarchy* requirement in the `spec-browser` capability)

### Requirement: Desktop-Only Settings Are Hidden in the Web UI

Settings that have no meaning for a browser skin or carry native security authority SHALL be hidden when the UI is served over HTTP. These are launch-on-login, OS-level notifications, the embedded web server and its Tailscale options, tray behaviour, and every GitHub or BitBucket credential source state, field, save action, clear action and legacy-migration control. Hiding them SHALL reuse the existing convention of omitting a control when its backing operation is not applicable.

Provider enabled switches, review skip patterns and other non-secret integration settings SHALL remain available in their existing browser groups. When credential guidance is needed, a provider card SHALL state that credentials are managed in the desktop app, but SHALL NOT reveal a credential value or offer a mutation. A settings group that this rule leaves with no applicable setting SHALL itself be omitted from the settings view's group navigation (see the *Groups With Nothing to Offer Are Omitted* requirement in the `settings-view` capability), so the browser skin never offers an empty group.

#### Scenario: Launch-on-login is absent in the browser

- **WHEN** the Settings view renders in the web UI
- **THEN** the launch-on-login control is not shown
- **AND** the remaining applicable settings render and function normally

#### Scenario: Provider credential controls are absent in the browser

- **WHEN** the Integrations group renders in the web UI
- **THEN** it shows no GitHub token or BitBucket username/token field, active/stored source state, save action, clear action or legacy re-save control
- **AND** provider enabled switches and applicable non-secret settings remain

#### Scenario: The Desktop app group is absent in the browser

- **WHEN** the Settings view renders in the web UI
- **THEN** its group navigation offers no Desktop app group
- **AND** the launch-on-login, notifications and web-server settings appear in no other group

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

### Requirement: Link Handling in the Browser Skin

In the web UI, a link click inside rendered artifact markdown SHALL NOT navigate the serving page. An absolute `http` or `https` link SHALL open in a new browser tab whose window is isolated from the opener (`rel="noopener noreferrer"` semantics).

Where the bundle is running as an installed standalone application there is no sibling tab to open, and the platform presents the opener-isolated destination as an in-application browser view instead — see the *Installed App Presents Its Own Icon and Window* requirement in the `web-app-install` capability. That presentation SHALL satisfy this requirement: what is normative is that the destination opens isolated from the opener and that the serving page itself does not navigate, not the particular window furniture the platform provides.

A relative link to a workspace file SHALL NOT navigate and SHALL NOT be fetched from the server; the UI SHALL instead present the link's target path in a non-navigating way (for example a tooltip or inline affordance), because the target exists on the serving host's filesystem, not necessarily the viewer's machine.

Notwithstanding *Command Transport Mirrors the In-Process Command Surface*, the web transport SHALL NOT expose any operation that opens files or URLs on the serving host: the desktop open operation is absent from the web dispatch surface, so no browser request can cause the server machine to launch an application.

#### Scenario: An external link opens in a new tab

- **WHEN** the user clicks an `http(s)` link in a rendered artifact in the web UI
- **THEN** the URL opens in a new browser tab with an opener-isolated window
- **AND** the SpecForge page itself does not navigate

#### Scenario: An external link in an installed app opens without navigating the app

- **WHEN** the user clicks an `http(s)` link in a rendered artifact while the bundle is running as an installed standalone application
- **THEN** the URL opens isolated from the opener in the platform's in-application browser view
- **AND** the SpecForge window itself does not navigate away from the artifact

#### Scenario: A workspace file link degrades without navigating

- **WHEN** the user clicks a relative link to an `.html` mockup in the web UI
- **THEN** the page does not navigate
- **AND** the UI presents the link's target path without opening anything

#### Scenario: The web surface cannot open files on the server

- **WHEN** any request is made against the web transport's dispatch surface
- **THEN** no available operation opens a file or URL on the serving host

### Requirement: Deep-Link Durability of the Served Bundle

The web server SHALL answer a request for any path that is not a bundled static asset with the application shell, so that an address deep-linking into the UI can be opened directly, reloaded, and bookmarked without the server needing to understand the address grammar.

Requests that do name a bundled static asset SHALL continue to be served as that asset with its own content type, so the fallback never shadows the bundle's own files. Address resolution remains entirely a frontend concern — see the *Cold-Load Address Resolution* requirement in the `view-routing` capability — and the server SHALL NOT be required to enumerate or validate addressable paths.

The shell fallback SHALL be bounded by the bundle's own static-asset namespace: a request naming a path inside that namespace for which no asset exists SHALL receive a not-found response rather than the shell, so that a consumer asking for an image or a manifest is never handed an HTML document under that request. The namespace SHALL be defined as an explicit set — the bundle's generated asset directory together with a fixed list of well-known root-level files such as the icons and the web app manifest — and SHALL NOT be inferred from the presence of a file extension, because addresses deep-linking into the UI are built from workspace and change identifiers that may themselves contain dots. Consumers probe well-known icon paths directly regardless of what the document declares, so this boundary is required even when every declared icon exists.

When no frontend bundle is present the server SHALL continue to report that the UI must be built, rather than returning an empty shell.

#### Scenario: A deep address is served the application shell

- **WHEN** a browser requests a path that deep-links into the UI and matches no bundled static asset
- **THEN** the server responds with the application shell
- **AND** the frontend resolves the address itself

#### Scenario: Reloading a deep address works

- **WHEN** the user reloads the browser at an address naming a change artifact
- **THEN** the page loads and renders that artifact
- **AND** the user is not returned to the home surface

#### Scenario: A static asset is not shadowed by the fallback

- **WHEN** a browser requests a path that names a bundled static asset
- **THEN** the server responds with that asset and its own content type
- **AND** it does not respond with the application shell

#### Scenario: A missing asset in the static namespace is not answered with the shell

- **WHEN** a browser requests a well-known icon path that the bundle does not contain
- **THEN** the server responds with a not-found status
- **AND** it does not respond with the application shell or an HTML content type

#### Scenario: A deep address containing a dot is still served the shell

- **WHEN** a browser requests a deep address whose workspace or change identifier contains a dot
- **THEN** the server responds with the application shell
- **AND** it does not respond with a not-found status

#### Scenario: A missing bundle still reports a build hint

- **WHEN** a request arrives and no frontend bundle is present
- **THEN** the server reports that the web UI assets were not found and must be built

### Requirement: Event Stream Recovers After Document Suspension

The frontend SHALL restore the event stream when the document is restored from a suspended or frozen state and the stream is no longer open, and SHALL re-read current state through the ordinary command surface once it has done so.

Reconnection alone SHALL NOT be treated as recovery. The stream carries no event identifiers and the server retains no event history — a lagging receiver is deliberately skipped rather than replayed — so a client that reconnects after a suspension has no way to learn what changed while it was suspended. Without the re-read, the UI would continue to present pre-suspension state until some unrelated event happened to arrive, while appearing live.

The frontend SHALL NOT replace a stream that is still open, so that ordinary visibility changes do not churn connections or re-read state without cause. The re-read SHALL be single-flight, so overlapping restorations collapse into one.

This requirement SHALL NOT be satisfied by adding replay to the server: the event broadcast is deliberately lossy, and retaining history to serve one consumer's lifecycle would reverse that decision in the shared application layer.

#### Scenario: A suspended app resumes with live state

- **WHEN** the document is suspended by the operating system and later restored, and the event stream is no longer open
- **THEN** the frontend establishes a new event stream
- **AND** it re-reads current state through the command surface
- **AND** the UI reflects changes that occurred while the document was suspended

#### Scenario: A healthy stream is not replaced

- **WHEN** the document is hidden and shown again while its event stream remains open
- **THEN** the frontend does not replace the stream
- **AND** it does not re-read state

#### Scenario: Overlapping restorations read state once

- **WHEN** the document is restored more than once before an in-flight state re-read completes
- **THEN** the frontend performs a single re-read rather than one per restoration

#### Scenario: The server gains no event history

- **WHEN** the event stream implementation is inspected
- **THEN** it assigns no event identifiers and retains no buffer of past events
- **AND** a lagging receiver is skipped rather than replayed

### Requirement: Bounded Tailscale Name Discovery

Discovering the host's Tailscale name from local Tailscale state SHALL complete within a fixed wall-clock bound of 3 seconds. When the process the system spawned to run the local Tailscale CLI has not finished by then, the system SHALL terminate that process and treat the name as undiscovered. Resolution then yields no name, so no non-loopback authority is trusted (fail closed), as the *Tailscale Serve Access* requirement prescribes when no name is available. A timeout SHALL NOT surface as an error and SHALL NOT leave the spawned process running.

A manually configured name SHALL short-circuit discovery, so no Tailscale process is started when an override is set, and a hung daemon cannot affect a host that names itself.

Discovery SHALL NOT run on the desktop's main (UI) thread, and SHALL NOT run inline on an async runtime worker. This covers the Settings view's resolved-name query and the trust-boundary construction when the embedded or standalone server starts. It runs on a blocking pool. A hung Tailscale daemon therefore cannot freeze the desktop window, and it delays server start-up by no more than the bound.

#### Scenario: A hung Tailscale CLI falls back within the bound

- **WHEN** Tailscale Serve support is enabled with no manual name, and the local Tailscale CLI does not exit
- **THEN** discovery gives up within the bound and the spawned process is terminated
- **AND** no Tailscale name is trusted, so a request bearing a tailnet `Host`/`Origin` is refused

#### Scenario: A manual override starts no process

- **WHEN** a manual Tailscale name is configured
- **THEN** resolving the name starts no Tailscale process

#### Scenario: The Settings view stays responsive while the name resolves

- **WHEN** the desktop Settings view asks for the resolved Tailscale name while the local Tailscale CLI is slow to answer
- **THEN** the window keeps painting and handling input until the answer, or the timeout, arrives

#### Scenario: Server start-up is not stalled by a hung CLI

- **WHEN** the embedded or standalone server starts with Tailscale Serve support enabled, no manual name, and a hung local Tailscale CLI
- **THEN** the server begins serving loopback requests within the bound, with no tailnet authority trusted

### Requirement: HTTP Caching of the Served Bundle

The web server SHALL tell the browser how long each part of the bundle may be reused. A reload then fetches only what changed since the last build, and no state is ever presented from a cache as though it were live.

Files in the bundle's generated asset directory (`assets/`) are named by a content hash, so a given path never changes content. The server SHALL serve them with a long-lived, immutable caching policy of one year.

Every response that serves the application shell, whether at the root, at `/index.html` or as the fallback for a deep address (see *Deep-Link Durability of the Served Bundle*), SHALL require the browser to revalidate before reuse. Each such response SHALL carry an entity tag derived from the shell's content. The same applies to the well-known root-level files whose paths stay stable across builds: the icons, the favicon and the web app manifest (see the *Served Document Declares an Icon Set* requirement in the `web-app-install` capability). They SHALL never receive the immutable policy.

A conditional request whose entity tag matches the current content SHALL be answered with a not-modified status and no body. When that response is for the application shell, it SHALL still carry every header the *Localhost Trust Boundary* requirement places on the shell, in every configuration. A conditional request whose tag does not match SHALL receive the full current content.

The report that the bundle must be built, and the not-found response for a missing path inside the static-asset namespace, SHALL forbid the browser from storing them in a cache. A bundle built after the server started then takes effect on the next load.

#### Scenario: A hashed asset is cached as immutable

- **WHEN** a browser requests a file under `assets/`
- **THEN** the response carries a caching policy marking it immutable for one year
- **AND** it is served with its own content type, as before

#### Scenario: The shell is revalidated on every load

- **WHEN** a browser requests the application shell at the root, at `/index.html` or at a deep address
- **THEN** the response requires revalidation before reuse and carries an entity tag
- **AND** it does not carry the immutable policy

#### Scenario: An unchanged shell is answered with not-modified and keeps its headers

- **WHEN** a browser requests the application shell with an `If-None-Match` matching the current shell's entity tag
- **THEN** the server responds with a not-modified status and no body
- **AND** the response carries `Content-Security-Policy: frame-ancestors 'none'`, `X-Frame-Options: DENY` and `X-DNS-Prefetch-Control: off`

#### Scenario: A rebuilt bundle is picked up on the next load

- **WHEN** the bundle has changed since the browser last loaded the shell, and the browser revalidates with the old entity tag
- **THEN** the server responds with the full new shell and a different entity tag

#### Scenario: Stable-path icons and the manifest are revalidated, not immutable

- **WHEN** a browser requests a declared icon, the favicon or the web app manifest
- **THEN** the response requires revalidation and carries an entity tag
- **AND** it does not carry the immutable policy

#### Scenario: The build hint is not cached

- **WHEN** no frontend bundle is present and a browser requests any path
- **THEN** the build-hint response forbids storing it in a cache

### Requirement: Compressed Responses Except the Event Stream

The web server SHALL compress response bodies with an encoding the client advertises in `Accept-Encoding`, at least gzip and Brotli, and SHALL mark such responses as varying by `Accept-Encoding`. This covers the bundle's scripts, stylesheets and shell, and the results of the command endpoint. A client that advertises no supported encoding SHALL receive the uncompressed body. A body too small to gain from compression MAY be sent uncompressed. Compression SHALL NOT change any response's status, content type or decoded body, and SHALL NOT change the command endpoint's wire shape or error envelope (see *Command Transport Mirrors the In-Process Command Surface*).

The event stream (see *Event Transport Reproduces the Frontend Event Contract*) SHALL NOT be compressed, so that each event reaches the browser when it is emitted rather than when a compressor flushes. Image types that are already compressed SHALL NOT be compressed again.

#### Scenario: A bundle script is compressed for a client that accepts it

- **WHEN** a browser that advertises Brotli or gzip requests a script under `assets/`
- **THEN** the response carries a matching `Content-Encoding` and `Vary: Accept-Encoding`
- **AND** the decoded body is byte-identical to the bundled file

#### Scenario: A client without compression gets the plain body

- **WHEN** a client that advertises no supported encoding requests a bundled asset or a command result
- **THEN** the response carries no `Content-Encoding`
- **AND** the body is the uncompressed content

#### Scenario: A command result is compressed without changing its shape

- **WHEN** a browser that advertises gzip dispatches a command whose result is larger than a trivial size, such as the workspace views or the dashboard
- **THEN** the response is compressed
- **AND** its decoded JSON is identical to the uncompressed result
- **AND** a failing command still decodes to the `{ "error": ... }` envelope with the same status

#### Scenario: The event stream is never compressed

- **WHEN** a browser that advertises Brotli and gzip opens the event stream
- **THEN** the stream response carries no `Content-Encoding`
- **AND** each event is delivered as it is emitted

#### Scenario: Images are not recompressed

- **WHEN** a browser that advertises gzip requests a raster icon
- **THEN** the response carries no `Content-Encoding`
