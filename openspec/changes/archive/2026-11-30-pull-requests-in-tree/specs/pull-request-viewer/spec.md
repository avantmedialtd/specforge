## MODIFIED Requirements

### Requirement: Pull-Request View

The **pull-request view** SHALL render one pull request from the detail the application service reads for it (see *Detail Reads Are Scoped to the Snapshot*), and SHALL render its read content the same way in two presentations, in the desktop application and in the browser skin alike:

- **the center pane** of the main window, at the pull request's address (see the *Pull-Request Addresses* requirement in the `view-routing` capability), which is where a pull request opens by default, as an artifact does;
- **the pull-request window**, which detaches it (see *Pull-Request Window*).

**Content.** The view SHALL show:

- **a header** naming the pull request by its number, title and repository, with its head and base branch names, and carrying the signals its row shows in the workspace tree (see the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability and the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability), expressed as readable actionable summaries under the *Actionable PR Status* requirement in the `pr-review-workspace` capability;
- **the description**, rendered as untrusted content (see *Pull-Request Content Is Untrusted*), in Overview;
- **the conversation**, in Overview below the checks: the pull request's own comments and every submitted review summary that has a body, as one list in submission order. A review without a body SHALL add no entry. A comment or review that GitHub reports as minimised SHALL render collapsed behind GitHub's stated reason;
- **the checks**, in Overview, each listed by its name and its state, with a link out to its page when its provider gives one. On either host a check SHALL offer a link only for an absolute `http` or `https` URL with a host; a check whose URL is anything else SHALL show no link. The link SHALL open as a link in pull-request content does (see *Desktop Link Opener*): in the desktop application only through `open_pull_request_link`, and in the browser skin in a new opener-isolated tab;
- **the changed files**, in Files (see *Changed Files in the Pull-Request View*).

The working views, counts and resumption SHALL follow the *PR Working Views and Resumption* requirement in the `pr-review-workspace` capability. A detail the service reports as no longer listed SHALL be shown marked "no longer listed". The view SHALL offer a manual refresh, which asks for a read under the freshness rule of *Detail Reads Are Scoped to the Snapshot*.

**The provider's page.** The header SHALL carry an "Open on GitHub" or "Open on BitBucket" control, naming the pull request's provider, that opens the pull request's web page outside SpecForge:

- in the desktop application, through `open_pull_request` while the pull request is listed, and once it is no longer listed, through `open_pull_request_link` with the pull request's own URL from its cached detail (see *Desktop Link Opener*);
- in the browser skin, as a link that opens the pull request's URL in a new opener-isolated tab.

**The pop-out control.** In the center pane only, the header SHALL also carry the shared "Open in its own window" control. Activating it SHALL open the pull-request window exactly as the new-window gesture does (see *Opening a Pull Request Like a Document*), and SHALL leave the center pane's contents, reading position, selection and history unchanged. The pull-request window SHALL carry the provider control and no pop-out control, since its pull request is already detached. On a device that reports no hover capability both controls SHALL be visible at rest, and on a device whose primary pointer is coarse the pop-out control SHALL keep the enlarged hit area the shared control presents (see the *Essential Controls Are Discoverable Without Hover* and *Interactive Targets Meet a Minimum Size on Coarse Pointers* requirements in the `touch-input` capability).

**Clearance.** In the native desktop main window on macOS, the header SHALL keep its controls clear of the titlebar drag region at every scroll position, leaving the region itself draggable, as the change header does (see the *Change Identity Header in the Detail Pane* requirement in the `spec-browser` capability). The pull-request window has a native titlebar and SHALL take no such inset, and neither SHALL the served web UI.

**Review actions.** In the native desktop application, both presentations SHALL offer the same draft and explicitly confirmed review controls when current capabilities allow them, and the view in the browser skin SHALL offer them too (see the *Pull-Request Reviews in the Desktop App and the Browser Skin* requirement in the `pull-request-actions` capability). A persistent Finish review control SHALL open the review sheet holding pending drafts, summary, decision and Submit, as specified by the *Persistent Finish-Review Sheet* requirement in the `pr-review-workspace` capability, rather than placing the composer above changed files. In the browser skin of a server that refuses review actions (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability), the view SHALL say that the review state could not be read, with the server's reason, and SHALL offer no draft control. No presentation SHALL offer a merge, decline, close, thread-resolution or thread-reopening control. Marking a file or hunk viewed SHALL remain local to this machine (see *Review Progress*).

