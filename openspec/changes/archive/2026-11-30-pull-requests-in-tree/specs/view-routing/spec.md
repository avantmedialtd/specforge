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

The Address SHALL NOT carry resolved payloads, derived display labels, or any other value that can be re-derived from the registered workspace views or from the providers' pull-request snapshots; a pull request's Address carries no web URL, no title and no detail. Tree nodes that render nothing — a top-level row's disclosure state, see the *Workspace Tree Hierarchy* requirement in the `spec-browser` capability — SHALL NOT be addressable, so the set of addresses matches the set of states that actually render.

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

When an address resolves to an artifact of a change, the application SHALL reveal that change in the workspace tree: the change's top-level row (repository group or flat workspace) SHALL be shown open and the change's row SHALL be shown selected. Which artifact and which instance the address names is shown by the change header in the detail pane (see *Artifact Tab Strip in the Change Header* and *Instance Switcher in the Change Header* in the `spec-browser` capability), not by the tree, which stops at the change row.

When an address resolves to a pull request that has a row in the workspace tree, the application SHALL reveal that row in the same way: its top-level row, a repository group or an other-repository row, SHALL be shown open, and the pull request's row SHALL be shown selected (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability). The row SHALL be found by comparing references, ignoring ASCII case in the owner and the repository (see *Pull-Request Addresses*). A pull request with several rows SHALL reveal the first of them in the tree's order, and one with no row SHALL reveal nothing.

The reveal SHALL be a pure function of the resolved address, never independently tracked state. A top-level row opened by a reveal SHALL return to the disclosure state it had once the user navigates to an address that reveals no row beneath it. The tree persists no disclosure state across sessions (see *Workspace Tree Hierarchy* in the `spec-browser` capability), so a reveal has nothing it could write and SHALL perform no settings write.

#### Scenario: An artifact address reveals its change

- **WHEN** an address names an artifact of a change whose top-level row is currently closed
- **THEN** that row is shown open so the change's row is visible
- **AND** the change's row is shown as selected
- **AND** the addressed artifact is the active tab in the change header

#### Scenario: Following a link performs no settings write

- **WHEN** the user follows an address that opens a top-level row they had closed
- **THEN** no settings write is performed as a result of the reveal

#### Scenario: A revealed row reverts after navigating away

- **WHEN** a top-level row was opened by a reveal and the user then navigates to an address that reveals nothing beneath it
- **THEN** that row renders in the disclosure state it had before the reveal

#### Scenario: A pull-request address reveals its row

- **WHEN** an address names a listed pull request whose row sits beneath a top-level row that is currently closed
- **THEN** that top-level row is shown open so the pull request's row is visible
- **AND** the pull request's row is shown as selected
- **AND** no settings write is performed as a result of the reveal

#### Scenario: A pull request without a row reveals nothing

- **WHEN** an address names a pull request the center pane shows from its cached detail after it left its provider's list
- **THEN** no tree row is shown as selected
- **AND** no top-level row is opened by the navigation

### Requirement: Pull-Request Addresses

An Address SHALL be able to name one pull request by its **provider**, its **owner** (a GitHub owner, or a BitBucket workspace), its **repository** and its **number**, so that a pull request its provider lists is linkable, restorable on load, and reachable with Back and Forward. Its URL grammar SHALL be:

- `/pr/github/<owner>/<repo>/<number>` — a GitHub pull request
- `/pr/bitbucket/<workspace>/<repo>/<id>` — a BitBucket pull request

`pr` SHALL be a top-level word of the codec's closed vocabulary, beside `settings`, `archive`, `w` and `r`, and `github` and `bitbucket` SHALL be the only words accepted beneath it. The codec therefore continues to decide the whole grammar with no provider, snapshot or registry data, as the *Address and URL Round-Trip Through a Pure Codec* requirement demands. The owner and the repository SHALL each be percent-encoded as one segment, as every identifier is; both providers' names use only characters that need no escaping in a path segment, so the path stays readable. The number SHALL be a positive decimal integer written without a sign or leading zeros, and no larger than the codec represents exactly, so each pull request's number has exactly one spelling. Any other shape beneath `pr` — another provider word, a missing or an extra segment, or a number written any other way — SHALL decode to an unresolvable outcome, never to a partial Address. Encoding a pull-request Address and decoding the result SHALL yield an equal Address.

**The reference.** The provider, owner, repository and number that a pull-request Address names SHALL be the pull request's **reference**. Two references $$a$$ and $$b$$ SHALL be equal exactly when

$$a \equiv b \iff \text{provider}_a = \text{provider}_b \;\wedge\; \text{number}_a = \text{number}_b \;\wedge\; \operatorname{lower}(\text{owner}_a) = \operatorname{lower}(\text{owner}_b) \;\wedge\; \operatorname{lower}(\text{repo}_a) = \operatorname{lower}(\text{repo}_b)$$

where $$\operatorname{lower}$$ maps the ASCII letters `A`–`Z` to `a`–`z` and leaves every other character unchanged, so owners and repositories compare ignoring ASCII case. A pull-request Address SHALL carry its reference and nothing else: no web URL, no host, no title, no detail, and nothing chosen inside the view, such as the selected file or the diff layout.

