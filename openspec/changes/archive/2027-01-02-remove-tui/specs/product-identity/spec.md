## MODIFIED Requirements

### Requirement: Positioning Is Consistent Across Product Surfaces

Every surface that introduces SpecForge outside the running app SHALL describe it by its scope: SpecForge follows **OpenSpec** changes across your repositories and worktrees, from the proposal to the pull request. Those surfaces are:

- the README's headline and introduction;
- `bundle.shortDescription` and `bundle.longDescription` in `crates/specforge/tauri.conf.json`;
- the tagline and safety line in the macOS About panel's credits text (see the *About Panel States Product and Format* requirement in the `product-identity` capability);
- the `description` of the npm wrapper package built by `wrapperManifest` in `npm/packaging.mjs`;
- the first sentence and safety boundary of `context` in `openspec/config.yaml`, which every artifact-creation prompt receives.

None of them SHALL call SpecForge a "menu-bar viewer". They SHALL name the menu bar, system tray or status area only as a place the active-change count appears. None SHALL describe the whole product as read-only. Wherever these surfaces state the mutation boundary, they SHALL state it accurately and consistently: SpecForge never changes local work or git state; the desktop app and the browser skin post a pull-request review, and only after explicit confirmation; and SpecForge never merges.

The README SHALL also describe SpecForge's network access accurately: each network feature (the Claude and ChatGPT usage gauges, and GitHub and BitBucket pull-request tracking) is off by default, and none is described as the only one. It SHALL distinguish provider reads from the explicitly confirmed review writes of the desktop app and the browser skin. It SHALL state that the web server has no login of its own, so that any program on the serving machine and any login Tailscale Serve admits can review as the configured account, and SHALL not imply that a server published on a non-loopback address can perform those writes.

#### Scenario: Bundle descriptions and the About tagline carry the positioning

- **WHEN** `crates/specforge/tauri.conf.json` and the About panel's credits text are read
- **THEN** `bundle.shortDescription` SHALL read "SpecForge — follow OpenSpec changes from proposal to pull request, across your repositories"
- **AND** the credits tagline SHALL read "Follow OpenSpec changes from proposal to pull request, across your repositories."
- **AND** `bundle.longDescription` SHALL name the proposal and pull request and state the local-work, confirmed-review and never-merge boundary
- **AND** the About credits SHALL carry a concise line with the same boundary
- **AND** none SHALL contain "menu-bar viewer" or describe all of SpecForge as read-only

#### Scenario: README leads with the scope

- **WHEN** `README.md` is read
- **THEN** its bold headline SHALL read "Follow spec-driven work across all your repositories, from proposal to pull request."
- **AND** its introduction SHALL name the desktop app and local web server
- **AND** its Features list SHALL carry bullets for the Dashboard and for pull requests, including explicitly confirmed reviews from the desktop app and the browser skin
- **AND** it SHALL state that local work is never changed, review submission from the desktop app or the browser skin requires confirmation, and SpecForge never merges
- **AND** neither the headline nor the introduction SHALL call SpecForge a "menu-bar viewer" or say that it lives in the menu bar

#### Scenario: README states network access accurately

- **WHEN** the README's descriptions of the usage gauges, pull-request integrations and review actions are read
- **THEN** no feature SHALL be described as SpecForge's only network call
- **AND** the Claude gauge, the ChatGPT gauge, GitHub pull-request tracking and BitBucket pull-request tracking SHALL each be described as off by default
- **AND** provider review writes SHALL be attributed only to an explicitly confirmed action in the desktop app or the browser skin
- **AND** the web server's description SHALL state that a server published with `--bind` on a network address offers no review actions, and who can review through a loopback bind

#### Scenario: npm metadata and the agent context carry the positioning

- **WHEN** the manifest returned by `wrapperManifest` and the `context` in `openspec/config.yaml` are read
- **THEN** the manifest's `description` SHALL read "Run the SpecForge web server: follow OpenSpec changes from proposal to pull request, and review pull requests, in a browser."
- **AND** the manifest SHALL not describe the browser as read-only or imply that it can merge a pull request
- **AND** the first sentence of `context` SHALL describe SpecForge as following OpenSpec changes from proposal to pull request through a desktop app and a local web server without calling the whole product read-only
- **AND** the context SHALL state that local work is never changed, review writes come only from the desktop app or the browser skin after explicit confirmation, and SpecForge never merges

### Requirement: Command-Line Binaries Print the Notices

`specforge-serve` SHALL print the notices to standard output and exit successfully when run with `--licences`, without reading or writing any SpecForge configuration.

#### Scenario: Printing the notices

- **WHEN** the user runs `specforge-serve --licences`
- **THEN** the notices are printed and the process exits with status 0
- **AND** no server starts and no configuration is touched

#### Scenario: Reading only the start

- **WHEN** the output of `--licences` is piped to a program that stops reading early
- **THEN** the process exits without an error message