#### Scenario: One view in both presentations

- **WHEN** the same pull request is shown in the center pane and in its pull-request window
- **THEN** both offer its header, description, conversation, checks and changed files in the same working views, from the same detail

#### Scenario: The header carries the row's signals

- **WHEN** a GitHub pull request's row in the workspace tree shows failing checks and a conflict marker
- **THEN** the view's header conveys the same failing-check and conflict signals with readable actionable status

#### Scenario: The conversation follows submission order

- **WHEN** a pull request has a comment posted at 10:00, a review submitted at 10:05 with the body "Looks close", and a comment posted at 10:10
- **THEN** the conversation in Overview lists the first comment, the review summary and the second comment, in that order

#### Scenario: A review without a body adds nothing to the conversation

- **WHEN** a reviewer approves the pull request without writing a body
- **THEN** no entry for that review appears in the conversation

#### Scenario: A minimised comment stays collapsed

- **WHEN** a comment in the conversation is minimised on GitHub with the reason "outdated"
- **THEN** it renders collapsed, showing that reason in place of its body

#### Scenario: Checks link out

- **WHEN** a pull request has a check named `build` that failed and whose provider gives it a details page
- **THEN** Overview checks show its name and its failed state
- **AND** activating its link opens that page outside SpecForge without navigating the view

#### Scenario: A check link with another scheme opens nothing

- **WHEN** a check's details URL uses a `file:` or `data:` URL or a custom scheme
- **THEN** the check shows no link and nothing is opened

#### Scenario: The provider's page opens from the header

- **WHEN** the user activates "Open on GitHub" in the desktop application for a listed pull request
- **THEN** the page opens through `open_pull_request` in the system browser
- **AND** the SpecForge window does not navigate

#### Scenario: A pull request no longer listed still opens its page

- **WHEN** the user activates the provider control for a cached pull request marked "no longer listed"
- **THEN** the desktop opens the page through `open_pull_request_link` with its cached detail URL

#### Scenario: The provider's page in the browser skin

- **WHEN** the user activates "Open on BitBucket" in the browser skin
- **THEN** the page opens in a new tab with `noopener noreferrer` semantics
- **AND** the SpecForge page does not navigate

#### Scenario: Only the center pane offers the pop-out control

- **WHEN** a pull request is shown in the center pane and in its pull-request window
- **THEN** the center pane's header carries "Open in its own window"
- **AND** the pull-request window carries the provider control and no pop-out control

#### Scenario: The pop-out control disturbs nothing

- **WHEN** the user activates "Open in its own window" while the center pane is scrolled within Files
- **THEN** the pull-request window opens, or is focused if it is already open
- **AND** the center pane's contents, reading position, selection and history are unchanged

#### Scenario: The controls are reachable without hover

- **WHEN** the view is displayed on a device that reports no hover capability
- **THEN** the provider control, and in the center pane "Open in its own window", are visible at rest

#### Scenario: The header clears the macOS titlebar

- **WHEN** the center pane shows a pull request in the native window on macOS, scrolled to any position
- **THEN** the header's controls lie clear of the titlebar drag region and respond to a click
- **AND** the drag region remains draggable

#### Scenario: Review controls follow the host boundary

- **WHEN** the same actionable pull request is shown in the native desktop, in the browser skin of a server bound to loopback, and in the browser skin of a server bound to a non-loopback address
- **THEN** the first two offer Finish review and its composer sheet, and the third says the review state could not be read and offers no draft control
- **AND** no view offers merge, decline, close, thread-resolution or thread-reopening controls

#### Scenario: Nothing can be posted

- **WHEN** the view shows a pull request in the native desktop or the browser skin
- **THEN** it offers no control that merges or marks anything on either host
- **AND** nothing is posted to either host except a review action the reviewer explicitly confirms, and marking a file or hunk viewed stays local to this machine

### Requirement: Linked Change in the Pull-Request View

When the pull request is linked to one or more worktrees (see the *Matching a Pull Request to a Worktree* requirement in the `pull-request-worktree-links` capability), the view's header SHALL name the OpenSpec change that the pull request's work is in. That is a change of the first linked worktree, in the order that requirement gives a pull request's linked worktrees: its one active change when it hosts exactly one, else its most recently modified active change. When that worktree hosts no active change, the header SHALL name its branch only. A pull request linked to no worktree SHALL name no change.

