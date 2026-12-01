## MODIFIED Requirements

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
