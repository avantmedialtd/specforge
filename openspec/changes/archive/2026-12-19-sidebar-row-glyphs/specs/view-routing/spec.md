## MODIFIED Requirements

### Requirement: Addressable Viewing State

The application SHALL represent what the center pane is currently showing as an **Address**: a serializable value composed only of stable identifiers.

The Address SHALL be able to name:

- the home surface;
- the settings pane, together with which of its groups is shown (see the *Settings Are Organised Into Groups* requirement in the `settings-view` capability);
- the archive browser, optionally a specific archived change;
- the workspace file browser;
- one markdown file within a browse root;
- a change artifact: `proposal`, `design`, `tasks`, or a named capability spec;
- a pull request, by its provider, owner, repository and number (see the *Pull-Request Addresses* requirement).

The Address SHALL NOT carry resolved payloads, derived display labels, or any other value that can be re-derived from the registered workspace views or from the providers' pull-request snapshots; a pull request's Address carries no web URL, no title and no detail. Tree nodes that render nothing — a branch group, see the *Workspace Row Ordering by Branch* requirement in the `spec-browser` capability — SHALL NOT be addressable, so the set of addresses matches the set of states that actually render.

An Address names *what* is shown, never *where* or *how* it is shown. Whether a document is presented in the main window's detail pane or in a reader window SHALL NOT be part of its Address, in the same way that side-pane visibility is not (see the *Side-Pane Visibility Toggles* requirement in the `spec-browser` capability, and the *Reader Presentation Is Not Part of the Address* requirement in the `reader-window` capability). Likewise, whether a pull request is presented in the main window's center pane or in a pull-request window SHALL NOT be part of its Address: both presentations encode it to the same path, and the pull-request window's flag is carried outside that path (see the *Pull-Request Window* requirement in the `pull-request-viewer` capability). Which group of the settings pane is shown is part of the Address, and the width-dependent form of the group navigation is not.

#### Scenario: An address carries identifiers only

- **WHEN** the user selects an artifact and the application forms its Address
- **THEN** the Address contains only identifiers (workspace slug, change id, artifact kind, optional capability name)
- **AND** it contains no display label, no file contents, and no preloaded view payload

#### Scenario: A non-rendering node has no address

- **WHEN** the user clicks a change disclosure row or the Specs artifact node
- **THEN** the center pane's contents are unchanged
- **AND** no new Address is formed and no history entry is created

#### Scenario: A file selected in the browser has an address

- **WHEN** the user selects a markdown file in the workspace file browser
- **THEN** an Address naming that file within its browse root is formed

#### Scenario: Presentation is not addressed

- **WHEN** the same document is shown in the detail pane and in a reader window
- **THEN** both are named by the same Address

#### Scenario: A settings group has an address

- **WHEN** the user moves to the Integrations group of the settings pane
- **THEN** an Address naming the settings pane and its Integrations group is formed

#### Scenario: A pull request has an address

- **WHEN** the user opens GitHub pull request 42 of `acme/api` from its row in the workspace tree
- **THEN** an Address naming the provider GitHub, the owner `acme`, the repository `api` and the number 42 is formed
- **AND** it contains no web URL, no title and no detail of the pull request

#### Scenario: A pull request's presentation is not addressed

- **WHEN** the same pull request is shown in the center pane and in a pull-request window
- **THEN** both are named by the same Address
- **AND** in the served web UI both URLs carry the same path and differ only outside it

### Requirement: Navigation Reveal Is Transient

When an address resolves to an artifact of a change, the application SHALL reveal that change in the workspace tree: the change's row SHALL be shown selected and scrolled into view. Its top-level row (repository group or flat workspace) always shows its rows (see *Workspace Tree Hierarchy* in the `spec-browser` capability), so a reveal opens nothing. Which artifact and which instance the address names is shown by the change header in the detail pane (see *Artifact Tab Strip in the Change Header* and *Instance Switcher in the Change Header* in the `spec-browser` capability), not by the tree, which stops at the change row.

When an address resolves to a pull request that has a row in the workspace tree, the application SHALL reveal that row in the same way: the pull request's row SHALL be shown selected and scrolled into view (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability). The row SHALL be found by comparing references, ignoring ASCII case in the owner and the repository (see *Pull-Request Addresses*). A pull request with several rows SHALL reveal the first of them in the tree's order, and one with no row SHALL reveal nothing.

The reveal SHALL be a pure function of the resolved address, never independently tracked state. The tree holds no disclosure state (see *Workspace Tree Hierarchy* in the `spec-browser` capability), so a reveal has nothing it could write and SHALL perform no settings write.

#### Scenario: An artifact address reveals its change

- **WHEN** an address names an artifact of a change whose row is scrolled out of the sidebar's view
- **THEN** the change's row is scrolled into view
- **AND** the change's row is shown as selected
- **AND** the addressed artifact is the active tab in the change header

#### Scenario: Following a link performs no settings write

- **WHEN** the user follows an address that reveals a change's row
- **THEN** no settings write is performed as a result of the reveal

#### Scenario: A revealed row reverts after navigating away

- **WHEN** a row was revealed and the user then navigates to an address that reveals nothing beneath its top-level row
- **THEN** that top-level row still shows every row beneath it
- **AND** the row that was revealed is no longer shown selected

#### Scenario: A pull-request address reveals its row

- **WHEN** an address names a listed pull request whose row is scrolled out of the sidebar's view
- **THEN** the pull request's row is scrolled into view
- **AND** the pull request's row is shown as selected
- **AND** no settings write is performed as a result of the reveal

#### Scenario: A pull request without a row reveals nothing

- **WHEN** an address names a pull request the center pane shows from its cached detail after it left its provider's list
- **THEN** no tree row is shown as selected
- **AND** no top-level row is opened by the navigation

### Requirement: History Entry Discipline

Navigations that change what the center pane shows SHALL create a history entry, so that a back gesture returns to the previously shown view.

Interactions that do not change the addressed view SHALL NOT create a history entry — specifically tree keyboard focus traversal, scrolling, filter text, and loading more commits into the graph rail. Replacing an address with its canonical equivalent SHALL replace the current entry rather than adding one.

Moving between the groups of the settings pane SHALL replace the current entry rather than adding one. The groups are parts of one transient view, so a back gesture from any group closes the settings pane and returns to the view shown before it opened.

#### Scenario: Back returns to the previous view

- **WHEN** the user selects one artifact, then another, then issues a back gesture
- **THEN** the center pane renders the first artifact again

#### Scenario: Disclosure toggling creates no history

- **WHEN** the user clicks an other-repository row, which selects nothing
- **THEN** no history entry is created
- **AND** a subsequent back gesture returns to the view shown before that click

#### Scenario: Keyboard focus traversal creates no history

- **WHEN** the user moves the tree's keyboard focus across many rows without activating any of them
- **THEN** no history entry is created for the traversal

#### Scenario: Back closes the settings pane

- **WHEN** the user opens the settings pane from an artifact view and issues a back gesture
- **THEN** the settings pane closes
- **AND** the previously shown artifact is rendered again

#### Scenario: Moving between settings groups adds no history

- **WHEN** the user opens the settings pane from an artifact view, moves to two other groups in turn, and issues a back gesture
- **THEN** the settings pane closes
- **AND** the previously shown artifact is rendered again