**Resolution.** A pull-request Address SHALL be resolved by a pure lookup against two inputs, as the resolving view last read them: the providers' pull-request snapshots, and each provider's enabled flag. The main window resolves it for its center pane, and the pull-request window resolves its own address with the same lookup (see the *Pull-Request Window* requirement in the `pull-request-viewer` capability). Each SHALL read the flags through `get_github_config` and `get_bitbucket_config` when it mounts, and SHALL keep them current through the `pull-request-provider-changed` notice, carrying the provider and its enabled flag, that the service raises whenever a provider's enabled flag is set. That notice reaches every window and every browser tab of one service, so switching a provider off or on anywhere re-resolves every pull-request address any of them shows, without a reload.

Resolution SHALL reach the first of these outcomes, in this order, whose condition holds for the Address's provider:

| Outcome | Condition | The center pane shows |
|---|---|---|
| **pending** | the provider's enabled flag or its snapshot has not been read yet, or the provider is enabled and its snapshot still reads `disabled` because its first poll is running | "Loading…", never the home surface |
| **provider off** | the provider's configuration says it is not enabled | a notice naming the provider, with a way to reach the settings view's Integrations group |
| **unavailable** | the provider's list is unauthenticated or unavailable | a notice saying which, pointing to Settings when the list is unauthenticated |
| **listed** | the provider's list, fresh or stale, holds a row whose reference equals the Address's and whose web URL is not empty | the pull request |
| **not listed** | otherwise | the pull request's cached detail, marked "no longer listed", when the service still holds one; otherwise a notice that the pull request is not in the provider's list |

For GitHub, the provider's list means both lists of its snapshot, authored and review-requested.

A provider's snapshot reads `disabled` from startup until its first poll completes, so pending and provider off SHALL be told apart by the provider's enabled flag, never by its snapshot's status: an enabled provider whose snapshot still reads `disabled` is pending. Pending SHALL cover only a flag or snapshot not yet read and a first poll that is running. A provider re-enabled while its poller waits out a backoff deadline publishes an unavailable snapshot at once (see the *GitHub Polling With Caching and Backoff* requirement in the `github-pull-requests` capability and the *Polling With Caching and Backoff* requirement in the `bitbucket-pull-requests` capability), so its addresses SHALL resolve as unavailable, never as pending for as long as the deadline holds.

A row whose web URL is empty, such as a GitHub row whose link is foreign (see the *GitHub Row Signals* requirement in the `github-pull-requests` capability), SHALL never resolve an Address, so a pull request that cannot be opened from its row cannot be opened through a hand-made address either. Resolution itself SHALL build no URL from an Address and SHALL send no request to either provider, so a pull request that no list holds is never fetched; only a listed pull request's detail is ever requested from its provider (see the *Detail Reads Are Scoped to the Snapshot* requirement in the `pull-request-viewer` capability). Resolution SHALL never be ambiguous: a pull-request Address never presents candidates to choose between (see the *Shortest Unambiguous Address* requirement).

**Canonical spelling.** When the owner or the repository of a pull-request Address differs from the matched row's only in ASCII case, the Address SHALL be replaced in place with the row's spelling, replacing the current history entry rather than adding one (see the *History Entry Discipline* requirement). Every launch of a listed pull request — a click on its row in the workspace tree or on a header chip, a click with the platform's new-window modifier (Cmd on macOS, Ctrl elsewhere), and the view's "Open in its own window" control — SHALL encode its Address with the matched row's spelling, so one pull request has one address, and one pull-request window, however a link spelled it. For a pull request the view shows from its cached detail after it left its provider's list, the view's "Open in its own window" control SHALL encode its Address with the spelling of the row that detail was read through (see the *Pull-Request Window* requirement in the `pull-request-viewer` capability).

**History.** Opening a pull request in the center pane, from its row in the workspace tree, a header chip or a link, SHALL add a history entry, as opening an artifact does. Opening one in its own window SHALL add no history entry and SHALL leave the launching view as it was. Nothing that only changes what the pull-request view shows SHALL add a history entry: not switching between its files, not switching the diff layout, not marking files viewed, and not refreshing. A control in the center-pane view that leaves the pull request, such as its linked change's name (see the *Linked Change in the Pull-Request View* requirement in the `pull-request-viewer` capability) or a pointer to the settings view, SHALL navigate as any navigation does and add a history entry, so a back gesture returns to the pull request. Back and Forward SHALL resolve a pull-request Address again against the flags and snapshots as they then are, and a reload SHALL resolve it cold (see the *Cold-Load Address Resolution* requirement).

#### Scenario: A pull-request address round-trips

- **WHEN** the Address of GitHub pull request 42 in `acme/api` and the Address of BitBucket pull request 7 in the workspace `acme` and the repository `api` are encoded
- **THEN** the paths are `/pr/github/acme/api/42` and `/pr/bitbucket/acme/api/7`
- **AND** decoding each path yields an Address equal to the original