- **In the center pane**, activating the change's name SHALL navigate the main window to that change's default artifact in that worktree's instance, adding a history entry, so a back gesture returns to the pull request. It SHALL NOT navigate the browser skin's page away from SpecForge and SHALL NOT act on the serving host.
- **In the pull-request window**, the name SHALL be passive text. Activating it SHALL navigate nothing and SHALL NOT open a reader window, since the window cannot navigate the main window and a reader window opens only from the places the `reader-window` capability defines.

#### Scenario: The center pane leads to the linked change

- **WHEN** the center pane shows a pull request whose linked worktree hosts the single active change `add-rate-limits`, and the user activates that name
- **THEN** the center pane shows `add-rate-limits`'s default artifact read from that worktree
- **AND** a back gesture shows the pull request again

#### Scenario: Several changes name the most recently modified

- **WHEN** the linked worktree hosts the active changes `add-rate-limits` and `fix-cache`, and `fix-cache` was modified more recently
- **THEN** the header names `fix-cache`

#### Scenario: The window names the change passively

- **WHEN** the same pull request is shown in its pull-request window and the user clicks the change's name
- **THEN** neither that window nor the main window navigates
- **AND** no reader window opens

#### Scenario: A worktree without a change shows its branch

- **WHEN** the linked worktree hosts no active change
- **THEN** the header names that worktree's branch and no change

### Requirement: Opening a Pull Request Like a Document

A pull request SHALL open the way a document opens, from its row in the workspace tree (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability) and from its chip in the change header (see the *Pull-Request Chip in the Change Header* requirement in the `spec-browser` capability):

- **A click.** A plain click, Enter or Space on a row or a chip SHALL first clear the tree's unaddressed state, which is the empty-change pane and the clicked tree row, and SHALL then navigate the center pane to the pull request's address, adding a history entry (see the *History Entry Discipline* requirement in the `view-routing` capability). The clearing comes first because navigating to the address already shown changes nothing.
- **The new-window gesture.** A click held with the platform's new-window modifier, Cmd on macOS and Ctrl elsewhere, SHALL open the pull-request window for that pull request (see *Pull-Request Window*). The modifier SHALL be chosen by platform rather than accepting either: on macOS a Ctrl-click is the secondary click, and it SHALL open nothing. The window SHALL be opened synchronously inside the click, so no popup blocker intervenes, and before any change to the selection, the center pane or the history. The gesture SHALL change nothing else.
- **The address** SHALL be built only from a row whose provider URL is not empty, with the owner and repository spelled as the row spells them. A row whose URL is empty SHALL open nothing, by a click or by the gesture.

**Elements.**

- In the desktop application, neither a row nor a chip SHALL be or carry a link: a chip SHALL remain a button and a row SHALL remain a tree row, so the webview's own link items cannot reload the main window at a pull-request path and lose its in-memory history.
- In the browser skin, a chip SHALL be a link, and a row's title SHALL be a link, whose target is the pull request's SpecForge address path, never the provider's URL. A row's link SHALL NOT be a Tab stop, the row being reached through the tree's roving focus. A click and the new-window gesture on a row or a chip SHALL be handled as above, and Space SHALL activate a row or a chip as a click does, since a link activates on Enter only. The browser's own middle-click, "Open Link in New Tab" and Copy Link therefore give a full SpecForge tab, or a shareable deep link, at that address.
- A row SHALL NOT carry the provider's URL as its tooltip.

#### Scenario: A click shows the pull request in the center pane

- **WHEN** the user clicks the row of GitHub pull request 42 in `acme/api`
- **THEN** the center pane shows that pull request at `/pr/github/acme/api/42`
- **AND** a back gesture returns to the view shown before

#### Scenario: Enter and Space open as a click does

- **WHEN** a pull-request row or chip has keyboard focus, in the desktop application or the browser skin, and the user presses Enter or Space
- **THEN** the center pane shows that pull request, as a click would

#### Scenario: A chip opens the pull request in the center pane

- **WHEN** the user clicks a pull-request chip in the change header
- **THEN** the center pane shows that pull request at its address
- **AND** no web page opens

#### Scenario: The tree's unaddressed state is cleared first

- **WHEN** the center pane shows pull request 42, the user clicks a change row that shows the empty-change pane without changing the address, and the user then clicks the row of pull request 42
- **THEN** the change row is no longer selected
- **AND** the center pane shows pull request 42 again

