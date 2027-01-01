# product-identity Specification

## Purpose

Defines the distinction between the SpecForge product brand and the OpenSpec spec format, and the rules that keep them from collapsing into one another in user-visible copy, identifiers, and code. User-facing surfaces identify the application as "SpecForge"; references to the OpenSpec format the application reads retain that name.

## Requirements

### Requirement: Product Brand Name

The application SHALL identify itself as "SpecForge" in every user-visible product surface, including the OS application name, main window title, system tray menu items, system tray tooltip, bundle descriptions, and the HTML document title of the embedded frontend.

#### Scenario: macOS application name

- **WHEN** the application is installed on macOS
- **THEN** the macOS Finder, Dock, and About dialog display the application name as "SpecForge"

#### Scenario: Main window title

- **WHEN** the main application window is open
- **THEN** the window's title bar reads "SpecForge"

#### Scenario: Tray menu entries

- **WHEN** the user opens the system tray menu
- **THEN** the menu contains an entry labelled "Show SpecForge" that brings the main window forward
- **AND** the menu contains an entry labelled "Quit SpecForge" that exits the application

#### Scenario: Tray tooltip

- **WHEN** the user hovers over the tray icon and no per-workspace tooltip has been set
- **THEN** the tooltip text reads "SpecForge"

### Requirement: OpenSpec Format References Preserved

The application SHALL retain the "OpenSpec" name in every string, identifier, path segment, and error message that refers to the **OpenSpec spec format** as opposed to the SpecForge product. This includes:
- filesystem path segments (`openspec/`, `openspec/changes/`, `openspec/changes/archive/`);
- workspace validation errors;
- file-dialog prompts asking the user to select an OpenSpec workspace or git repository folder;
- any settings copy describing the format the application reads.

Where copy names the two accepted kinds of registration together, it SHALL call them an "OpenSpec workspace" and a "git repository". It SHALL NOT call either a "SpecForge workspace" or a "SpecForge project".

#### Scenario: Workspace folder selection dialog

- **WHEN** the user opens the workspace folder picker from settings
- **THEN** the dialog title refers to selecting an OpenSpec workspace or git repository folder

#### Scenario: Invalid workspace rejection

- **WHEN** the user selects a folder that does not contain an `openspec/` subdirectory and does not lie inside a git working tree
- **THEN** the application emits an error identifying the folder as neither an OpenSpec workspace nor a git repository
- **AND** the error message uses the term "OpenSpec" to describe the required format

#### Scenario: Filesystem layout references

- **WHEN** the application reads or watches workspace contents
- **THEN** it joins paths using the literal segments `openspec`, `changes`, and `archive` as defined by the OpenSpec format

### Requirement: Application Bundle Identifier

The Tauri bundle identifier SHALL be `com.avantmedia.specforge`. The application SHALL NOT ship with the legacy identifier `com.avantmedia.openspec-tray` in any built artefact.

#### Scenario: Bundle identifier in built application

- **WHEN** the application is built for any target platform
- **THEN** the produced bundle declares its identifier as `com.avantmedia.specforge`

### Requirement: Application Crate and Package Names

The Tauri application crate SHALL be named `specforge` and live at `crates/specforge/`. Its library target SHALL be named `specforge_lib`. The frontend npm package declared in the root `package.json` SHALL be named `specforge`; that package is private and is never published to a registry. The headless OpenSpec-format parser crate `openspec-core` SHALL retain its current name and location.

Packages published to the public npm registry SHALL use the `@avantmedia` scope, with the wrapper package named `@avantmedia/specforge` and each platform package named `@avantmedia/specforge-<platform>`. The scope is required rather than stylistic: the unscoped name `specforge` on the public registry belongs to an unrelated project, so the scope is what preserves the product name as the published identity. A published package SHALL NOT be named `specforge` unscoped.

#### Scenario: Cargo workspace membership

- **WHEN** the Cargo workspace is resolved
- **THEN** it contains a member at `crates/specforge` whose package name is `specforge`
- **AND** it contains a member at `crates/openspec-core` whose package name is `openspec-core`

#### Scenario: Application library symbol

- **WHEN** the Tauri entry point invokes the application library
- **THEN** it calls into a crate named `specforge_lib`

#### Scenario: Frontend package name

