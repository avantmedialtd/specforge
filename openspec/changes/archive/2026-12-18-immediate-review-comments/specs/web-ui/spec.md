## ADDED Requirements

### Requirement: Command Transport Mirrors the Desktop Command Surface

The web server SHALL expose a single command endpoint accepting a command name and an arguments object, dispatching supported requests to the same `AppService` / settings / watcher operations the desktop frontend invokes, and returning the operation's result or a structured error. The wire shape SHALL mirror the corresponding `invoke(command, args)` contract so the frontend's shared command layer differs only in transport where an operation is deliberately supported.

The mirror contract SHALL cover reads, local review-progress operations, non-secret configuration operations and the review-action commands named below. Operations whose effect acts on the serving host's own machine — such as the artifact-link open operation (see *Link Handling in the Browser Skin*) — SHALL be deliberately absent from the dispatch surface rather than mirrored. Provider credential setters and clearers, and every provider mutation other than an action sent through the review-action commands, SHALL likewise be absent. Requests naming any absent operation SHALL be rejected as unsupported before any application-service mutation runs.

**Review-action commands.** The server SHALL answer two commands under the desktop's names, with the desktop's argument keys and results: `get_review_action_state` and `act_on_pull_request`. It SHALL answer none of its own, and none of the retired draft and submission commands. Both SHALL be answered only inside the boundary of the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability. Outside it the server SHALL answer 403 with a plain error before any application-service method runs.

**Refusals.** A refused review action SHALL keep its structure over HTTP. The error envelope of a review-action refusal SHALL be `{ "error": <text>, "refusal": <the refusal> }`, the refusal serialised as the desktop command rejects with it. Every other error SHALL keep the envelope `{ "error": <text> }`. The shared frontend's web transport SHALL throw the `refusal` object itself when a response carries one, which is what a rejected desktop command hands the same code.

The shared frontend's wrappers for provider credential commands SHALL check that the host is Tauri and SHALL refuse locally before transport selection when it is not. Its wrappers for the two review-action commands SHALL make no host check. These frontend guards are defence in depth; the Rust dispatch surface and the review-action boundary SHALL remain the server boundary.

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
- **WHEN** the browser sends a command request naming a retired draft or submission command, such as `submit_review` or `create_review_draft`
- **THEN** the server rejects it as unsupported
- **AND** no provider request is created

#### Scenario: Native-only wrappers fail before HTTP
- **WHEN** browser code calls a credential API wrapper directly
- **THEN** the wrapper reports that the operation requires the desktop app
- **AND** it sends no HTTP command request

#### Scenario: A shared review-action command answers as the desktop's does
- **WHEN** a browser on a loopback-bound server sends `act_on_pull_request` with the desktop's arguments
- **THEN** the server runs the application-service operation the desktop command runs
- **AND** returns its result serialized identically to the desktop command's result

#### Scenario: A refusal keeps its structure
- **WHEN** `act_on_pull_request` names a line the cached detail does not show
- **THEN** the error envelope holds `error` and a `refusal` naming the stale anchor
- **AND** the frontend's web transport throws that refusal object, as a rejected desktop command does

#### Scenario: A review-action command outside the boundary answers 403
- **WHEN** a server bound to a non-loopback interface receives either review-action command
- **THEN** it answers 403 with a plain error
- **AND** no application-service method runs

## MODIFIED Requirements

### Requirement: Event Transport Reproduces the Frontend Event Contract

The web server SHALL stream the shared cache-change and service-notice events that belong to the browser frontend contract as a one-way server-to-client stream (Server-Sent Events). Each streamed event's name and payload SHALL be identical to the corresponding named event the desktop frontend listens for, so shared event handlers require no change beyond their subscription transport.

The web server SHALL also subscribe to the review-action broadcast defined by the *Action Invalidations Reach Every Review Surface* requirement in the `pull-request-actions` capability and SHALL stream each invalidation as `review-action-changed`, with the name and payload the desktop forwards to its windows, both taken from one envelope in the application layer. That broadcast stays separate from the shared cache events and service notices. The streamed event SHALL carry the pull-request reference only, never what was written, and the server SHALL retain none of it. It SHALL reach every client the event stream serves: the boundary of the *Browser Review Actions Hold to the Trusted Boundary* requirement governs the review-action commands, not the stream.