#### Scenario: The new-window gesture opens the pull request's own window

- **WHEN** the user Cmd-clicks a pull-request row on macOS, or Ctrl-clicks one elsewhere
- **THEN** that pull request's window opens, or is focused if it is already open
- **AND** the center pane, the tree's selection and the navigation history are unchanged

#### Scenario: The secondary click opens nothing on macOS

- **WHEN** the user Ctrl-clicks a pull-request row or chip on macOS
- **THEN** no pull-request window opens and the center pane does not navigate

#### Scenario: A row without a provider URL opens nothing

- **WHEN** a GitHub row's URL is empty because its link was foreign
- **THEN** neither a click nor the new-window gesture on it opens anything

#### Scenario: Desktop rows and chips are buttons

- **WHEN** the desktop application renders a pull-request row or chip
- **THEN** the chip is a button rather than a link
- **AND** the row is a tree row that carries no link

#### Scenario: Browser-skin rows link to SpecForge addresses

- **WHEN** the user middle-clicks a pull-request row's title in the browser skin
- **THEN** a new tab opens on the full SpecForge application at that pull request's address
- **AND** no tab opens on the provider's page

#### Scenario: The gesture in the browser skin opens the pull request's tab

- **WHEN** the user Cmd/Ctrl-clicks a pull-request row in the browser skin
- **THEN** the pull request's own tab opens without the browser's popup blocker intervening
- **AND** the serving page does not navigate

#### Scenario: Rows carry no provider-URL tooltip

- **WHEN** the user hovers a pull-request row
- **THEN** no tooltip shows the provider's URL

### Requirement: Pull-Request Window

A **pull-request window** SHALL present the pull-request view of one pull request apart from the main window: a native window in the desktop application, and a browser tab in the browser skin. It SHALL render that view, or one of its address's resolution notices, and SHALL NOT render the workspace tree with its pull-request rows and provider notices, the commit rail or any other surface of the main window.

**Identity.** A pull-request window SHALL be identified by its pull request's encoded address. The presentation SHALL ride outside the address's path, so the same path names the same pull request in both presentations and presentation never becomes part of the address:

- in the desktop application, a window labelled `pull-request-<hash>` that loads `index.html?pullRequest=1&at=<address>`, opened through the desktop-only `open_pull_request_window` command, which the web transport SHALL NOT expose;
- in the browser skin, a tab at the address's path with `?pullRequest=1`, named `specforge-pull-request:<hash>`;

where `<hash>` is derived from the encoded address. Requesting the window of a pull request that already has one SHALL bring that window to the front and focus it rather than open a second, and two pull requests SHALL be able to have windows open at once. Both launches of a listed pull request, the new-window gesture and the "Open in its own window" control, SHALL encode the address from the matched snapshot row, so one pull request has one window however a link spelled its address. For a pull request shown from its cached detail after it left its provider's list, the control SHALL encode the address with the spelling of the row that detail was read through, which the detail SHALL keep.

**Root.** The `pullRequest` flag SHALL select the window's own root before the application's router runs, as the reader flag selects the reader window's root. A root SHALL render only its own kind of address: a pull-request window given an address that is not a pull request's SHALL read "Pull request not found", and a reader window given a pull-request address SHALL read "Document not found".

**Resolution.** The window SHALL resolve its own address with the lookup the center pane uses, against provider snapshots and enabled flags it reads and keeps current itself (see *Provider Enabled Flags Stay Current*), and SHALL show the same pending, provider-off, unavailable and not-listed outcomes as the center pane (see the *Cold-Load Address Resolution* requirement in the `view-routing` capability). Its notices SHALL name Settings › Integrations as text rather than link to it, since the window cannot navigate the main window. When its provider is switched off, the window SHALL replace the pull request with the provider-off notice.

**Closing.** Escape and the platform's close-window shortcut, Cmd-W on macOS and Ctrl-W elsewhere, SHALL close the window, as they close a reader window, unless a control inside the window claims Escape first. Closing SHALL destroy the window.

**The main window.** Opening a pull-request window, or focusing one already open, SHALL change nothing in the main window: not what its center pane shows, its selection, its scroll position or its history.

**Titlebar.** The window SHALL carry a native titlebar (see *Pull-Request Window Title*), and the main window's titlebar clearance SHALL NOT apply to it.