- **WHEN** `package.json` is read by tooling
- **THEN** its `name` field is `specforge`
- **AND** it is marked private, so it is never published

#### Scenario: Published packages are scoped

- **WHEN** a package is published to the public npm registry for a release
- **THEN** its name begins with the `@avantmedia/` scope

#### Scenario: Published wrapper preserves the product name

- **WHEN** the published wrapper package is named
- **THEN** it is `@avantmedia/specforge`, carrying the product name inside the scope rather than a renamed variant

### Requirement: Canonical Application Icon Source

The repository SHALL maintain a single canonical raster source for the application bundle icon at `crates/specforge/icons/app-icon.png`, authored as a 1024×1024 PNG. All derived bundle icons in the same directory — the `bundle.icon` PNG set (`32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png`), the platform-bundle binaries (`icon.icns`, `icon.ico`), the iOS Asset Catalog (`ios/AppIcon-*.png`), the Android adaptive icons (`android/mipmap-*/ic_launcher{,_round,_foreground}.png` and the `values/` / `mipmap-anydpi-v26/` XML), and the Windows Store assets (`Square*Logo.png`, `StoreLogo.png`) — SHALL be mechanically derivable from this source by running `bun tauri icon crates/specforge/icons/app-icon.png --ios-color "#1a1a1a"` from the repository root. The source MAY be an opaque, pre-composed tile: the forge illustration ships its own framed background, so unlike the prior transparent-mark source it does not require a per-platform background composite. Where the source is fully opaque the `--ios-color "#1a1a1a"` argument is a harmless no-op retained for command stability.

The same canonical source SHALL additionally yield the **web icon raster set** consumed by the served browser bundle — the Apple touch icon and the manifest icons, including the maskable variant, committed under `public/` — see the *Served Document Declares an Icon Set* requirement in the `web-app-install` capability. That set is NOT produced by `bun tauri icon`, which emits no web sizes and knows nothing of the manifest; it SHALL instead be regenerable by its own documented repository script. Running either generator SHALL leave the canonical source unchanged and SHALL NOT overwrite the other generator's outputs.

Three icon files in the repository are **authored, not derived**, and no regeneration run SHALL overwrite them: the two tray glyph SVGs (`crates/specforge/icons/tray-icon.svg`, `crates/specforge/icons/tray-specs.svg`), independently authored as black-only templates per the `tray-indicator` capability, and the web glyph (`public/favicon.svg`), independently authored for the sizes at which the illustration is not legible per the *Small Sizes Use an Authored Glyph, Not the Illustration* requirement in the `web-app-install` capability.

#### Scenario: Source file present at canonical path

- **WHEN** the repository is checked out at any commit on the default branch
- **THEN** `crates/specforge/icons/app-icon.png` exists
- **AND** the file is a 1024×1024 PNG

#### Scenario: Derivatives regenerable from source

- **WHEN** a developer runs `bun tauri icon crates/specforge/icons/app-icon.png --ios-color "#1a1a1a"` from the repository root
- **THEN** the command overwrites the derived icon files under `crates/specforge/icons/` with newly rasterized content from the source
- **AND** the source `crates/specforge/icons/app-icon.png` is left unchanged
- **AND** the tray vector sources `crates/specforge/icons/tray-icon.svg` and `crates/specforge/icons/tray-specs.svg` are left unchanged

#### Scenario: Web icon set regenerable from the same source

- **WHEN** a developer runs the repository's web icon generation script
- **THEN** the web icon raster set under `public/` is rewritten from `crates/specforge/icons/app-icon.png`
- **AND** the source `crates/specforge/icons/app-icon.png` is left unchanged
- **AND** no file under `crates/specforge/icons/` is modified

#### Scenario: Authored icon sources survive every regeneration

- **WHEN** either the bundle icon command or the web icon generation script is run
- **THEN** `crates/specforge/icons/tray-icon.svg`, `crates/specforge/icons/tray-specs.svg`, and `public/favicon.svg` are all left unchanged

#### Scenario: Bundle references derivatives, not the source

- **WHEN** `crates/specforge/tauri.conf.json` is loaded by the Tauri CLI at build time
- **THEN** the `bundle.icon` array references the derived files (at least `icons/32x32.png`, `icons/128x128.png`, `icons/128x128@2x.png`, `icons/icon.icns`, and `icons/icon.ico`)
- **AND** the raw `icons/app-icon.png` source does NOT appear in the `bundle.icon` array