#### Scenario: A name needing escapes survives

- **WHEN** the Address of GitHub pull request 3 in the owner `acme` and the repository `a b` is encoded
- **THEN** the repository's segment is `a%20b`
- **AND** decoding the path recovers the repository `a b` unchanged

#### Scenario: The codec decodes a pull-request address with no data

- **WHEN** `/pr/github/acme/api/42` is decoded with no provider snapshot, no enabled flag and no registered workspace available
- **THEN** decoding yields the provider GitHub, the owner `acme`, the repository `api` and the number 42
- **AND** no command is dispatched to the backend

#### Scenario: A malformed pull-request path does not open a view

- **WHEN** `/pr/gitlab/acme/api/42`, `/pr/github/acme/api`, `/pr/github/acme/api/42/files`, `/pr/github/acme/api/forty-two`, `/pr/github/acme/api/042`, `/pr/github/acme/api/+42` or `/pr/github/acme/api/99999999999999999999` is decoded
- **THEN** each result is an unresolvable outcome, not a partial Address
- **AND** no pull-request view is rendered from it

#### Scenario: References compare names ignoring case

- **WHEN** GitHub is enabled, its snapshot lists pull request 42 of `Acme/API` with a web URL, and the address `/pr/github/acme/api/42` is resolved
- **THEN** the outcome is listed, matched to that row
- **AND** the address `/pr/bitbucket/acme/api/42` is not matched to that row, because the providers differ

#### Scenario: A case variant takes the row's spelling

- **WHEN** the served web UI is loaded at `/pr/github/acme/api/42` and the matched GitHub row spells the repository `Acme/API`
- **THEN** the browser's location becomes `/pr/github/Acme/API/42`
- **AND** the current history entry is replaced rather than a new one added

#### Scenario: Pending is told from provider off by the flag

- **WHEN** a GitHub pull-request address is resolved after GitHub's configuration and snapshot have both been read, and the snapshot still reads `disabled`
- **THEN** the outcome is pending if GitHub's configuration says it is enabled
- **AND** the outcome is provider off if it says it is not enabled

#### Scenario: A provider waiting out a deadline resolves as unavailable

- **WHEN** BitBucket is re-enabled while its backoff deadline still holds, and the center pane shows the address of one of its pull requests
- **THEN** the address resolves as unavailable at once
- **AND** "Loading…" is not shown while the deadline holds

#### Scenario: A stale list still resolves

- **WHEN** GitHub is enabled and its snapshot is stale but still holds the addressed pull request's row with its web URL
- **THEN** the outcome is listed

#### Scenario: A row without a URL never resolves

- **WHEN** GitHub is enabled and its snapshot holds a row whose reference equals the address's but whose web URL is empty, because its link is foreign
- **THEN** the outcome is not listed
- **AND** no request is sent to GitHub for that pull request

#### Scenario: A pull-request address is never ambiguous

- **WHEN** a pull-request address is resolved under any combination of its provider's enabled flag and snapshot state
- **THEN** exactly one of pending, provider off, unavailable, listed and not listed is reached
- **AND** no candidates are presented for the user to choose between

#### Scenario: Switching the provider off re-resolves a shown address

- **WHEN** a GitHub pull request is shown in the center pane and GitHub is switched off from another window or browser tab of the same service
- **THEN** the center pane replaces the pull request with the provider-off notice
- **AND** no reload or navigation is needed

#### Scenario: Opening a pull request adds a history entry

- **WHEN** the user clicks a pull-request row while an artifact is shown, and then issues a back gesture
- **THEN** the center pane first shows the pull request at its address
- **AND** the back gesture renders the artifact again

#### Scenario: Opening a pull request in its own window adds no history

- **WHEN** the user Cmd-clicks a pull-request row on macOS, or Ctrl-clicks one elsewhere, while an artifact is shown
- **THEN** no history entry is added
- **AND** the center pane still shows the artifact

#### Scenario: Changing what the view shows adds no history

- **WHEN** the user, with a pull request shown in the center pane, switches between its files, switches the diff layout, marks a file viewed, refreshes, and then issues a back gesture
- **THEN** none of those interactions created a history entry
- **AND** the back gesture renders the view shown before the pull request was opened

#### Scenario: Leaving the pull request from its view adds history

- **WHEN** the user, with a pull request shown in the center pane, activates the name of its linked change in the view's header, and then issues a back gesture
- **THEN** the center pane first shows that change's default artifact
- **AND** the back gesture shows the pull request again, at its address

#### Scenario: Back resolves a pull-request address again

- **WHEN** the user opens a pull request, then opens an artifact, and the pull request's provider is switched off from another browser tab before the user issues a back gesture
- **THEN** the back gesture shows the provider-off notice at the pull request's address
- **AND** it does not show the pull request as it was last rendered

#### Scenario: A reload resolves the address cold

- **WHEN** the served web UI shows a pull request and the page is reloaded
- **THEN** the browser's location keeps the pull request's address
- **AND** the address is resolved again from pending, showing "Loading…" rather than the home surface until its outcome is reached