#### Scenario: The window shows only the pull request

- **WHEN** a pull-request window opens for a listed pull request
- **THEN** it renders that pull request's view
- **AND** it renders no workspace tree, no provider notice and no commit rail

#### Scenario: Reopening focuses the existing window

- **WHEN** a pull-request window is open for a pull request and the user performs the new-window gesture on its row again
- **THEN** the existing window is brought to the front and focused
- **AND** no second window opens

#### Scenario: Different pull requests get different windows

- **WHEN** the user opens windows for two different pull requests
- **THEN** both windows are open at once, each showing its own pull request

#### Scenario: One window however the address was spelled

- **WHEN** the center pane was loaded at a pull-request address whose owner differs from its row's only in case, and the user activates "Open in its own window" while that pull request's window is already open
- **THEN** the open window is focused
- **AND** no second window opens

#### Scenario: The browser skin reuses the pull request's tab

- **WHEN** the user performs the new-window gesture on the same pull request twice in the browser skin
- **THEN** the first gesture opens one tab at the pull request's path with `?pullRequest=1`
- **AND** the second reuses and focuses that tab

#### Scenario: Both presentations share one path

- **WHEN** the browser skin shows a pull request in the center pane of one tab and in its own pull-request tab
- **THEN** both locations carry the same path
- **AND** they differ only outside it

#### Scenario: The web transport cannot open a window on the host

- **WHEN** `open_pull_request_window` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command and no window opens on the serving host

#### Scenario: The window resolves its own address

- **WHEN** a pull-request window opens before its provider's first list has completed
- **THEN** it shows "Loading…" until the list arrives
- **AND** then shows the pull request, or the not-listed outcome when the list does not hold it

#### Scenario: The window's notices do not link to Settings

- **WHEN** a pull-request window's provider is unauthenticated
- **THEN** the window shows the unavailable notice, naming Settings › Integrations as text
- **AND** the notice carries no control that navigates

#### Scenario: Switching the provider off replaces the window's content

- **WHEN** the user switches GitHub off in Settings while a pull-request window shows a GitHub pull request
- **THEN** that window replaces the pull request with the provider-off notice
- **AND** the window stays open

#### Scenario: Each root renders only its own kind of address

- **WHEN** a pull-request window is given an address that names a document
- **THEN** it reads "Pull request not found"
- **AND** a reader window given a pull-request address reads "Document not found"

#### Scenario: Escape closes the window

- **WHEN** a pull-request window has focus and no control inside it has claimed Escape
- **AND** the user presses Escape
- **THEN** the window is destroyed

#### Scenario: A control that claims Escape keeps the window open

- **WHEN** a control inside a pull-request window has claimed Escape
- **AND** the user presses Escape
- **THEN** that control handles the key and the window stays open

#### Scenario: The close shortcut closes the window

- **WHEN** a pull-request window has focus and the user presses Cmd-W on macOS, or Ctrl-W elsewhere
- **THEN** the window is destroyed

#### Scenario: Opening the window leaves the main window alone

- **WHEN** the user opens a pull-request window while the main window's center pane shows an artifact
- **THEN** the center pane still shows that artifact
- **AND** its selection, scroll position and history are unchanged

### Requirement: Shared Backoff and Detail Budget

A rate-limited reply, to a poller or to a detail request, SHALL set its provider's deadline or deadlines as the list below says. Deadlines belong to the provider rather than to the caller, and each is set by that provider's existing delay rule and never more than an hour ahead: for GitHub, the delay formula of the *GitHub Failure Classification* requirement in the `github-pull-requests` capability; for BitBucket, the poller's rule (see the *Polling With Caching and Backoff* requirement in the `bitbucket-pull-requests` capability).

- **GitHub** SHALL keep two deadlines. The GraphQL deadline SHALL be set by a rate-limited reply to the poller's query or to a detail query. The REST deadline SHALL be set by a rate-limited reply to a files GET that reports no secondary limit, whether or not it signals its primary limit by `x-ratelimit-resource: core`. A secondary rate limit SHALL set both.
- **BitBucket** SHALL keep one deadline, shared by its poller and its detail reads.

Each provider SHALL also have an hourly budget of detail requests. Deadlines and budgets belong to the provider: they SHALL survive disabling and re-enabling it and saving a credential for it, and neither event SHALL reset them. Re-enabling a provider while its poller's deadline holds SHALL publish and announce an `unavailable` snapshot at once, as a rate-limited refresh with no previous rows does, and its first refresh SHALL then wait out the deadline, so its notice beneath the workspace tree and any of its pull-request addresses say it is unavailable rather than loading.