#### Scenario: Opaque source yields opaque iOS variants

- **WHEN** the derived iOS Asset Catalog (`ios/AppIcon-*.png`) is inspected
- **THEN** no iOS variant exposes alpha transparency (iOS rejects transparent app icons)
- **AND** because the source is an opaque tile, the iOS variants present the framed forge mark directly

### Requirement: macOS Icon Tile

The macOS bundle icon (`crates/specforge/icons/icon.icns`) and the bundle window-icon PNGs at the root of the `icons/` directory (`32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png`) SHALL present the forge illustration as a **full-bleed opaque square** that fills the icon canvas edge-to-edge — no rounded corners, no transparent margin, and no separate `#1a1a1a` tile. Because the canonical source is itself an opaque square, the macOS renditions are direct rasterizations of `app-icon.png`: `icon.icns` is packed via `iconutil` from the ten canonical macOS sizes and the bundle PNG set is re-rendered at the corresponding sizes, all from the square source. The Windows `.ico`, the iOS Asset Catalog, the Android adaptive icons, and the Windows Store assets likewise derive full-bleed from the same square source and rely on their own platform masking or backgrounds.

#### Scenario: macOS icon is a full-bleed opaque square

- **WHEN** the macOS `.icns` is decoded at the 512×512 rendition
- **THEN** it is opaque edge-to-edge with square (un-rounded) corners (corner alpha = 255)
- **AND** there is no transparent margin and no flat `#1a1a1a` tile

#### Scenario: Bundle PNGs are square rasterizations of the source

- **WHEN** any of `32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`, or `icon.png` is decoded
- **THEN** the rendition is a full-bleed square rasterization of `app-icon.png` at that size
- **AND** its corners are opaque (no rounding)

#### Scenario: Mark remains recognizable at small sizes

- **WHEN** the bundle icon is rendered at 32×32
- **THEN** the forge mark is recognizable as a dark anvil-and-hammer icon
- **AND** a dedicated simplified `32x32.png` MAY be shipped if the full illustration does not survive downscaling (this change ships the full illustration at all sizes — no simplified variant)

### Requirement: About Panel States Product and Format

The macOS About panel SHALL be a governed brand surface. It SHALL identify the application as "SpecForge", display the application version and copyright, and its credits text SHALL name the **OpenSpec** format the application reads — keeping both names in their correct senses per the brand-vs-format distinction (SpecForge is the product; OpenSpec is the format). The tagline line carried in the credits text SHALL be consistent with the bundle short description rather than introducing a divergent product description.

#### Scenario: About panel identifies the product as SpecForge

- **WHEN** the user opens the macOS About panel
- **THEN** the panel displays the product name as "SpecForge"
- **AND** it displays the application version and the copyright line

#### Scenario: About panel names the OpenSpec format

- **WHEN** the About panel's credits text is shown
- **THEN** it contains a tagline that refers to the **OpenSpec** format the application reads
- **AND** it uses "OpenSpec" in its format sense, not as a product name

#### Scenario: Tagline consistent with the bundle description

- **WHEN** the tagline line in the About panel's credits text and the bundle short description are compared
- **THEN** they describe the product consistently (the tagline does not introduce a divergent product description)

### Requirement: Positioning Is Consistent Across Product Surfaces

Every surface that introduces SpecForge outside the running app SHALL describe it by its scope: SpecForge follows **OpenSpec** changes across your repositories and worktrees, from the proposal to the pull request. Those surfaces are:

- the README's headline and introduction;
- `bundle.shortDescription` and `bundle.longDescription` in `crates/specforge/tauri.conf.json`;
- the tagline and safety line in the macOS About panel's credits text (see the *About Panel States Product and Format* requirement in the `product-identity` capability);
- the `description` of the npm wrapper package built by `wrapperManifest` in `npm/packaging.mjs`;
- the first sentence and safety boundary of `context` in `openspec/config.yaml`, which every artifact-creation prompt receives.