#### Scenario: A filesystem change reaches the browser as the same event

- **WHEN** a registered workspace's OpenSpec files change while a browser is connected to the event stream
- **THEN** the browser receives an event whose name and payload match the desktop frontend's named event for that change
- **AND** the frontend's existing handler for that event runs unmodified

#### Scenario: Event name-and-payload mapping has a single source

- **WHEN** the mapping from a shared cache event or service notice to its event name and payload is needed by both the desktop forwarder and the web stream
- **THEN** both obtain it from one shared mapping in the application layer
- **AND** the two transports emit identical wire shapes for the same shared event

#### Scenario: Review-action events are not shared events
- **WHEN** an action takes effect on a pull request while browser clients are connected
- **THEN** the SSE stream emits `review-action-changed` from the review-action broadcast's own envelope, not as a cache event or service notice
- **AND** the event carries the pull-request reference and nothing else

#### Scenario: The stream reconnects without losing the session

- **WHEN** the event stream connection drops transiently
- **THEN** the browser re-establishes the stream automatically
- **AND** subsequent shared events continue to be delivered

#### Scenario: A review-action event matches the desktop's

- **WHEN** the same invalidation is forwarded to a native window and streamed to a browser tab
- **THEN** both carry the event name `review-action-changed` and an identical payload
- **AND** both obtained them from the one envelope in the application layer

### Requirement: Read-Only Parity With the Desktop Frontend

The web UI SHALL preserve read parity with the desktop frontend for OpenSpec state and provider data, together with the existing local configuration and local review-progress operations explicitly mirrored by *Command Transport Mirrors the Desktop Command Surface*. It SHALL NOT introduce write operations against OpenSpec artifacts or local git state. Its provider writes SHALL be the desktop's pull-request actions, reached through the review-action commands of that requirement: each one an action the reviewer explicitly sends. Reading a pull request in the browser SHALL never post, edit or delete a provider comment, reply, review or decision.

Review actions SHALL be offered on a loopback bind, which includes a server reached through Tailscale Serve, and SHALL be refused on a non-loopback bind (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability). Provider credential setters and clearers SHALL be absent on every bind. Network placement or trusted `Origin`/`Host` validation SHALL not enable them.

#### Scenario: No artifact mutation from the browser

- **WHEN** the user interacts with the web UI
- **THEN** OpenSpec artifact files and local git state are not modified through the web UI
- **AND** local review-progress and supported non-secret configuration operations remain available

#### Scenario: Pull-request reading cannot post a review

- **WHEN** the browser skin shows a pull request and its changed files
- **THEN** opening, refreshing or marking review progress sends no provider mutation
- **AND** a comment, reply, approval or request for changes is posted only by an action the reviewer explicitly sends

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

Notwithstanding *Command Transport Mirrors the Desktop Command Surface*, the web transport SHALL NOT expose any operation that opens files or URLs on the serving host: the desktop open operation is absent from the web dispatch surface, so no browser request can cause the server machine to launch an application.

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

### Requirement: Compressed Responses Except the Event Stream

The web server SHALL compress response bodies with an encoding the client advertises in `Accept-Encoding`, at least gzip and Brotli, and SHALL mark such responses as varying by `Accept-Encoding`. This covers the bundle's scripts, stylesheets and shell, and the results of the command endpoint. A client that advertises no supported encoding SHALL receive the uncompressed body. A body too small to gain from compression MAY be sent uncompressed. Compression SHALL NOT change any response's status, content type or decoded body, and SHALL NOT change the command endpoint's wire shape or error envelope (see *Command Transport Mirrors the Desktop Command Surface*).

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

## REMOVED Requirements

### Requirement: Command Transport Mirrors the In-Process Command Surface

**Reason**: Restated without the draft workflow, under a new name because its scenarios about drafts are dropped.

**Migration**: See *Command Transport Mirrors the Desktop Command Surface*.