A detail read $$r$$ of a pull request from provider $$p$$ SHALL be sent only when

$$\text{send}(r) \iff \text{enabled}(p) \;\wedge\; \text{now} \ge \max_{d \in D(r)} \text{deadline}(d) \;\wedge\; \text{inflight}(p) < 2 \;\wedge\; \text{spent}_{\text{hour}}(p) < \text{budget}(p)$$

where $$D(r)$$ is both GitHub deadlines for a GitHub read and BitBucket's deadline for a BitBucket read, $$\text{inflight}(p)$$ counts the provider's detail reads in flight, and $$\text{spent}_{\text{hour}}(p)$$ counts its detail requests within the hour. The rule SHALL govern detail reads only. A poller SHALL check only its own provider's deadline, which on GitHub is the GraphQL deadline, and never the detail budget or the in-flight count; a spent budget SHALL set no deadline, so it never stalls a poller, or the list the workspace tree shows. BitBucket's budget $$B$$ SHALL be a documented constant for which

$$B + (2 \times 23 - 1) + 60\,(2 + W) \le 1000$$

where 23 is the most requests one BitBucket read sends (the pull request, ten diffstat pages, the diff, ten comment pages and the statuses), so $$2 \times 23 - 1$$ is the most that two reads admitted just under $$B$$ can send past it, and $$60\,(2 + W)$$ is the poller's hourly worst case at its 60-second floor for a documented workspace count $$W$$. The 1,000 is BitBucket's hourly limit on `/2.0/repositories/*`, which the shared deadline assumes the poller draws on too (see the *Authored Pull-Request Discovery* requirement in the `bitbucket-pull-requests` capability).

A read held back only by the in-flight limit SHALL wait rather than be refused. It SHALL be sent once fewer than two of its provider's detail reads are in flight and the rest of the rule allows it, with waiting reads sent in the order they were asked. A read held back by a deadline or the budget is answered as the next paragraph says.

While a deadline or the budget holds, a view SHALL say when a read becomes possible, and SHALL send nothing. The first announcement after that time, whether or not it changes the view's row, or the first manual refresh after it, SHALL read.

#### Scenario: The poller waits out a deadline a detail query set

- **WHEN** a GitHub detail query is rate-limited and sets the GraphQL deadline ten minutes ahead
- **THEN** the GitHub poller sends no request for those ten minutes

#### Scenario: An exhausted REST quota leaves the panel polling

- **WHEN** a files GET answers 403 with `x-ratelimit-remaining: 0` and `x-ratelimit-resource: core`
- **THEN** the REST deadline is set, and GitHub detail reads send nothing until it passes
- **AND** the GitHub poller keeps refreshing on its interval

#### Scenario: A files 429 without a resource header sets the REST deadline

- **WHEN** a files GET answers 429 with no `x-ratelimit-resource` header and no report of a secondary rate limit
- **THEN** the REST deadline is set
- **AND** the GraphQL deadline is unchanged, and the GitHub poller keeps refreshing on its interval

#### Scenario: A secondary rate limit sets both deadlines

- **WHEN** a files GET answers 403 with a body reporting a secondary rate limit
- **THEN** both GitHub deadlines are set
- **AND** neither the poller nor a detail read sends a GitHub request before they pass

#### Scenario: A poller's rate limit holds back detail reads

- **WHEN** the BitBucket poller has been rate-limited, its deadline still holds, and the user opens a BitBucket pull request
- **THEN** no detail request is sent
- **AND** the view says when a read becomes possible

#### Scenario: A spent budget never stalls the panel

- **WHEN** GitHub's hourly detail budget is spent
- **THEN** further GitHub detail reads send nothing and say when a read becomes possible
- **AND** the GitHub poller keeps refreshing on its interval

#### Scenario: Toggling the provider resets nothing

- **WHEN** BitBucket's deadline holds and its detail budget is spent, and the user disables BitBucket, re-enables it and saves its credential again
- **THEN** the deadline and the spent budget are unchanged

#### Scenario: Re-enabling inside a deadline reads as unavailable