None of them SHALL call SpecForge a "menu-bar viewer". They SHALL name the menu bar, system tray or status area only as a place the active-change count appears. None SHALL describe the whole product as read-only. Wherever these surfaces state the mutation boundary, they SHALL state it accurately and consistently: SpecForge never changes local work or git state; the desktop app and the browser skin post a pull-request review, and only after explicit confirmation; the terminal does not post reviews; and SpecForge never merges.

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
- **AND** its introduction SHALL name the desktop app, terminal UI and local web server
- **AND** its Features list SHALL carry bullets for the Dashboard and for pull requests, including explicitly confirmed reviews from the desktop app and the browser skin
- **AND** it SHALL state that local work is never changed, the terminal does not post reviews, review submission from the desktop app or the browser skin requires confirmation, and SpecForge never merges
- **AND** neither the headline nor the introduction SHALL call SpecForge a "menu-bar viewer" or say that it lives in the menu bar

#### Scenario: README states network access accurately

- **WHEN** the README's descriptions of the usage gauges, pull-request integrations, review actions and terminal Settings screen are read
- **THEN** no feature SHALL be described as SpecForge's only network call
- **AND** the Claude gauge, the ChatGPT gauge, GitHub pull-request tracking and BitBucket pull-request tracking SHALL each be described as off by default
- **AND** the terminal Settings screen SHALL be described as toggling both quota gauges and pull-request tracking for both providers, not as submitting reviews
- **AND** provider review writes SHALL be attributed only to an explicitly confirmed action in the desktop app or the browser skin
- **AND** the web server's description SHALL state that a server published with `--bind` on a network address offers no review actions, and who can review through a loopback bind

#### Scenario: npm metadata and the agent context carry the positioning

- **WHEN** the manifest returned by `wrapperManifest` and the `context` in `openspec/config.yaml` are read
- **THEN** the manifest's `description` SHALL read "Run the SpecForge web server: follow OpenSpec changes from proposal to pull request, and review pull requests, in a browser."
- **AND** the manifest SHALL not describe the browser as read-only or imply that it can merge a pull request
- **AND** the first sentence of `context` SHALL describe SpecForge as following OpenSpec changes from proposal to pull request through a desktop app, terminal UI and local web server without calling the whole product read-only
- **AND** the context SHALL state that local work is never changed, review writes come only from the desktop app or the browser skin after explicit confirmation, the terminal posts none, and SpecForge never merges

### Requirement: Third-Party Notices Ship With Every Download

Every SpecForge download SHALL contain the licence notices of the third-party software compiled into it: each Rust crate and npm package it ships, and code that arrives inside another package or the toolchain. For each, the notices SHALL give its name, its licence, a link to its source and the licence text. They MAY name software that a particular download does not contain, and SHALL say so.

#### Scenario: Finding the notice of a package

- **WHEN** the user reads the notices of any download
- **THEN** they find each package compiled into it, with its licence, a link to its source and the licence text

#### Scenario: Reading them in a graphical frontend

- **WHEN** the user opens Settings in the desktop app or the browser skin
- **THEN** the notices are available there (see the *The About Group Shows the Licences* requirement in the `settings-view` capability)

### Requirement: Command-Line Binaries Print the Notices

`specforge-serve` and `specforge-tui` SHALL print the notices to standard output and exit successfully when run with `--licences`, without reading or writing any SpecForge configuration.

#### Scenario: Printing the notices

- **WHEN** the user runs `specforge-serve --licences` or `specforge-tui --licences`
- **THEN** the notices are printed and the process exits with status 0
- **AND** no server starts, no terminal interface opens and no configuration is touched

#### Scenario: Reading only the start

- **WHEN** the output of `--licences` is piped to a program that stops reading early
- **THEN** the process exits without an error message

### Requirement: Third-Party Notices Match the Dependencies

Continuous integration SHALL fail when the committed notices differ from what the locked dependencies call for. It SHALL also fail when a shipped package has a licence that has not been accepted, publishes no licence text and has none supplied, contains native code whose origin has not been recorded, or contains a copy of an npm package that has not been listed.

#### Scenario: A dependency is updated without its notices

- **WHEN** a pull request changes a shipped dependency's version and not the notices
- **THEN** the check fails and names the command that updates them

#### Scenario: A new licence arrives

- **WHEN** a pull request adds a dependency under a licence that has not been accepted
- **THEN** the check fails and names the package and its licence

#### Scenario: A package carries a copy of another

- **WHEN** an npm package that ships contains a copy of a package the notices do not list
- **THEN** the check fails and names the copied package