- **WHEN** the user re-enables GitHub while its GraphQL deadline holds twenty minutes ahead
- **THEN** an `unavailable` GitHub snapshot is published and announced at once
- **AND** a GitHub pull-request address resolves to the unavailable notice rather than "Loading…"
- **AND** the first refresh waits until the deadline passes

#### Scenario: At most two detail reads per provider

- **WHEN** two BitBucket detail reads are in flight and a view asks for a third BitBucket pull request
- **THEN** the third read is not sent while both are in flight
- **AND** it is sent when one of the two ends, with no further ask from the view

#### Scenario: A read follows the end of a deadline

- **WHEN** a deadline that held back a view's read has passed, and the view's row is then announced as changed or the user refreshes
- **THEN** the view reads the pull request

#### Scenario: A deferred view reads at the first announcement after its time

- **WHEN** a view's read was deferred until a deadline passed, and after it passes its provider announces a snapshot in which the view's row is unchanged
- **THEN** the view reads the pull request
- **AND** a later announcement with the row still unchanged brings no further read

### Requirement: Review Skip Patterns

SpecForge SHALL keep one list of **skip patterns** as an application setting. The list is shared by every pull request of both providers and names the files a reader does not intend to review (see *Review Progress* for the state it gives them).

**Syntax.** Each pattern SHALL be one of the following:
- **A regular expression**, written between slashes: a pattern of at least three characters that starts and ends with `/`. What lies between the slashes SHALL be read in the syntax of the Rust `regex` crate. It SHALL match a path when it matches anywhere in it, and `^` anchors it at the repository root.
- **A glob**: any other pattern.
  - `*` matches any run of characters within one path segment, and `?` one such character.
  - `**` matches any number of whole segments, none included.
  - `[…]` matches one character of a class, and `{a,b}` either alternative.
  - A glob containing `/` SHALL match a path when it matches the whole path, from the repository root.
  - A glob without `/` SHALL match when it matches the path's last segment, the file's name, wherever the file is.

Matching SHALL be case-sensitive. A path is the file's path in the pull request as its provider gives it, with `/` between segments and no leading `/`. A file SHALL be matched by its new path and, when it was renamed or deleted, by its old path too, so moving a test file does not bring it into the review:

$$\text{match}(f) = \text{the first } p \in P \text{ such that } \exists\, q \in \text{paths}(f):\ \text{matches}(p, q)$$

where $$P$$ is the list in its order. The pattern a file's progress names is $$\text{match}(f)$$, as written in the list.

**Accepted values.** A list SHALL be accepted only when all of these hold:
- it holds at most 64 patterns;
- each pattern, once surrounding whitespace is removed, is non-empty and at most 256 bytes long;
- each pattern compiles;
- no glob starts with `/`, since paths are relative to the repository root.

The empty list SHALL be accepted, and skips nothing. A list that is not accepted SHALL NOT be stored, and the refusal SHALL name every refused pattern and why. Each pattern SHALL be stored without its surrounding whitespace.

$$\text{accepted}(P) \iff |P| \le 64 \;\wedge\; \forall p \in P:\ 1 \le |\text{trim}(p)| \le 256 \;\wedge\; \text{compiles}(p)$$

**Empty by default.** Until the reader stores a list, the list SHALL be empty and no file SHALL be skipped. A settings file written before skip patterns existed SHALL read as holding the empty list, so upgrading changes no pull request's view.

**Patterns that would not be accepted.** A settings file edited by hand may hold a pattern that would not be accepted. Matching SHALL ignore that pattern and apply the others, and the Settings view SHALL report it on its field.

**Commands.**
- `get_review_skip_patterns` SHALL answer the stored list, and each stored pattern that does not compile, with why.
- `set_review_skip_patterns(patterns)` SHALL store a list, the empty one included.
- Both SHALL be served on both transports, since the patterns are local state of the person using SpecForge.

**Notifying.** Each stored list SHALL raise `review-skip-patterns-changed` carrying the list now stored. It SHALL be emitted directly by the setting command on both transports, as `commit-history-enabled-changed` is. The desktop application SHALL send it to every window and the web transport's event stream to every tab. Every pull-request view SHALL read its review progress again on it, and an open Settings view SHALL show the new list without being reopened.

**In Settings.** The Integrations group SHALL present the patterns as one settings row, "Skip in review", after the pull-request cards. The row SHALL be shown while at least one pull-request integration is on, and nothing SHALL stand in for it while both are off. Its description SHALL say that files whose path matches are collapsed in a pull request and left out of its viewed count, that a pattern without `/` matches the file's name, and that `/…/` is a regular expression. The row's controls:
- **One field per pattern**, single-line, each with a control that removes that pattern.
- **An empty field** after them, which adds a pattern. While the list is empty, this field alone SHALL be shown, and its placeholder SHALL suggest `**/tests/**`.

Each field SHALL persist as the *Settings Persist by One Rule* requirement in the `settings-view` capability says for a free-text field. Committing an edited or added pattern SHALL store the whole list with it. Committing a field emptied of its pattern SHALL remove that pattern. A pattern that is not accepted SHALL be reported on its own field, and nothing SHALL be stored. Removing a pattern SHALL persist when activated.

The terminal UI SHALL offer no skip patterns, since it has no pull-request view.

#### Scenario: The list starts empty

- **WHEN** the settings file was written before skip patterns existed
- **THEN** `get_review_skip_patterns` answers the empty list
- **AND** no file of any pull request is skipped
- **AND** the "Skip in review" row shows only the empty field, suggesting `**/tests/**`

#### Scenario: A glob without a slash matches the file's name anywhere

- **WHEN** the list holds `*_test.go` and a pull request changes `pkg/api/server_test.go`
- **THEN** that file matches `*_test.go`

#### Scenario: A glob with a slash matches from the root

- **WHEN** the list holds only `tests/**` and a pull request changes `tests/parse.rs` and `crates/core/tests/parse.rs`
- **THEN** `tests/parse.rs` matches and `crates/core/tests/parse.rs` does not

#### Scenario: A star stays within its segment

- **WHEN** the list holds only `src/*.test.ts` and a pull request changes `src/ui/button.test.ts`
- **THEN** that file does not match

#### Scenario: A regular expression is searched in the path

- **WHEN** the list holds `/(^|/)fixtures?//` and a pull request changes `spec/fixtures/user.json`
- **THEN** that file matches the pattern `/(^|/)fixtures?//`

#### Scenario: The first matching pattern is named

- **WHEN** the list holds `**/tests/**` and then `*.rs`, and a pull request changes `crates/core/tests/parse.rs`
- **THEN** the file's progress names `**/tests/**`

#### Scenario: A renamed test file is still matched

- **WHEN** the list holds `**/tests/**` and a pull request renames `tests/parse.rs` to `checks/parse.rs`
- **THEN** that file matches `**/tests/**`

#### Scenario: Matching is case-sensitive

- **WHEN** the list holds `**/tests/**` and a pull request changes `Tests/Parse.rs`
- **THEN** that file does not match

#### Scenario: A pattern that does not compile is refused on its field

- **WHEN** the reader commits `/(unclosed/` as a new pattern
- **THEN** nothing is stored
- **AND** that field reports that the regular expression does not compile
- **AND** the stored list remains in effect

#### Scenario: A glob with a leading slash is refused

- **WHEN** `set_review_skip_patterns` is sent a list holding `/build/**`
- **THEN** it is refused, naming `/build/**`, and nothing is stored

#### Scenario: Too many patterns are refused

- **WHEN** `set_review_skip_patterns` is sent a list of 65 patterns
- **THEN** it is refused and nothing is stored

#### Scenario: An empty list skips nothing

- **WHEN** the reader removes every pattern
- **THEN** the empty list is stored
- **AND** no file of any pull request is skipped

#### Scenario: A change reaches every open pull request

- **WHEN** a pull request that changes `docs/guide.md` is open in a pull-request window and the reader adds `docs/**` in the Settings view of the main window
- **THEN** the window receives `review-skip-patterns-changed`, reads its review progress again, and shows `docs/guide.md` skipped with its section collapsed

#### Scenario: A hand-edited pattern that does not compile is ignored

- **WHEN** the settings file holds the list `/(unclosed/` and `**/tests/**`
- **THEN** files under a `tests` directory are skipped
- **AND** the Settings view reports `/(unclosed/` on its field

#### Scenario: No row while both integrations are off

- **WHEN** both pull-request integrations are off and the reader opens the Integrations group
- **THEN** no "Skip in review" row is shown and nothing stands in for it

#### Scenario: The browser skin edits the patterns

- **WHEN** the browser skin sends `set_review_skip_patterns` with an accepted list
- **THEN** the web transport dispatches it, the list is stored, and every tab receives `review-skip-patterns-changed`
