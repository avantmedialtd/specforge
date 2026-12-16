# pull-request-viewer Specification

## Purpose

Defines the pull-request viewer, which reads a pull request; what it may post is the review the `pull-request-actions` capability defines. A listed GitHub or BitBucket pull request opens the way a document does: in the center pane at its `/pr/...` address, or in a pull-request window (a browser tab in the browser skin). The view shows the pull request's header signals, description, conversation, checks and review threads. Its changed files render through the `diff-view` renderer. It keeps per-file review progress keyed by what each file's patch was, so a push flags only the files it changed. Detail reads are scoped to pull requests the provider's poller already lists. They share that provider's backoff and an hourly budget, and their results are cached and read on clear triggers rather than on a timer. Pull-request text is untrusted. It renders without raw HTML, scripts or remote fetches, and its links leave only through a checked opener. The window gets a narrow capability, a content-security policy and a sanitised title. The terminal frontend has no pull-request view.

## Requirements

### Requirement: Pull-Request View

The **pull-request view** SHALL render one pull request from the detail the application service reads for it (see *Detail Reads Are Scoped to the Snapshot*), and SHALL render its read content the same way in two presentations, in the desktop application and in the browser skin alike:

- **the center pane** of the main window, at the pull request's address (see the *Pull-Request Addresses* requirement in the `view-routing` capability), which is where a pull request opens by default, as an artifact does;
- **the pull-request window**, which detaches it (see *Pull-Request Window*).

**Content.** The view SHALL show:

- **a header** naming the pull request by its number, title and repository, with its head and base branch names, and carrying the signals its row shows in the workspace tree (see the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability and the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability), expressed as readable actionable summaries under the *Actionable PR Status* requirement in the `pr-review-workspace` capability, and naming a pull request whose last read says it was merged or closed as such (see *Pull-Request State and Reviewers*);
- **the description**, rendered as untrusted content (see *Pull-Request Content Is Untrusted*), in Overview;
- **the conversation**, in Discussion before the review thread index: the pull request's own comments, every submitted review that has a body, and every approval, request for changes or dismissal without one, as one list ordered by submission time, newest first. A review with a body SHALL render as a comment carrying its decision. An approval, request for changes or dismissal without a body SHALL render as a single line naming the reviewer, their decision and its time, with no comment body and no Reply, Edit or Delete control. A commented review without a body SHALL add no entry: GitHub records one for each inline comment and reply, whose content its thread already shows. When the detail omits conversation entries, Discussion SHALL say so (see *Detail Lists Keep the Newest Entries*). A comment or review that GitHub reports as minimised SHALL render collapsed behind GitHub's stated reason;
- **the checks**, in Overview, each listed by its name and its state, with a link out to its page when its provider gives one. On either host a check SHALL offer a link only for an absolute `http` or `https` URL with a host; a check whose URL is anything else SHALL show no link. The link SHALL open as a link in pull-request content does (see *Desktop Link Opener*): in the desktop application only through `open_pull_request_link`, and in the browser skin in a new opener-isolated tab;
- **the changed files**, in Files (see *Changed Files in the Pull-Request View*).

The working views, counts and resumption SHALL follow the *PR Working Views and Resumption* requirement in the `pr-review-workspace` capability. A detail the service reports as no longer listed SHALL be shown marked "no longer listed". The view SHALL offer a manual refresh, which asks for a read under the freshness rule of *Detail Reads Are Scoped to the Snapshot*.

**The provider's page.** The header SHALL carry an "Open on GitHub" or "Open on BitBucket" control, naming the pull request's provider, that opens the pull request's web page outside SpecForge:

- in the desktop application, through `open_pull_request` while the pull request is listed, and once it is no longer listed, through `open_pull_request_link` with the pull request's own URL from its cached detail (see *Desktop Link Opener*);
- in the browser skin, as a link that opens the pull request's URL in a new opener-isolated tab.

**The pop-out control.** In the center pane only, the header SHALL also carry the shared "Open in its own window" control. Activating it SHALL open the pull-request window exactly as the new-window gesture does (see *Opening a Pull Request Like a Document*), and SHALL leave the center pane's contents, reading position, selection and history unchanged. The pull-request window SHALL carry the provider control and no pop-out control, since its pull request is already detached. On a device that reports no hover capability both controls SHALL be visible at rest, and on a device whose primary pointer is coarse the pop-out control SHALL keep the enlarged hit area the shared control presents (see the *Essential Controls Are Discoverable Without Hover* and *Interactive Targets Meet a Minimum Size on Coarse Pointers* requirements in the `touch-input` capability).

**Clearance.** In the native desktop main window on macOS, the header SHALL keep its controls clear of the titlebar drag region at every scroll position, leaving the region itself draggable, as the change header does (see the *Change Identity Header in the Detail Pane* requirement in the `spec-browser` capability). The pull-request window has a native titlebar and SHALL take no such inset, and neither SHALL the served web UI.

**Review actions.** In the native desktop application, both presentations SHALL offer the same draft and explicitly confirmed review controls when current capabilities allow them, and the view in the browser skin SHALL offer them too (see the *Pull-Request Reviews in the Desktop App and the Browser Skin* requirement in the `pull-request-actions` capability). A persistent Finish review control SHALL open the review sheet holding pending drafts, summary, decision and Submit, as specified by the *Persistent Finish-Review Sheet* requirement in the `pr-review-workspace` capability, rather than placing the composer above changed files. In the browser skin of a server that refuses review actions (see the *Browser Review Actions Hold to the Trusted Boundary* requirement in the `pull-request-actions` capability), the view SHALL say that the review state could not be read, with the server's reason, and SHALL offer no draft control. Merge, close (BitBucket: decline), reopen and thread resolution SHALL be offered only as the *Immediate Pull-Request Actions* requirement in the `pull-request-actions` capability provides, and never in the browser skin of a server that refuses review actions. Marking a file or hunk viewed SHALL remain local to this machine (see *Review Progress*).

#### Scenario: One view in both presentations

- **WHEN** the same pull request is shown in the center pane and in its pull-request window
- **THEN** both offer its header, description, conversation, checks and changed files in the same working views, from the same detail

#### Scenario: The header carries the row's signals

- **WHEN** a GitHub pull request's row in the workspace tree shows failing checks and a conflict marker
- **THEN** the view's header conveys the same failing-check and conflict signals with readable actionable status

#### Scenario: The conversation follows submission order

- **WHEN** a pull request has a comment posted at 10:00, a review submitted at 10:05 with the body "Looks close", and a comment posted at 10:10
- **THEN** the conversation in Discussion lists the 10:10 comment, the review summary and the 10:00 comment, in that order

#### Scenario: A review without a body adds nothing to the conversation

- **WHEN** a reviewer approves the pull request without writing a body
- **THEN** no comment for that review appears in the conversation
- **AND** a single line names the reviewer and the approval, with no Reply, Edit or Delete control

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
- **AND** the third offers no merge, decline, close, reopen or thread-resolution control

#### Scenario: Nothing can be posted

- **WHEN** the view shows a pull request in the native desktop or the browser skin
- **THEN** nothing is posted to either host except a review the reviewer explicitly confirms or an immediate action the reviewer explicitly takes
- **AND** marking a file or hunk viewed stays local to this machine

### Requirement: Changed Files in the Pull-Request View

The pull-request view SHALL render the pull request's changed files through the `diff-view` capability, as one of its hosts (see the *Diff View Hosts* requirement in the `diff-view` capability), from the model the detail reads build (see *GitHub Detail Reads* and *BitBucket Detail Reads*), with the per-file line and byte limits applied and no cumulative budget, so a file is withheld only for its own size (see the *Line and Byte Budgets With On-Request Loading* requirement in the `diff-view` capability). The files SHALL read as commit detail's do, unified or side by side, under the per-surface layout choice that commit detail and pull requests share and that is not an application setting (see the *The Layout Choice Is Per Surface* requirement in the `diff-view` capability). The view SHALL pass the pull request's base and head branch names as the names of the diff's old and new sides.

**Review threads.** A current, non-outdated review thread anchored to exactly one line of a listed file SHALL render in that file's matching old/new line slot, immediately with the line in either layout; its replies SHALL render with it. On GitHub, `diffSide` SHALL map `LEFT` to old and `RIGHT` to new. On BitBucket, `inline.from` SHALL map to old and `inline.to` to new. A current thread that spans a range SHALL render in the line slot of the range's last line, its own `line` on its own `side`, when that line is rendered, its heading naming the range, as a draft on a range does. A thread SHALL instead render in its listed file's preamble, across the section's full width and naming its original anchor, when it is outdated, has no usable side/line, or the line it would render with is not rendered. A thread whose file is not among the listed files, such as one on a file past GitHub's thousandth or a file the pull request no longer changes, SHALL render below the diff view, after its files. A thread comment that GitHub reports as minimised SHALL render collapsed behind GitHub's stated reason, wherever its thread renders.

**Draft comments and replies.** In the native desktop and the browser skin, a placed draft SHALL render in the line slot of its line, the last of a range, naming the range when it has one, and the current line's review affordance — a comment action in the line's gutter, shown while the line is hovered or focused — SHALL create or move a draft only through the action service. A line SHALL gain a line slot only for content: a thread, a draft, or the one new-comment editor the reviewer opened on it (see the *Draft Items and Decisions Are Explicit and Valid* requirement in the `pull-request-actions` capability). A draft reply SHALL render with its target thread. An unplaced inline draft SHALL render in the former file's preamble when that file is listed, otherwise below the files, retaining its former path, side and line. An unplaced former reply SHALL retain and name its former target beside the files. Either kind SHALL offer explicit conversion onto a current line or current replyable thread and SHALL remain ineligible for submission until converted. No draft control SHALL render in the browser skin of a server that refuses review actions.

**Withheld files.** A file the budgets withheld, and a file GitHub sent without its patch, SHALL show its counts and a control that loads it. Loading it SHALL go through `get_pull_request_file` (see *Detail Reads Are Scoped to the Snapshot*). A file the budgets withheld SHALL load from the cached detail without a request to the provider. A file GitHub sent without its patch SHALL be read from GitHub the first time it is loaded (see *GitHub Detail Reads*) and from the cached detail after that. An answer of `changed` SHALL make the view read the pull request again. An answer of `failed` SHALL leave the file withheld, show its reason beside the control in the view's words, and SHALL NOT make the view read again:

| Reason | The view says |
|---|---|
| `deferred` | the provider's rate limit holds, and the local time a load becomes possible |
| `unauthenticated` | the provider refused the credential |
| `unavailable` | the provider no longer has the file at these commits |
| `refused` | the provider is switched off |
| `transient` | the provider did not answer, and to try again |

With **Automatically load large diffs** on, eligible near-viewport withheld files SHALL load through the same reader, following the *Automatic Loads Follow Visible Content* and *Automatic Preview Loads Preserve Review State* requirements in the `pr-content-loading` capability. With it off, loading SHALL remain manual. No automatic load SHALL target a too-large or binary non-image file, raise a hard ceiling, expand a collapsed section or remove its manual retry.

**Image files.** The view SHALL select its image-reader timing from **Automatically show images** (see the *Pull-Request Loading Preferences* requirement in the `pr-content-loading` capability), using the *Image Comparison* and *Diff View Hosts* requirements in the `diff-view` capability.
- **Showing an image.** With the preference off, an image file that is not a Git LFS pointer SHALL show "Show image" in place of its state row. Activating it SHALL read the file's versions through `get_pull_request_file_image` (see *Pull-Request Image Reads*). With the preference on, an eligible expanded image section SHALL read through that same command as it nears the viewport, under the shared automatic-work queue.
- **`changed`.** It SHALL make the view read the pull request again. Several stale automatic outcomes for one old model SHALL cause at most one refresh for that model.
- **`failed`.** It SHALL leave the manual image control in place with its reason beside it, in the words of the table above: "Show image" for manual mode and "Try again" for automatic mode. The reason `redirected`, which only an image read gives, reads that the provider sent the file from somewhere SpecForge does not follow. A failed read SHALL NOT make the view read again or automatically retry itself.
- **Keeping a read.** The view SHALL keep a read's versions for the file model they belong to; layout, tab, collapse and preference changes and a detail reread that retains that model SHALL not reread them. A replacement model SHALL discard its obsolete reads.
- **Review progress.** An image file SHALL keep its viewed mark as a whole file: it has no hunk marks, and a read of its versions brings no hunks, so the view does not read the progress again after one.

**Too-large files.** A file too large to preview SHALL carry, in its preamble slot, a link to that file's diff on its provider's page. On GitHub the link SHALL be the pull request's page followed by `/files#diff-` and the lowercase hexadecimal SHA-256 digest of the file's path. On BitBucket it SHALL be the pull request's page followed by `/diff#chg-` and the path. The path SHALL be the file's new path, or its old path when it was deleted. The link SHALL be built from the provider page the detail carries, and SHALL open as the view's other provider links do: an opener-isolated tab in the browser skin, and the desktop link opener in the desktop application (see *Desktop Link Opener*). An image file SHALL carry the same link when any of these holds:
- it reads "Stored in Git LFS";
- a read of it failed as `redirected` or `unavailable`;
- one of its read versions is refused, or cannot be drawn.

Any other binary file SHALL carry no such link.

**Viewed marks.** Each file's header extra SHALL carry its viewed mark (see *Review Progress*): a checkbox, checked when the file is viewed, mixed when it is partly viewed or is changed since viewed with at least one hunk still viewed, and unchecked otherwise. Activating an unchecked or mixed box SHALL mark the file viewed, and activating a checked one SHALL unmark it. Beside the box the header SHALL say:

| State | Hunk states given | The header says |
|---|---|---|
| partly viewed | yes | "4 of 9 hunks viewed" |
| partly viewed | no | "some hunks viewed" |
| changed since viewed | yes | "changed since viewed · 3 hunks to review" |
| changed since viewed | no | "changed since viewed", and why when the file is keyed by the head commit |
| skipped | either | "skipped · matches `<pattern>`" and a **Review** control |

**Hunk marks.** For each file whose hunk states the progress gives, each hunk SHALL carry a checkbox in its heading extra (see the *Diff View Hosts* requirement in the `diff-view` capability). The checkbox SHALL be checked when the hunk is viewed, and named by its file and its first line identity ("Viewed: src/big.rs, hunk from new line 143"). The view SHALL fold every viewed hunk (see the *Folded Hunks* requirement in the `diff-view` capability). An unviewed hunk of more than 40 lines SHALL end with a row reading "Mark hunk viewed", which marks it:

$$\text{end row}(h) \iff \lnot\,\text{viewed}(h) \wedge |\text{lines}(h)| > 40$$

The view SHALL apply hunk states only to the detail whose head and base commits the progress names. For any other detail it SHALL treat every file's hunk states as not given until progress is read for that detail. A hunk being marked SHALL show its new state, folded or not, until the progress that follows the mark lands. A refused hunk mark SHALL say why in its file's header, beside the file's mark, as a refused file mark does, until the file or one of its hunks is marked again or a new detail arrives. The heading row's gutter holds the checkbox alone.

**Skipped files.** A skipped file's box SHALL be unchecked, and activating it SHALL mark the file viewed as for any unviewed file. Its **Review** control SHALL include the file (`set_file_included` with `included` true). A file that a skip pattern matches and whose path is included SHALL say "matches `<pattern>`" beside whatever its state gives, and offer a **Skip** control, which excludes it. Each time a progress read shows a file skipped and the view's previous progress read of this pull request, for any detail, did not, the view SHALL ask the diff view to collapse that file's section once (see the *File Sections* requirement in the `diff-view` capability). Opening the pull request, a change to the skip patterns and the reader's Skip, in this view or another, are the ways a file becomes skipped. A file still skipped after a push SHALL NOT be collapsed again, so a section the reader expanded stays expanded. Expanding a skipped section SHALL store nothing, and its hunks SHALL carry their checkboxes as any unviewed file's do. Including a file SHALL NOT expand its section.

**Completing a file.** When a mark the reader made in this view is stored, through a file's box or a hunk's checkbox or end row, and the progress read that follows shows that file viewed, the view SHALL ask the diff view to collapse that file's section once (see the *File Sections* requirement in the `diff-view` capability). A mark arriving from another window or tab, a progress read for any other reason, and opening the pull request SHALL collapse nothing.

**After a load.** When a load brings a file's hunks, the view SHALL read the pull request's review progress again. Concurrent automatic loads SHALL coalesce progress reconciliation without losing a final read after all newly discovered hunks are known.

#### Scenario: Pull requests read in the layout commit detail uses

- **WHEN** the reader has chosen side by side for commit detail on this surface, and opens a pull request in a view wide enough for two columns
- **THEN** the pull request's files render side by side
- **AND** the diff view names its two sides by the pull request's base and head branch names

#### Scenario: A thread names its file, side and line

- **WHEN** a current GitHub review thread on `src/api.ts` has `diffSide` `LEFT` and line 12, which is rendered
- **THEN** it renders with old line 12 in unified and in the old half of its row side by side
- **AND** its replies render with it

#### Scenario: A BitBucket inline comment takes its side from its anchor

- **WHEN** a current BitBucket inline comment on `README.md` carries `inline.to` 7 and no `inline.from`
- **THEN** its thread renders with new line 7 in either layout

#### Scenario: A ranged or outdated thread stays in the preamble

- **WHEN** the provider reports a thread outdated, or a thread spans lines whose last line the diff does not render
- **THEN** it renders in its listed file's preamble across the section's full width
- **AND** it names its original path, side and line or range

#### Scenario: A minimised thread comment stays collapsed

- **WHEN** a comment in a current single-line review thread on `src/api.ts` is minimised on GitHub with the reason "spam"
- **THEN** it renders collapsed at its line, showing that reason in place of its body

#### Scenario: A thread on an unlisted file follows the files

- **WHEN** a GitHub pull request changes 1,200 files and a review thread sits on a file past the thousandth
- **THEN** that thread renders below the diff view, after the listed files, naming its file, its side and its line

#### Scenario: A placed draft follows its line

- **WHEN** the draft contains a placed comment on new line 27 of `src/api.ts`
- **THEN** that draft renders with new line 27 in unified and side-by-side layouts
- **AND** the browser skin renders the same draft with that line, with its draft controls

#### Scenario: An unplaced draft stays in the preamble

- **WHEN** stale recovery leaves a comment formerly on old line 9 of a still-listed file unplaced
- **THEN** its body and former anchor render in that file's preamble
- **AND** it moves to a line slot only after the reviewer explicitly chooses a current line

#### Scenario: An orphaned draft reply keeps prose but no target

- **WHEN** stale recovery finds that a draft reply's former thread no longer exists
- **THEN** its body and former target remain visible beside the files and it cannot be submitted
- **AND** only an explicit current line or replyable thread converts it into a placed draft item

#### Scenario: A withheld file loads from the cache

- **WHEN** the budgets withheld a file and the reader asks to load it
- **THEN** its hunks render from the cached detail
- **AND** no request is sent to the provider

#### Scenario: A file GitHub sent without its patch loads from GitHub

- **WHEN** a GitHub pull request's `apps/uk/+Page.tsx` arrived without its patch, with 158 added and 1,477 removed lines, and the reader activates "Load diff"
- **THEN** the file is read from GitHub and its hunks render, with its counts unchanged
- **AND** loading it again, in either presentation, sends no request

#### Scenario: A load that cannot complete does not read the pull request again

- **WHEN** GitHub's REST deadline holds until 14:05 and the reader loads a file GitHub sent without its patch
- **THEN** no request is sent, the file stays withheld, and the view says GitHub's rate limit holds until 14:05
- **AND** the view does not read the pull request again

#### Scenario: A too-large file links to its diff on the host

- **WHEN** a GitHub pull request at `https://github.com/acme/api/pull/42` has a file `src/huge.json` that is too large to preview
- **THEN** its preamble carries a link to `https://github.com/acme/api/pull/42/files#diff-dd89c4cf549b7418f9dde6cfa5beea228450b2df2f433c9d98d2c949c9c3fc2e`
- **AND** in the desktop application the link opens through the desktop link opener

#### Scenario: Each file carries its viewed mark

- **WHEN** the reader has marked one of a pull request's files viewed
- **THEN** that file's header shows it viewed
- **AND** every other file's header shows it unviewed

#### Scenario: A viewed hunk folds

- **WHEN** the reader checks the box of the second of a file's three hunks
- **THEN** that hunk folds to its heading row, with its box checked
- **AND** the file's box is mixed and its header says "1 of 3 hunks viewed"

#### Scenario: A long hunk is marked where it ends

- **WHEN** an unviewed hunk has 120 lines
- **THEN** a row reading "Mark hunk viewed" follows its last line
- **WHEN** the reader activates that row
- **THEN** the hunk is viewed and folds

#### Scenario: A hunk of 40 lines has no end row

- **WHEN** an unviewed hunk has 40 lines
- **THEN** no row follows its last line

#### Scenario: Marking the last hunk collapses the file

- **WHEN** two of a file's three hunks are viewed and the reader marks the third
- **THEN** once the progress that follows shows the file viewed, its section collapses
- **AND** its box is checked

#### Scenario: A mixed box marks the whole file

- **WHEN** a file is partly viewed and the reader activates its box
- **THEN** every hunk of the file is viewed and folded
- **AND** its section collapses

#### Scenario: A mark from elsewhere collapses nothing

- **WHEN** the center pane and a pull-request window show the same pull request, and the reader marks the last unviewed hunk of a file in the window
- **THEN** the file's section collapses in the window
- **AND** in the center pane the hunk folds and the file's section stays expanded

#### Scenario: A changed file says how many hunks to review

- **WHEN** a file marked viewed through its box has two of its five hunks changed by a later push
- **THEN** its header says "changed since viewed · 2 hunks to review" and its box is mixed
- **AND** only those two hunks are unfolded

#### Scenario: Hunk states of another detail are not applied

- **WHEN** the progress the view holds names the head commit `abc1234` and the view shows a detail whose head commit is `def5678`
- **THEN** no hunk carries a checkbox and none is folded until progress is read for `def5678`

#### Scenario: A loaded file gets its hunk marks

- **WHEN** the reader loads a file GitHub sent without its patch
- **THEN** the view reads the pull request's review progress again
- **AND** the file's hunks carry their checkboxes

#### Scenario: An image file shows its versions on request

- **WHEN** the PR image preference is off and a GitHub pull request modifies `icons/app.png` and the reader activates its "Show image"
- **THEN** the view reads its versions through `get_pull_request_file_image` and shows them as the `diff-view` capability's *Image Comparison* requirement says
- **AND** collapsing and expanding its section reads nothing again

#### Scenario: A failed image read can be tried again

- **WHEN** the PR image preference is off and the reader activates "Show image" while GitHub's REST deadline holds until 14:05
- **THEN** no request is sent, "Show image" stays, and the view says GitHub's rate limit holds until 14:05
- **AND** the view does not read the pull request again

#### Scenario: A redirected image links to its host

- **WHEN** a BitBucket image read answers `failed` with the reason `redirected`
- **THEN** the file says BitBucket sent it from somewhere SpecForge does not follow
- **AND** its preamble carries a link to the file's diff on BitBucket

#### Scenario: A Git LFS image links to its host without a read

- **WHEN** an image file's hunks are a Git LFS pointer
- **THEN** it reads "Stored in Git LFS", offers no "Show image", and carries a link to its diff on the host
- **AND** no image read is made

#### Scenario: An image file is viewed as a whole

- **WHEN** the reader shows an image file's versions and marks it viewed
- **THEN** its box is checked, it carries no hunk checkbox, and its section collapses as any completed file's does

#### Scenario: A skipped file opens collapsed

- **WHEN** the reader opens a pull request that changes `crates/core/tests/parse.rs` while the skip patterns hold `**/tests/**`
- **THEN** that file's section is collapsed, its box unchecked, and its header says "skipped · matches `**/tests/**`" beside a Review control

#### Scenario: Reviewing a skipped file

- **WHEN** the reader activates Review on a skipped file that `**/tests/**` matches
- **THEN** the file is unviewed and included, and its header says "matches `**/tests/**`" beside a Skip control
- **AND** the header's count of files grows by one and its count of skipped files falls by one

#### Scenario: Skipping again collapses

- **WHEN** the reader has expanded an included file a pattern matches and activates its Skip
- **THEN** the file is skipped and its section collapses

#### Scenario: A skipped section the reader expanded stays expanded

- **WHEN** the reader expands a skipped file's section and a later push changes that file
- **THEN** once the new detail and its progress are read, the file is still skipped and its section stays expanded

#### Scenario: Peeking stores nothing

- **WHEN** the reader expands a skipped file's section and collapses it again
- **THEN** nothing is stored and the file is still skipped

#### Scenario: Enabled image automation uses the existing pinned reader

- **WHEN** the image preference is on and an expanded changed-image section nears the visible Files viewport
- **THEN** the shared queue reads it with the rendered commits through `get_pull_request_file_image`
- **AND** a failure leaves an explicit retry without another automatic attempt

#### Scenario: Enabled diff automation reconciles new hunks

- **WHEN** the large-diff preference is on and eligible withheld files load automatically
- **THEN** their original counts and all editor identities remain intact
- **AND** progress is reconciled for the final discovered hunk set without a read storm

#### Scenario: A ranged thread renders at its last line

- **WHEN** a current thread spans new lines 10–12 and new line 12 is rendered
- **THEN** it renders in new line 12's slot, in either layout
- **AND** its heading names new lines 10–12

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

### Requirement: Pull-Request Window Title

The title of a pull-request window SHALL be `#<number> <title> — <owner>/<repo>`, or `#<number> — <owner>/<repo>` while the pull request's title is not yet known, where the owner of a BitBucket pull request is its workspace. Every Unicode default-ignorable character and every control character SHALL be removed from the title, and the title SHALL be capped in length. It SHALL update when a detail read brings a new title.

In the desktop application the title SHALL be set when the window is built, and SHALL afterwards follow the page's title through the window builder's title-change hook, which sanitises it again and sets the native title from the Rust side, so the window needs no permission to set its own title. The hook SHALL keep the current title when the page's title sanitises to nothing or to whitespace alone, either of which would blank the titlebar, or is the shell document's own title. Otherwise every window would flash "SpecForge" between the document's parse and the view's first title. In the browser skin the title SHALL be the tab's page title.

#### Scenario: The title names the pull request

- **WHEN** a pull-request window shows GitHub pull request 42, titled "Add rate limits", in `acme/api`
- **THEN** the window's title is `#42 Add rate limits — acme/api`

#### Scenario: The title before the detail arrives

- **WHEN** the window of that pull request opens before its title is known
- **THEN** the window's title is `#42 — acme/api`

#### Scenario: Hidden and control characters never reach the title

- **WHEN** the pull request's title contains a right-to-left override (U+202E), a zero-width space (U+200B) and a newline
- **THEN** the window's title contains none of them

#### Scenario: An overlong title is capped

- **WHEN** the pull request's title is several thousand characters long
- **THEN** the window's title is cut to the cap

#### Scenario: A new title follows a read

- **WHEN** the pull request is retitled and a later detail read brings the new title
- **THEN** the window's title changes to the new one

#### Scenario: A title that would blank the titlebar is not followed

- **WHEN** a desktop pull-request window's page title becomes one that sanitises to whitespace alone, such as a zero-width space, a space and a right-to-left override
- **THEN** the window keeps the title it had

#### Scenario: The browser skin titles the tab

- **WHEN** the browser skin shows a pull request in its own tab
- **THEN** the tab's title follows the same rule

### Requirement: Pull-Request Window Geometry

Pull-request windows SHALL share one remembered size of their own, separate from the reader windows' size and held in the application settings so it survives a restart. Only the desktop-only `set_pull_request_window_size` command SHALL set it, and the web transport SHALL NOT expose that command. A resized pull-request window SHALL save its size 400 milliseconds after the resize ends, and the next pull-request window SHALL adopt it.

The size SHALL default to about $$1280 \times 860$$, wide enough for the file navigator beside a side-by-side diff. A new window SHALL be clamped to the work area of the monitor the launching window is on:

$$w = \min(w_{\text{size}},\ w_{\text{work area}}), \qquad h = \min(h_{\text{size}},\ h_{\text{work area}})$$

The window's minimum size SHALL be $$600 \times 400$$, and the setter SHALL floor what it stores at the same size. A pull-request window that opens while another pull-request window is visible SHALL be offset from it, and reader windows SHALL NOT count for that offset.

Geometry SHALL NOT be remembered per pull request: pull-request windows SHALL be excluded from the persisted window state, so no per-pull-request entry accumulates.

#### Scenario: The first window fits a side-by-side diff

- **WHEN** a pull-request window opens with no remembered size, on a monitor whose work area exceeds $$1280 \times 860$$
- **THEN** it opens at about $$1280 \times 860$$

#### Scenario: A small work area clamps the window

- **WHEN** the remembered size is $$1280 \times 860$$ and the launching window's monitor has a work area of $$1024 \times 700$$
- **THEN** the new pull-request window opens no larger than $$1024 \times 700$$

#### Scenario: A resize sets the size for the next window and survives a restart

- **WHEN** the user resizes a pull-request window, quits SpecForge, relaunches it and opens a pull-request window
- **THEN** the new window opens at the resized dimensions
- **AND** the size was saved 400 milliseconds after the resize ended, not while it was in progress

#### Scenario: Reader windows keep their own size

- **WHEN** the user resizes a pull-request window and then opens a reader window
- **THEN** the reader window opens at the reader windows' remembered size, unchanged

#### Scenario: The size has a floor

- **WHEN** `set_pull_request_window_size` is asked to store $$300 \times 200$$
- **THEN** it stores $$600 \times 400$$
- **AND** no pull-request window can be resized below $$600 \times 400$$

#### Scenario: A second window is offset from the first

- **WHEN** a pull-request window is visible and the user opens one for a different pull request
- **THEN** the new window is offset from the visible one rather than placed exactly over it

#### Scenario: Many pull requests accumulate no window state

- **WHEN** the user has opened pull-request windows for many pull requests over time
- **THEN** the persisted window state contains no entry for any of them

#### Scenario: The web transport cannot set the size

- **WHEN** `set_pull_request_window_size` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command

### Requirement: Pull-Request Window Permissions

The pull-request window SHALL hold only the permissions it uses, and SHALL add two backstops to the untrusted-content handling every window applies (see *Pull-Request Content Is Untrusted*): a narrow capability and a content-security policy.

**Capability.** In the desktop application, one capability SHALL match the `pull-request-*` windows. Its plugin permissions SHALL be exactly `core:event:allow-listen`, `core:event:allow-unlisten` and `core:window:allow-close`; it SHALL grant no dialog, autostart, notification, menu or tray plugin permission. The main, reader and image capabilities SHALL NOT match a pull-request window. Its application-command permissions SHALL include only the pull-request reads, local review-progress operations, checked link/window operations and review-action operations the window uses (see the *Application Commands Are Granted Per Window Kind* requirement in the `pull-request-actions` capability), plus the read-only `get_pr_content_loading` and checked `get_pull_request_content_image` commands. It SHALL NOT grant `set_pr_content_loading`, workspace/settings mutation or main-, reader- or image-only commands. The window SHALL save its size through its permitted application command and have its title set from the Rust side, so it needs no other window permission.

**Navigation guard.** The window SHALL install the same navigation guard as the main and reader windows: only the application's own origin, and in a development build its development server, SHALL load in it, so a link the webview activates itself never loads another page in the window.

**Content-security policy.** On both hosts, before the window renders anything, its page's `head` SHALL carry a content-security policy of `img-src 'self' data: blob:; font-src 'self' data:; media-src 'none'; object-src 'none'`, in place before any fetch it governs starts. The policy SHALL be installed only for a pull-request window, never for the main window or a reader window. Enabling automatic images SHALL NOT broaden this policy: accepted embedded previews SHALL render from checked service bytes and object URLs, not remote DOM image URLs.

#### Scenario: The capability grants only what the window uses

- **WHEN** the desktop application's capabilities are inspected
- **THEN** the capability matching `pull-request-*` windows grants exactly the three named plugin permissions plus its explicit pull-request application-command allowlist
- **AND** no capability granting the dialog, autostart or notification plugin matches a `pull-request-` window

#### Scenario: The narrow capability is enough

- **WHEN** a pull-request window is opened on a cold start of the desktop application
- **THEN** it loads, reads and reviews its pull request, receives the native events it listens for, and closes on Escape

#### Scenario: An unrelated application command is refused

- **WHEN** a pull-request window invokes a workspace-registration, settings-credential or reader-only command directly
- **THEN** Tauri refuses it before the handler runs

#### Scenario: A link the webview follows itself does not load

- **WHEN** a navigation to an external page is attempted in a pull-request window by a path that bypasses the view's link handling, such as the webview's native context menu
- **THEN** the window does not load that page

#### Scenario: The policy is in place before anything renders

- **WHEN** a pull-request window renders its first content, on either host
- **THEN** its page's `head` already carries the content-security policy
- **AND** the window's own bundled fonts and icons still load

#### Scenario: Only the pull-request window carries the policy

- **WHEN** the main window and a reader window are loaded
- **THEN** neither page's `head` carries a content-security policy, and no policy governs what either loads; in the browser skin their only policy is the served shell's `frame-ancestors 'none'` (see the *Localhost Trust Boundary* requirement in the `web-ui` capability)

#### Scenario: The policy refuses a remote image

- **WHEN** an element requesting an image from a remote host appears in a pull-request window's page
- **THEN** the image is not fetched

#### Scenario: PR windows read preferences but cannot change them

- **WHEN** a detached PR window invokes the loading getter and then the loading setter
- **THEN** the getter is permitted and the setter is refused before its handler runs

#### Scenario: Checked previews need no wider CSP

- **WHEN** automatic images are enabled in a detached PR window
- **THEN** a supported embedded image can render from the checked read's object URL
- **AND** remote DOM image requests remain blocked

### Requirement: Provider Enabled Flags Stay Current

Every root that resolves pull-request addresses, the main window's application and the pull-request window's root, SHALL read each provider's enabled flag from `get_github_config` and `get_bitbucket_config` when it mounts, and SHALL keep it current through a `pull-request-provider-changed` notice carrying the provider and its enabled flag. The application service SHALL raise that notice whenever a provider's enabled flag is set, on the same service-owned broadcast as `review-progress-changed` (see *Review Progress*), so it reaches every window and every tab that one service serves, including a tab served by the desktop's embedded server. The notice SHALL NOT be emitted directly by the command that sets the flag, which would reach only that command's own transport, and SHALL NOT be a variant of the cache-event stream.

#### Scenario: A root reads the flags when it mounts

- **WHEN** a pull-request window opens
- **THEN** it reads both providers' enabled flags
- **AND** it shows "Loading…" rather than an outcome until it has them

#### Scenario: Switching a provider off reaches the center pane

- **WHEN** the center pane shows a BitBucket pull request and the user switches BitBucket off in Settings
- **THEN** the main window receives `pull-request-provider-changed` for BitBucket with the flag off
- **AND** the pull request's address resolves to the provider-off notice

#### Scenario: A flag set from a browser tab reaches the desktop

- **WHEN** a browser tab served by the desktop's embedded server switches GitHub off
- **THEN** the desktop main window and every open pull-request window receive the notice
- **AND** a pull-request window showing a GitHub pull request shows the provider-off notice

### Requirement: Detail Reads Are Scoped to the Snapshot

A pull request's **reference** SHALL be its provider, its owner (a GitHub owner or a BitBucket workspace), its repository and its number. Two references SHALL be equal when their providers and numbers are equal and their owners and repositories are equal ignoring ASCII case. The commands that read a pull request's detail, its withheld files and its review progress SHALL take a reference, and no new command SHALL identify a pull request by a URL.

`get_pull_request_detail(reference, manual, cachedOnly)`, where `manual` says only whether the read is a manual refresh and `cachedOnly` asks only for what the cache holds, neither reaching a request, SHALL look the reference up in its provider's current snapshot, fresh or stale, for a row with an equal reference and a non-empty URL, and SHALL take the repository, the number and the URL from that row. Nothing the caller supplies SHALL reach a request beyond the reference itself, and no URL from a frontend SHALL reach a provider request. A detail read therefore spends the credential only on pull requests the account already lists: on GitHub those it authored or whose review is requested from it, and on BitBucket those it authored. A detail read SHALL never write, SHALL follow no redirect, and SHALL never return the credential.

**The cache.** The service SHALL keep the last detail of each pull request in memory only, keyed by reference, holding at most 32 and dropping the least recently used. A view reopened while its pull request's detail is cached SHALL paint that detail at once whenever the service answers without a request: to a `cachedOnly` call, which SHALL answer from the cache alone, with the cached detail and its read time or with none, whatever the detail's age; under the freshness rule below; because the pull request is no longer listed; or because a deadline or the budget holds, in which case the answer SHALL carry the cached detail beside the time a read becomes possible (see *Shared Backoff and Detail Budget*). When the service reads instead, the view SHALL paint the detail that read returns. When a reference is not listed, the service SHALL answer with its cached detail, marked "no longer listed", while its provider stays enabled, and with no detail when none is cached, which the view reports as not in its provider's list. A reference that is not listed SHALL cause no request.

**Freshness.** A view SHALL ask for a read only when it opens, in either presentation; when its provider's snapshot announcement shows that the pull request's row changed its updated time or, on GitHub, its checks or its count of unresolved conversations, or is the first announcement after the time a deferral named (see *Shared Backoff and Detail Budget*); when the service answers `changed` for a withheld file the view asked for, as **Withheld files** below says; and on a manual refresh. It SHALL NOT read on a timer. The service SHALL answer from the cache, with no request, while the cached detail is under 60 seconds old and the row is unchanged since it was read. A manual refresh SHALL bypass that rule unless a manual refresh of the same pull request sent a read less than 30 seconds before, $$\text{lastManualRead}$$ being when one last did:

$$\text{fromCache} \iff \text{age} < 60\,\text{s} \;\wedge\; \text{row unchanged} \;\wedge\; \neg\bigl(\text{manual} \;\wedge\; \text{now} - \text{lastManualRead} \ge 30\,\text{s}\bigr)$$

At most one read per pull request SHALL be in flight, whichever presentation asks for it: a caller that asks for a pull request whose read is in flight SHALL receive that read's outcome rather than start another.

**Credential changes.** Disabling a provider, or saving a credential for it, SHALL drop that provider's cached details at once and advance its credential generation. A read SHALL record the generation it started under, and before each of its requests SHALL check that the generation is unchanged and the provider still enabled. A read that finds either changed SHALL send nothing more, and its result SHALL be neither cached nor returned. While a provider is disabled, every read of its pull requests SHALL refuse without content.

**Withheld files.** `get_pull_request_file(reference, path, head, base)` SHALL name the head and base commits the view rendered, and SHALL answer with one of three outcomes:

- `file`, carrying the file;
- `changed`, when no detail is cached, either commit differs from the cached detail's, or no file of the cached detail has that path, after which the view reads the pull request again;
- `failed`, carrying a reason (`deferred` with the time a load becomes possible, `unauthenticated`, `unavailable`, `refused` or `transient`), when the file could not be read, after which the view does not read again.

A file the budgets withheld SHALL be returned from the cached detail with no request. A file GitHub sent without its patch SHALL be read from GitHub the first time it is asked for, as *GitHub Detail Reads* says. Its hunks, or its too-large or binary state, SHALL then be kept with the cached detail, so a later ask sends nothing. That **file read** SHALL be governed as a detail read is:

- it is admitted, deferred and counted as *Shared Backoff and Detail Budget* says;
- it sends only while the provider is enabled under the credential generation it started with;
- what it read is kept only under that same check.

A deferred file read SHALL send nothing. While a provider is disabled, `get_pull_request_file` SHALL answer `failed` with the reason `refused` for its pull requests.

**Transports.** `get_pull_request_detail` and `get_pull_request_file` SHALL be served on both the desktop and the web transport.

#### Scenario: A listed pull request is read through its row

- **WHEN** the view asks for GitHub pull request 42 of `ACME/Api`, and the snapshot lists it as `acme/api`
- **THEN** the read's requests name `acme/api` and number 42, as the row spells them

#### Scenario: A pull request outside the snapshot spends nothing

- **WHEN** `get_pull_request_detail` is invoked, over either transport, with a reference to a pull request that is in no snapshot and has no cached detail
- **THEN** no request is sent to the provider
- **AND** no detail is returned, and the view reports that the pull request is not in its provider's list

#### Scenario: A pull request that left the list keeps its last detail

- **WHEN** a pull request whose detail is cached is merged and leaves its provider's snapshot
- **THEN** its view keeps showing that detail, marked "no longer listed"
- **AND** no request is sent for it

#### Scenario: The cache keeps the 32 most recently used

- **WHEN** details for 32 pull requests are cached and a 33rd pull request is read
- **THEN** the least recently used detail is dropped and the other 31 are kept

#### Scenario: A quick reopen sends nothing

- **WHEN** a pull request's detail was read 20 seconds ago, its row is unchanged, and the user reopens its view
- **THEN** the view paints the cached detail at once
- **AND** no request is sent

#### Scenario: A changed row brings a read

- **WHEN** a view is open and its provider's snapshot announcement shows that the row's checks changed
- **THEN** the view asks for a read
- **AND** the service reads the pull request again, as far as *Shared Backoff and Detail Budget* allows

#### Scenario: Manual refreshes are bounded per pull request

- **WHEN** the user refreshes a pull request manually, then refreshes it again 10 seconds later with its row unchanged
- **THEN** the first refresh reads from the provider
- **AND** the second is answered from the cache with no request

#### Scenario: A manual read of a stale entry starts the bound

- **WHEN** a pull request's cached detail is 70 seconds old, and the user refreshes it manually, then again 10 seconds later with its row unchanged
- **THEN** the first refresh reads from the provider
- **AND** the second is answered from the cache with no request

#### Scenario: A cache-only call answers whatever the entry's age

- **WHEN** a view opens a pull request whose detail was read five minutes ago, and asks with `cachedOnly`
- **THEN** the service answers with that detail and its read time, and sends no request
- **AND** the view paints it at once, then asks for a read under the freshness rule

#### Scenario: An idle view does not poll

- **WHEN** a view stays open for ten minutes with no change to its row and no manual refresh
- **THEN** no detail request is sent for it after its first read

#### Scenario: Two presentations share one read

- **WHEN** the center pane and the pull-request window ask for the same pull request at the same moment
- **THEN** at most one read of it is in flight
- **AND** both presentations receive that read's outcome

#### Scenario: A credential saved mid-read discards the read

- **WHEN** a BitBucket read is between two of its requests and the user saves a BitBucket credential
- **THEN** the read sends no further request
- **AND** its result is neither cached nor returned
- **AND** BitBucket's cached details are dropped at once

#### Scenario: A disabled provider serves nothing

- **WHEN** the user disables GitHub while a GitHub pull request's detail is cached
- **THEN** the cached detail is dropped
- **AND** `get_pull_request_detail` refuses without content for every GitHub reference while GitHub stays disabled

#### Scenario: A withheld file is served from the cache

- **WHEN** the view asks for a withheld file, naming the head and base commits it rendered
- **THEN** the file's hunks are returned from the cached detail with no request

#### Scenario: A withheld-file request after a push is refused

- **WHEN** the view asks for a withheld file naming a head commit that differs from the cached detail's, because a push has been read since
- **THEN** the service answers `changed`
- **AND** the view re-reads the pull request

#### Scenario: A file read is read once and kept

- **WHEN** the view asks twice for a file GitHub sent without its patch, naming the commits it rendered
- **THEN** the first ask reads it from GitHub and answers `file` with its hunks
- **AND** the second answers the same file from the cached detail with no request

#### Scenario: A file read counts against the budget

- **WHEN** GitHub's hourly detail budget has room for one more request and the view loads a file GitHub sent without its patch
- **THEN** the file read sends at most that one request, and is then deferred
- **AND** the service answers `failed` with the reason `deferred` and the time the budget next has room

#### Scenario: The browser skin reads detail

- **WHEN** the browser skin sends `get_pull_request_detail` for a listed pull request
- **THEN** the web transport dispatches it and returns the detail the desktop application would receive

### Requirement: GitHub Detail Reads

A GitHub detail read SHALL send only these requests, each to `api.github.com`:

1. one `POST` to `https://api.github.com/graphql` carrying a detail query fixed at compile time: a read-only `query` operation, never a mutation or subscription, byte-identical on every read. Its only variables SHALL be the owner, repository name and number taken from the matched row, carried in GraphQL's `variables` and never interpolated into the query's text. Among the pull request's other fields, the query SHALL read its submitted reviews in the `APPROVED`, `CHANGES_REQUESTED`, `COMMENTED` and `DISMISSED` states only, and each review-thread comment's state, so that nothing of the account's own pending review, which nobody else can see, is shown; each review thread's and comment's id; each thread's path, lines, `diffSide` and `startDiffSide`; whether each comment and review is minimised, and why; and the total number of changed files.
2. `GET https://api.github.com/repos/{owner}/{name}/pulls/{number}/files?per_page=50&page=n`, for at most twenty pages, which is a thousand files. Pages SHALL be requested in order. The read SHALL stop at the first of these three points:
   - after the last page that the query's total number of changed files $$n$$ calls for, which is page $$\lceil n/50 \rceil$$ and never before page 1;
   - after the twentieth page;
   - after a page holding fewer than 50 entries.

   When the query's reply carries no total, only the last two bounds SHALL apply. Files beyond the thousandth SHALL be counted rather than listed, and the view SHALL say how many there are, with a pointer to the provider's page. A read that reuses the cached files SHALL send no files GET (see *Detail Re-reads Reuse Unchanged Files*).

$$\text{requests per read} = 1 + p_{\text{files}}, \qquad p_{\text{files}} = 0 \text{ on reuse, otherwise } p_{\text{files}} \le \min\!\left(\max\!\left(\left\lceil \tfrac{n}{50} \right\rceil, 1\right), 20\right)$$

A **file read** loads one file GitHub sent without its patch (see *Detail Reads Are Scoped to the Snapshot*). It SHALL send only these requests, each a `GET` to `api.github.com`, its commits and path taken from the cached detail:

3. `GET https://api.github.com/repos/{owner}/{name}/compare/{base}...{head}?per_page=1`, naming the cached detail's base and head commits, for `merge_base_commit.sha`: the commit GitHub diffs the pull request against. It SHALL be sent at most once per cached detail's head and base commits. The merge base SHALL be kept with the detail. A new read of the pull request SHALL drop it when that read reports a different head or base commit. A read that reports the same commits under the same credential generation SHALL keep it (see *Detail Re-reads Reuse Unchanged Files*).
4. `GET https://api.github.com/repos/{owner}/{name}/contents/{path}?ref={commit}`, with the media type `application/vnd.github.raw`. One request reads the file's old path at the merge base, unless the file was added. Another reads its new path at the head commit, unless it was deleted. Each path segment SHALL be percent-encoded.

$$\text{requests per file read} \le 1 + 2$$

An **image read** (see *Pull-Request Image Reads*) SHALL send only requests 3 and 4, for the image file's old path at the merge base and its new path at the head. It shares the merge base a file read keeps with the detail, and it never diffs its versions.

The two versions SHALL be diffed locally, line by line, into hunks with three lines of context, an added file against an empty old version and a deleted file against an empty new one. A version without a final newline SHALL carry the no-newline flag on its last line. Each version SHALL be read to at most 8 MiB. Past that, or when the diff's text passes 8 MiB, the file SHALL be too large to preview. A version holding a NUL byte, or one that is not valid UTF-8, SHALL make the file binary. The file SHALL keep the counts its files entry reported, whatever the local diff counts.

**Pending comments.** A review-thread comment whose state is `PENDING` SHALL be dropped before the detail is cached or returned, and a thread left with no comment SHALL NOT be shown.

**Files.** Each files entry SHALL become a file of the `diff-view` model: its paths from `filename` and `previous_filename`, its counts from its own fields, no file modes, and its hunks parsed from its `patch` as a per-file patch without a file header. Its status SHALL map explicitly; GitHub reports a mode-only change as `modified`, with no patch and no counted lines.

| GitHub status | Model status |
|---|---|
| `added` | Added |
| `removed` | Deleted |
| `modified` | Modified |
| `renamed` | Renamed, with no similarity |
| `copied` | Copied, with no similarity |
| `changed` | TypeChanged (git's `T`) |
| `unchanged` | Modified, with no textual change |

An entry without a `patch` SHALL be withheld, to be loaded by a file read, when it has added or removed lines. Otherwise it SHALL be a file with no hunks, shown by its status alone, because GitHub does not say whether it is a rename or type change without content changes, a mode-only change, or a binary or empty file; it SHALL never be called too large or binary. Such a file that is an image file (see the *Image Comparison* requirement in the `diff-view` capability) SHALL show its versions on request instead (see *Pull-Request Image Reads*), still called neither too large nor binary. The line and byte budgets SHALL then be applied.

**Replies.** Every detail request SHALL follow no redirect and SHALL carry the token only in its `Authorization` header (see the *GitHub Privacy and Safety* requirement in the `github-pull-requests` capability). Replies SHALL be classified by the status half of the *GitHub Failure Classification* requirement in the `github-pull-requests` capability: a 401, and a 403 without a rate-limit signal, SHALL be unauthenticated; a 403 with a rate-limit signal, and a 429, SHALL be rate-limited, setting a deadline by that requirement's delay formula (see *Shared Backoff and Detail Budget*). The query's reply SHALL follow the poller's GraphQL rules: an error of type `RATE_LIMITED` SHALL be rate-limited, and no data with an error of type `INSUFFICIENT_SCOPES` SHALL be unauthenticated; otherwise `data.repository.pullRequest` SHALL be read. While `data` is present, a null `repository` or a null `pullRequest` SHALL be unavailable. A null or absent `data` is GitHub's answer to an execution failure such as a timeout, so it SHALL be transient. A files page SHALL be read as a JSON array. Unlike the poller, a redirect or a 404 on a files GET SHALL be unavailable for that pull request rather than transient, so a moved or deleted repository is reported instead of retried. A file read's GETs SHALL be classified as a files GET is, with three additions:

- a rate-limited reply sets the deadlines a files GET's would;
- a redirect or a 404 makes the file unavailable;
- a compare reply SHALL be read as a JSON object whose `merge_base_commit.sha` is a 40-character hexadecimal commit, and anything else in a 2xx compare reply SHALL be transient. Any other reply, a transport error, a redirect on the query or any other non-success status, SHALL be transient.

#### Scenario: The detail query cannot write and does not vary

- **WHEN** the detail queries sent for two different pull requests are inspected
- **THEN** their text is byte-identical, a `query` operation containing no `mutation` or `subscription`
- **AND** only their `variables` differ, each carrying its matched row's owner, repository name and number

#### Scenario: The account's pending review is never shown

- **WHEN** the account has started a review on the pull request and not submitted it
- **THEN** that review appears nowhere in the view
- **AND** none of its inline comments appears above any file's diff

#### Scenario: File pages stop at a thousand files

- **WHEN** a pull request changes 1,200 files
- **THEN** twenty pages of 50 files are requested, and no twenty-first
- **AND** the view lists 1,000 files and says that 200 more are not listed, pointing to the provider's page

#### Scenario: An exact multiple of fifty sends no empty page

- **WHEN** a pull request with no cached detail changes 100 files and its query reports a total of 100
- **THEN** two files pages are requested, and no third

#### Scenario: A short page still ends the list

- **WHEN** the query reports a total of 120 changed files, and the second files page holds 30 entries
- **THEN** no third page is requested

#### Scenario: A re-read of the same commits sends only the query

- **WHEN** a 300-file pull request's detail is cached, and a new comment brings a read whose query reports the same `headRefOid` and `baseRefOid`, and a `files.totalCount` of 300, under the same credential generation
- **THEN** the read sends the detail query and no files GET, spending one request of the hourly detail budget
- **AND** the view shows the new comment beside the same 300 files

#### Scenario: Statuses map explicitly

- **WHEN** a files page reports one entry as `changed` and another as `unchanged`
- **THEN** the first is a type change and the second is modified, with no textual change

#### Scenario: A patchless file is never mislabelled

- **WHEN** a files entry for `bin/run.sh` has no `patch` and reports no added or removed lines
- **THEN** the file is shown by its status alone, with no hunks
- **AND** it is called neither too large nor binary

#### Scenario: A patchless image shows its versions on request

- **WHEN** a files entry for `icons/app.png` has no `patch` and reports no added or removed lines
- **THEN** the file shows "Show image" rather than "No textual changes"
- **AND** it is called neither too large nor binary

#### Scenario: A patchless file with lines is too large

- **WHEN** a files entry has no `patch` and reports 4,000 added lines, and the file's new version is 9 MiB
- **THEN** the file arrives withheld, and once loaded it is too large to preview and keeps its counts

#### Scenario: A patchless file with lines is read on request

- **WHEN** the reader loads a modified file GitHub sent without its patch, for the first time since the pull request was read, and no file read or image read has learned the merge base of the cached detail's head and base commits
- **THEN** the file read sends the compare GET, then the contents GET of its old path at the merge base, then of its new path at the head commit
- **AND** the file shows the local diff of the two versions

#### Scenario: The merge base is read once per detail

- **WHEN** the reader loads a second file GitHub sent without its patch, from the same cached detail
- **THEN** its file read sends only the two contents GETs

#### Scenario: An added file reads only its new version

- **WHEN** the reader loads an added file GitHub sent without its patch
- **THEN** no contents GET is sent for the merge base, and every line of the file shows as added

#### Scenario: A version that is not text is binary

- **WHEN** one version of a loaded file holds a NUL byte
- **THEN** the file is binary, and no hunks are shown

#### Scenario: A rate-limited file read sets the REST deadline

- **WHEN** GitHub answers a file read's contents GET with a 429 that reports no secondary limit
- **THEN** the REST deadline is set by the delay formula, and the file read answers `failed` with the reason `deferred`

#### Scenario: A moved or deleted repository is reported, not retried

- **WHEN** a files GET answers 404, or answers with a redirect
- **THEN** the redirect is not followed and the read is unavailable for that pull request

#### Scenario: A missing pull request is unavailable

- **WHEN** the query's reply carries a null `data.repository.pullRequest`
- **THEN** the read is unavailable for that pull request

#### Scenario: A missing scope is a credential problem

- **WHEN** the query's reply carries no data and an error of type `INSUFFICIENT_SCOPES`
- **THEN** the read is unauthenticated

### Requirement: BitBucket Detail Reads

A BitBucket detail read SHALL send only these GETs, each to `api.bitbucket.org`, none following a redirect, and each carrying the credential only in its `Authorization` header:

1. `/2.0/repositories/{workspace}/{repo}/pullrequests/{id}`, for the description, author, branches and commits, participants, and the `links.diff` and `links.diffstat` URLs;
2. the diffstat, at `links.diffstat`, for counts, and for the status and rename of every file the diff does not reach, up to ten pages;
3. the diff, at `links.diff`: raw unified text, parsed by the `diff-view` model's unified-diff parser and read up to 8 MiB. Each parsed file SHALL keep the status, paths and modes its diff text gives, since the diffstat has no mode-only or type-change status, and SHALL take its counts from the diffstat entry for its path. Files past that ceiling SHALL be too large to preview and SHALL take their status, rename and counts from the diffstat, and the line and byte budgets SHALL then be applied;
4. `/2.0/repositories/{workspace}/{repo}/pullrequests/{id}/comments?pagelen=100`, up to ten pages, for general comments; inline comments, each with its path and its old-side line `inline.from` or new-side line `inline.to`, with `start_from` and `start_to` for a range; replies; resolution; and the deleted flag;
5. `/2.0/repositories/{workspace}/{repo}/pullrequests/{id}/statuses`, for build statuses.

A read SHALL NOT send requests 2 and 3 when it reuses the cached files. It reuses them only under the conditions *Detail Re-reads Reuse Unchanged Files* sets, which on BitBucket include that the payload of request 1 reports the cached detail's source and destination commits and names the `links.diff` and `links.diffstat` the cached detail was read by. The links SHALL be checked as the paragraph below says before the reuse check is made, so a payload whose links may not be followed is unavailable whether or not the files would be reused.

$$\text{requests per read} = \begin{cases} 2 + p_{\text{comments}} & \text{on reuse} \\ 3 + p_{\text{diffstat}} + p_{\text{comments}} & \text{otherwise} \end{cases} \qquad 1 \le p_{\text{diffstat}},\ p_{\text{comments}} \le 10$$

The read SHALL NOT request the pull-request-scoped `/diff` or `/diffstat` endpoints, which answer with a redirect; the payload's links name the destination directly. A link taken from a payload, a page's `next` link included, SHALL be followed only when it parses as an `https` URL whose host is exactly `api.bitbucket.org`, with no user information, no explicit port, and a path under `/2.0/`. Any other link SHALL NOT be requested.

**Replies.**

- A 401, or a 403 on any detail GET, SHALL be unauthenticated and SHALL point to Settings, since a 403 means the token lacks a scope the read needs.
- A 429 SHALL set the shared deadline by the poller's rule: its `Retry-After`, else 300 seconds, and never more than an hour (see *Shared Backoff and Detail Budget*).
- Unlike the poller, a redirect or a 404 SHALL be unavailable for that pull request.
- A payload that lacks its `links.diff` or `links.diffstat`, or names one this read would not follow, SHALL be unavailable.
- A successful reply whose body cannot be read as the JSON its request expects SHALL be transient, as on GitHub.
- A transport error or any other status SHALL be transient.

#### Scenario: A read sends its five GETs

- **WHEN** a listed BitBucket pull request whose diffstat and comments each fit one page is read, with no cached detail of the same commits and links
- **THEN** exactly five GETs are sent, all to `api.bitbucket.org`

#### Scenario: A re-read of the same commits sends three GETs

- **WHEN** a BitBucket pull request's detail is cached, and a build status change brings a read under the same credential generation whose payload reports the same source and destination commits and the same `links.diff` and `links.diffstat`, each naming those commits as BitBucket writes them (`…:{source}%0D{destination}`, compared case-insensitively), with comments that fit one page
- **THEN** exactly three GETs are sent: the pull request, its comments and its statuses
- **AND** neither the diffstat nor the diff is requested, and the view shows the new status beside the cached files

#### Scenario: A foreign payload link is not followed

- **WHEN** the pull request's `links.diff` names a host other than `api.bitbucket.org`, user information, an explicit port, or a path outside `/2.0/`
- **THEN** no request is sent to it

#### Scenario: A huge diff stops at its ceiling

- **WHEN** a pull request's diff text exceeds 8 MiB
- **THEN** no more than 8 MiB of it is read
- **AND** each file past the ceiling is too large to preview and keeps its diffstat counts

#### Scenario: Pagination is capped

- **WHEN** a pull request's comments span fourteen pages
- **THEN** ten pages are requested, and no eleventh

#### Scenario: Inline comments carry their side

- **WHEN** an inline comment carries `inline.from` 30
- **THEN** its thread names the old side and line 30

#### Scenario: A token without a needed scope is a credential problem

- **WHEN** the diffstat GET answers 403
- **THEN** the read is unauthenticated and the view points to Settings

#### Scenario: A redirect is reported rather than followed

- **WHEN** any detail GET answers with a redirect
- **THEN** the redirect is not followed, the credential is sent nowhere else, and the read is unavailable for that pull request

#### Scenario: A rate limit sets the shared deadline

- **WHEN** a detail GET answers 429 with no `Retry-After`
- **THEN** BitBucket's shared deadline is set 300 seconds ahead
- **AND** neither the poller nor a detail read sends a BitBucket request before it passes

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

### Requirement: Review Progress

The view SHALL let the reader mark each file, and each hunk of a file, viewed and unmark it, and SHALL let the reader include in the review a file the skip patterns would skip (see *Review Skip Patterns*), and SHALL keep that progress on this machine only. Progress SHALL NOT be sent to either host, and SpecForge SHALL NOT write GitHub's own viewed state, which would be an action on the pull request.

**Storage.** Progress SHALL live in `review-progress.json` in the shared configuration directory, owned by the application service as the activity log is, created on the first mark and written atomically. It SHALL be keyed by the canonical reference: the provider, the owner and repository in lowercase, and the number. Each entry SHALL hold the head commit at the last mark (`lastMarkedHead`), the key of each marked file by its path, the keys of each file's viewed hunks by its path (`hunks`, left out while it is empty), the paths of the files the reader included in the review (`included`, left out while it is empty), and when the entry was last touched (`touchedAt`). An entry without `hunks`, as every entry written before hunk marks is, SHALL read as one with none, and an entry without `included`, as every entry written before skip patterns is, SHALL read as one that includes nothing.

**Marking.** `set_file_viewed(reference, path, viewed, head, base)` SHALL name the head and base commits the view rendered: GitHub's head and base commit ids, or BitBucket's source and destination commits. It SHALL refuse when the reference has no cached detail, when the path is not among that detail's files, or when either commit differs from the cached detail's, since a retarget changes patches without a push just as a push does. `set_hunk_viewed(reference, path, hunk, viewed, head, base)` SHALL name one hunk by its index among the file's hunks, counted from zero in the order the view renders them. It SHALL be refused in every case `set_file_viewed` is, when the file's hunks are not known (see *Keys*), and when the index is past the file's last hunk. An unmark of either kind SHALL never create an entry.

**Including.** `set_file_included(reference, path, included, head, base)` SHALL add the path to the entry's `included`, or remove it from them. It SHALL be refused in every case `set_file_viewed` is. Removing a path SHALL never create an entry. Including is kept by path, never by key, so no push or retarget undoes it. Including or excluding SHALL change no file or hunk key and SHALL NOT advance `lastMarkedHead`.

Every stored mark or unmark, of a file or of one of its hunks, SHALL also add the file's path to `included` when a skip pattern matches the file. A reader who has marked or unmarked a file has taken it into the review, so unmarking it leaves it unviewed rather than skipped again.

**Keys.** The service SHALL compute each file's key and each hunk's key itself, and no caller SHALL supply one:

$$\text{key}(f) = \begin{cases} \text{SHA-256}\bigl(\text{patch}(f)\bigr) & \text{when } f \text{ has patch text} \\ \bigl(\text{sha}(f),\ \text{status}(f),\ \text{previous}(f),\ \text{base branch}\bigr) & \text{else when GitHub gives } f \text{ a blob sha} \\ \bigl(\text{head commit},\ \text{base branch}\bigr) & \text{otherwise} \end{cases}$$

- A file with patch text, including one the budgets withheld, whose patch sits in the cached detail, SHALL be keyed by the hex-encoded SHA-256 of its patch bytes, never by a non-cryptographic or shortened hash, since the author controls the patch and keys persist across runs and toolchains.
- A file without patch text, whether binary, too large, or a GitHub entry with no `patch`, SHALL be keyed by GitHub's blob `sha` together with its status, its previous filename and the base branch's name, when GitHub gives a `sha`.
- Any other file, which includes every BitBucket file without patch text, SHALL be keyed by the head commit and the base branch's name. Any push or retarget then flags it changed since viewed, and the view SHALL say why.

A file's hunks are **known** when the cached detail holds their digests and the file has at least one hunk. That is a file with patch text, shown or withheld, from the detail read, and a file GitHub sent without its patch once a file read of it has been kept. A hunk's key SHALL be computed from its **body**: the bytes from just after its `@@` header line to the end of its last line, each line's marker and newline and any `\ No newline at end of file` line included. The bytes SHALL be exactly as the provider sent them, or as the local diff of a file read wrote them. The header, with its line ranges and its section heading, SHALL take no part, so a hunk whose lines a push leaves alone keeps its key wherever it moves. Identical bodies in one file SHALL be numbered in order, so marking one never marks another:

$$\text{key}(h_i) = \bigl(\text{SHA-256}(\text{body}(h_i)),\ n_i\bigr) \qquad n_i = \bigl|\{\, j \le i : \text{body}(h_j) = \text{body}(h_i) \,\}\bigr|$$

The digest SHALL be the full, hex-encoded SHA-256 of the bytes as received, never of decoded text and never shortened, for the file key's reasons.

**Writes.** For a file with current key $$k$$, stored key $$S_f$$ and stored hunk keys $$S_h$$, a hunk $$h$$ SHALL be viewed when $$S_f = k$$ or $$\text{key}(h) \in S_h$$. Let $$H$$ be the file's current hunks and $$V$$ the keys of those that are viewed. Each write SHALL replace both stored values:

| Write | Stored hunk keys after it | Stored file key after it |
|---|---|---|
| mark the file | every current hunk's key when its hunks are known, else $$S_h$$ unchanged | $$k$$ |
| unmark the file | none | none |
| mark hunk $$h$$ | $$V \cup \{\text{key}(h)\}$$ | $$k$$ when that covers every hunk of $$H$$, else $$S_f$$ unchanged |
| unmark hunk $$h$$ | $$V \setminus \{\text{key}(h)\}$$ | none |

After any write to a file whose hunks are known, no stored hunk key of that file matches none of its current hunks.

**States.** A file's state SHALL be derived from its keys, its inclusion and the skip patterns alone:

$$\text{state}(f) = \begin{cases} \text{viewed} & S_f = k \;\lor\; \bigl(H \text{ known} \wedge \forall h \in H:\ \text{viewed}(h)\bigr) \\ \text{changed since viewed} & \text{else when } S_f \text{ is stored} \\ \text{partly viewed} & \text{else when } \bigl(H \text{ known} \wedge \exists h \in H:\ \text{viewed}(h)\bigr) \lor \bigl(H \text{ not known} \wedge S_h \ne \emptyset\bigr) \\ \text{skipped} & \text{else when } \text{match}(f) \ne \bot \wedge \text{path}(f) \notin I \\ \text{unviewed} & \text{otherwise} \end{cases}$$

where $$I$$ is the entry's included paths and $$\text{match}(f)$$ is the first skip pattern that matches the file, or $$\bot$$ when none does (see *Review Skip Patterns*). The reader's marks therefore always come first: a file with any stored mark keeps the state those marks give it, whether or not a pattern matches it. A skipped file has nothing stored, so a push or a retarget never makes it changed since viewed. Each file's progress SHALL carry the pattern that matches it, whether or not the file is skipped, whether its path is included, and a separate `generated` flag, set when the base commit's root `.gitattributes` marks the file generated (see *Generated Files Are Collapsed*). The flag SHALL take no part in the state or in the counts: a generated file is a file to view like any other.

The view's header SHALL show "n of m files viewed", how many files are skipped when any are, and how many files are changed since viewed, counted from these states. Skipped files SHALL be left out of the files the header counts, never counted as viewed:

$$m = |F| - s \qquad s = \bigl|\{\, f \in F : \text{state}(f) = \text{skipped} \,\}\bigr|$$

where $$F$$ is the cached detail's files. A partly viewed file counts in neither viewed nor changed since viewed. `lastMarkedHead` SHALL advance only when a file or a hunk is marked, and SHALL only date that count ("since you last marked, at `abc1234`").

**Reading.** `get_review_progress(reference)` SHALL answer for that one pull request, never for the whole store, and only while its provider is enabled, with the states of the cached detail's files under the skip patterns stored when it answers, each file's hunk states in order (none when its hunks are not known), and the cached detail's head and base commits, which those hunk states belong to. While the provider is disabled it SHALL refuse without content.

**Pruning.** An entry untouched for 90 days whose pull request its own provider no longer lists SHALL be pruned, but only while that provider is enabled and its list is complete, once every enabled provider has completed a successful, non-stale refresh in this run, and never at load, when no snapshot exists yet. A disabled provider's empty list proves nothing, so its entries SHALL be kept. Neither does an incomplete one, so while a provider's list is incomplete its entries SHALL be kept too. A GitHub list is incomplete when it reports results withheld (an organisation blocked by single sign-on), and a BitBucket list when it reports skipped workspaces:

$$\text{prune}(e) \iff \text{now} - \text{touchedAt}(e) \ge 90\ \text{days} \;\wedge\; p(e) \in \text{enabled} \;\wedge\; \text{complete}(S_{p(e)}) \;\wedge\; e \notin S_{p(e)} \;\wedge\; \forall p \in \text{enabled}:\ \text{refreshedThisRun}(p)$$

where $$p(e)$$ is the entry's provider.

**Notifying.** Each stored mark or unmark, of a file or of a hunk, and each stored inclusion or exclusion, SHALL raise a `review-progress-changed` notice carrying the reference, on a broadcast the application service owns. The desktop application SHALL forward it to every window, and the web transport's event stream SHALL carry it to every tab. It SHALL never be emitted directly by a command, and SHALL NOT be a variant of the cache-event stream. Every view of one pull request in one service, whether in the center pane, in a pull-request window or in a tab served by the desktop's embedded server, therefore stays in step.

**Transports.** `get_review_progress`, `set_file_viewed`, `set_hunk_viewed` and `set_file_included` SHALL be served on both transports, since progress is local state of the person using SpecForge rather than a write to either host.

**Two writers.** A standalone `specforge-serve` running beside the desktop application is a second writer of the same file. (The activity log is not shared this way: only the instance holding its persistence lease writes it — `activity-log`, *Single Persisting Instance*.) Each process SHALL re-read the file before each write. This narrows lost marks without closing the race, and neither process sees the other's marks until it re-reads. A version of SpecForge from before hunk marks rewrites any entry it marks or unmarks without its `hunks`. Its write therefore drops that pull request's hunk marks and keeps its file marks. A version from before skip patterns likewise rewrites the entry without its `included`, so the files of that pull request the reader included are skipped again unless a mark of theirs holds.

#### Scenario: A mark survives a restart and never leaves the machine

- **WHEN** the user marks a file viewed, restarts SpecForge and reopens the pull request
- **THEN** once its detail has been read again, the file is still viewed
- **AND** no request carrying the mark was sent to either host

#### Scenario: A push that changes a file flags it

- **WHEN** a file marked viewed through its box has the lines of one of its four hunks changed in a later push
- **THEN** the file is changed since viewed, with one hunk to review
- **AND** the header's changed-since-viewed count includes it
- **AND** its other three hunks are still viewed

#### Scenario: A push that leaves a file alone keeps its mark

- **WHEN** a later push changes other files and leaves a viewed file's patch byte-identical
- **THEN** that file is still viewed

#### Scenario: A file keyed by the head commit says why it changed

- **WHEN** a binary file of a BitBucket pull request was marked viewed and a later push changes the head commit
- **THEN** the file is changed since viewed
- **AND** the view says why

#### Scenario: A file without a patch is keyed by GitHub's blob

- **WHEN** a GitHub file with no `patch` and with a blob `sha` was marked viewed, and a later push leaves its `sha`, status, previous filename and base branch unchanged
- **THEN** the file is still viewed

#### Scenario: A mark against a different head is refused

- **WHEN** `set_file_viewed` names a head commit that differs from the cached detail's
- **THEN** the mark is refused and nothing is stored

#### Scenario: A path outside the detail is refused

- **WHEN** `set_file_viewed` names a path that is not among the cached detail's files
- **THEN** the mark is refused and nothing is stored

#### Scenario: Marking needs a cached detail

- **WHEN** `set_file_viewed` names a reference with no cached detail
- **THEN** the mark is refused and nothing is stored

#### Scenario: Unmarking creates nothing

- **WHEN** `set_file_viewed` unmarks a file of a pull request that has no entry
- **THEN** no entry is created

#### Scenario: The header counts progress

- **WHEN** a pull request has ten files, none of which a skip pattern matches, of which four are viewed and one is changed since viewed
- **THEN** the header shows "4 of 10 files viewed" and one file changed since viewed

#### Scenario: Progress is answered only while the provider is enabled

- **WHEN** GitHub is disabled and `get_review_progress` is invoked for a GitHub reference
- **THEN** it refuses without content

#### Scenario: Pruning waits for the lists

- **WHEN** SpecForge starts with an entry untouched for 120 days whose provider is enabled
- **THEN** the entry is not pruned at load
- **AND** it is pruned once every enabled provider has completed a successful, non-stale refresh in which its pull request is not listed

#### Scenario: Switching every provider off prunes nothing

- **WHEN** both providers are disabled and an entry has been untouched for 120 days
- **THEN** the entry is kept

#### Scenario: An incomplete list prunes nothing of its provider

- **WHEN** GitHub's successful refresh reports results withheld from an organisation that requires single sign-on, and a GitHub entry untouched for 120 days is not in the list
- **THEN** the entry is kept until a refresh that withholds nothing leaves it out

#### Scenario: A disabled provider's entries are kept

- **WHEN** BitBucket is disabled, GitHub is enabled and has completed a successful, non-stale refresh, and a BitBucket entry has been untouched for 120 days
- **THEN** the entry is kept

#### Scenario: A mark in one window reaches every view

- **WHEN** the user marks a file viewed in a pull-request window while the center pane and a tab served by the desktop's embedded server show the same pull request
- **THEN** both receive `review-progress-changed` and show the file viewed

#### Scenario: The browser skin marks files

- **WHEN** the browser skin sends `set_file_viewed` for a file of a pull request whose detail is cached
- **THEN** the web transport dispatches it and the mark is stored

#### Scenario: A second process's earlier mark is kept

- **WHEN** a standalone `specforge-serve` has stored a mark, and the desktop application then marks another file of the same pull request
- **THEN** the stored entry holds both marks

#### Scenario: A rebase that only moves a file's hunks keeps it viewed

- **WHEN** a viewed file's pull request is rebased onto a base that added lines above the file's hunks, so that every hunk's line ranges change and none of its lines do
- **THEN** the file is still viewed

#### Scenario: Marking a hunk leaves the others alone

- **WHEN** the reader marks the second of a file's three hunks viewed
- **THEN** the second hunk is viewed and the first and third are not
- **AND** the file is partly viewed

#### Scenario: Marking a file marks every hunk

- **WHEN** the reader marks a file of four hunks viewed
- **THEN** all four hunks are viewed
- **AND** the entry stores the file's key and its four hunk keys

#### Scenario: Marking the last hunk marks the file

- **WHEN** three of a file's four hunks are viewed and the reader marks the fourth
- **THEN** the file is viewed
- **AND** the entry stores the file's key

#### Scenario: Unmarking a hunk keeps the others viewed

- **WHEN** a file of four hunks was marked viewed through its box before hunk marks existed, so its entry stores its key and no hunk keys, and the reader unmarks one of its hunks
- **THEN** the file is partly viewed, with the other three hunks still viewed
- **AND** the entry stores those three hunk keys and no key for the file

#### Scenario: Unmarking a file clears its hunks

- **WHEN** a file has two viewed hunks and the reader unmarks the file
- **THEN** the file is unviewed
- **AND** the entry stores neither its key nor any of its hunk keys

#### Scenario: Identical hunks are marked apart

- **WHEN** a file has two hunks whose bodies are byte-identical and the reader marks the first viewed
- **THEN** the first is viewed and the second is not

#### Scenario: A hunk is keyed by the bytes the provider sent

- **WHEN** a hunk of a BitBucket pull request holding the Latin-1 byte `0xE9` was marked viewed, and a later push replaces that byte with `0xE8`, which decodes to the same replacement character
- **THEN** that hunk is unviewed

#### Scenario: Stored hunk keys follow the file's hunks

- **WHEN** a later push changed one of a file's viewed hunks, and the reader then marks another hunk of that file
- **THEN** the entry stores no key for the changed hunk's earlier body

#### Scenario: A hunk mark needs the file's hunks

- **WHEN** `set_hunk_viewed` names a file GitHub sent without its patch that has not been loaded
- **THEN** the mark is refused and nothing is stored

#### Scenario: A hunk past the last is refused

- **WHEN** `set_hunk_viewed` names hunk 4 of a file with four hunks
- **THEN** the mark is refused and nothing is stored

#### Scenario: A loaded file's hunks become known

- **WHEN** a file GitHub sent without its patch has been loaded
- **THEN** `get_review_progress` gives its hunk states
- **AND** `set_hunk_viewed` marks its hunks

#### Scenario: A file without hunks keeps a file mark only

- **WHEN** a binary file is marked viewed
- **THEN** it is viewed
- **AND** its progress carries no hunk states

#### Scenario: An unloaded file with hunk marks is partly viewed

- **WHEN** one hunk of a file GitHub sent without its patch was marked viewed, and after a restart the detail has been read again but the file has not been loaded
- **THEN** the file is partly viewed, with no hunk states

#### Scenario: Hunk states name their detail

- **WHEN** `get_review_progress` answers for a pull request whose cached detail has the head commit `abc1234` and the base commit `0f1e2d3`
- **THEN** the answer names those two commits

#### Scenario: A hunk mark reaches every view

- **WHEN** the user marks a hunk viewed in a pull-request window while the center pane shows the same pull request
- **THEN** the center pane receives `review-progress-changed` and shows the hunk viewed

#### Scenario: The browser skin marks hunks

- **WHEN** the browser skin sends `set_hunk_viewed` for a hunk of a file of a pull request whose detail is cached
- **THEN** the web transport dispatches it and the mark is stored

#### Scenario: An entry from before hunk marks reads unchanged

- **WHEN** `review-progress.json` holds an entry with file keys and no `hunks`
- **THEN** each of its files is in the state it was in before hunk marks existed

#### Scenario: A matching file with nothing stored is skipped

- **WHEN** the skip patterns hold `**/tests/**` and a pull request changes `crates/core/tests/parse.rs`, of which nothing is stored
- **THEN** `get_review_progress` gives that file the state skipped, the pattern `**/tests/**`, and no inclusion
- **AND** no entry is created

#### Scenario: Skipped files are counted apart

- **WHEN** a pull request has ten files, of which three are skipped, four are viewed and none is changed since viewed
- **THEN** the header shows "4 of 7 files viewed" and three files skipped

#### Scenario: A push never brings a skipped file back

- **WHEN** a skipped file's patch changes in a later push
- **THEN** the file is still skipped
- **AND** the header's changed-since-viewed count does not include it

#### Scenario: Including a skipped file

- **WHEN** the reader includes a skipped file through `set_file_included`
- **THEN** the file is unviewed, still carries its matching pattern, and is included
- **AND** `lastMarkedHead` is unchanged
- **AND** every view of the pull request receives `review-progress-changed`

#### Scenario: Inclusion survives a push

- **WHEN** an included file's patch changes in a later push
- **THEN** the file is still included and unviewed

#### Scenario: Excluding creates nothing

- **WHEN** `set_file_included` removes a path of a pull request that has no entry
- **THEN** no entry is created

#### Scenario: Including is refused as a mark is

- **WHEN** `set_file_included` names a head commit that differs from the cached detail's
- **THEN** it is refused and nothing is stored

#### Scenario: Marking a matching file includes it

- **WHEN** the reader marks a skipped file viewed and later unmarks it
- **THEN** the file is viewed after the mark and unviewed after the unmark, and included after both

#### Scenario: An older entry's marks outrank the patterns

- **WHEN** an entry written before skip patterns stores the key of `src/app.test.ts` and no `included`, and the skip patterns hold `*.test.{js,jsx,ts,tsx,mjs,cjs}`
- **THEN** the file is viewed while its key holds
- **AND** it is changed since viewed, not skipped, after a push changes it

#### Scenario: A generated file is counted and collapsed
- **WHEN** the base commit's root `.gitattributes` holds `dist/** linguist-generated` and the pull request changes `dist/app.js`, which no skip pattern matches
- **THEN** `dist/app.js` is not skipped: it is unviewed, flagged generated, and counted among the files to view
- **AND** it starts collapsed, labelled "Generated (.gitattributes)"
- **AND** marking it viewed counts it in "n of m files viewed"

### Requirement: Pull-Request Content Is Untrusted

Descriptions and comments are written by others, and SHALL render through the shared markdown renderer in a **pull-request mode**, in both presentations and on both hosts. That mode SHALL be the guard wherever pull-request content renders, including the main window, which keeps its broad capability and has no content-security policy governing what it loads. The mode SHALL apply only to pull-request content; workspace markdown keeps its own rendering (see the *Mermaid Diagram Rendering* and *Link Handling in Rendered Artifacts* requirements in the `spec-browser` capability). In pull-request mode:

- **Raw HTML** SHALL stay unrendered.
- **HTML comments** SHALL be removed after parsing, by dropping each HTML node whose whole value is a comment. The source text SHALL never be edited, so removing a comment cannot create a fence, a link or an image, and a comment inside code SHALL stay visible.
- **Mermaid fences** SHALL render as their source, as plain unhighlighted text, and SHALL NOT be drawn, since a diagram can fetch remote images while it is laid out.
- **Maths** SHALL render as it does in artifacts, under the same non-trusting posture (see the *Mathematical Notation Rendering* requirement in the `spec-browser` capability).
- **`svg` fences** SHALL keep their inert image rendering (see the *SVG Fence Rendering* requirement in the `spec-browser` capability).
- **Embedded images** SHALL remain unloaded by default. A standalone unloaded image SHALL render as a labelled link showing its alt text and host. An unloaded image inside a link SHALL render as its alt text and host only, as part of the enclosing link, with no link or handler of its own, so one activation opens one destination. Only when **Automatically show images** is enabled SHALL supported published Markdown images become eligible for the checked credentialless read and in-memory preview defined by the *Embedded Image Reads Are Authorised by Published Content* and *Embedded Previews Preserve Untrusted-Content Boundaries* requirements in the `pr-content-loading` capability. Unsupported/blocked sources SHALL retain their safe fallback; author-controlled URLs SHALL never become DOM image-fetch URLs.
- **Links** SHALL follow *Desktop Link Opener*: in the desktop application they open only through its command, and in the browser skin in a new opener-isolated tab. A preview inside a link SHALL preserve that single destination.
- **Identifiers** SHALL NOT be taken from the content. No element rendered from it SHALL carry an `id` derived from its text, heading identifiers included, so content cannot collide with, or be styled as, the application's own elements.

**Hidden characters.** The pull request's title and branch names in the view's header SHALL render each character that renders as nothing as a visible, marked escape, with the escapes and the exemptions the `diff-view` capability gives text outside changed lines (see the *Hidden Characters Are Shown* requirement in the `diff-view` capability).

**DNS prefetching** SHALL be off in every SpecForge page, the main window, reader windows and pull-request windows on both hosts, so no host is resolved merely because a link to it is displayed.

**Changed image files** are not content of this mode, and no URL SHALL ever load them. An image file's versions SHALL be read only by an image read from the provider's API (see *Pull-Request Image Reads*). They SHALL be checked as the *Image Comparison* requirement in the `diff-view` capability says, and rendered from memory, which the pull-request window's content-security policy already allows (see *Pull-Request Window Permissions*). Embedded-image reads SHALL remain a separate credentialless operation; they SHALL neither reuse provider authentication nor change how changed-file versions are read.

#### Scenario: Raw HTML stays unrendered

- **WHEN** a description contains `<img src="https://tracker.example/p.gif">`
- **THEN** no image element is created from it
- **AND** no request is made to `tracker.example`, even with automatic images on

#### Scenario: A heading takes no identifier from the content

- **WHEN** a description contains the heading `# Root`
- **THEN** the heading renders with no `id`
- **AND** no element of the rendered content carries `id="root"`

#### Scenario: Template comments disappear and code keeps them

- **WHEN** a description contains `<!-- Describe your change -->` on its own line, and the same text inside a fenced code block
- **THEN** the standalone comment is not shown
- **AND** the one inside the code block stays visible

#### Scenario: Removing a comment creates nothing

- **WHEN** a description contains `[docs]<!-- -->(guide.md)`
- **THEN** it renders no link

#### Scenario: A mermaid fence shows its source

- **WHEN** a comment contains a `mermaid` fence declaring a node with `@{ img: "https://tracker.example/p.png" }`
- **THEN** the fence renders as its source text and no diagram is drawn
- **AND** no request is made to `tracker.example`

#### Scenario: A standalone image becomes a labelled link

- **WHEN** automatic images are off and a description contains `![screenshot](https://img.example/s.png)`
- **THEN** it renders as a link labelled "screenshot" that shows the host `img.example`
- **AND** no request is made to `img.example`

#### Scenario: An image inside a link becomes part of that link

- **WHEN** automatic images are off and a description contains `[![build](https://badge.example/b.svg)](https://ci.example/run/7)`
- **THEN** it renders one link to `https://ci.example/run/7` that shows "build" and `badge.example`
- **AND** activating it opens only `https://ci.example/run/7`
- **AND** no request is made to `badge.example`

#### Scenario: Maths cannot carry a live link

- **WHEN** a comment contains display maths that uses `\href` with an external URL
- **THEN** the maths renders with no live link

#### Scenario: Hidden characters in the header are visible

- **WHEN** a pull request's head branch name contains a zero-width space
- **THEN** the header shows a visible, marked escape in its place

#### Scenario: The main window is guarded by the mode alone

- **WHEN** automatic images are off and the center pane renders a description containing a remote image, a `mermaid` fence and raw HTML
- **THEN** none of them causes a request, although no content-security policy governs what the main window loads

#### Scenario: No page prefetches DNS

- **WHEN** the main window, a reader window or a pull-request window loads, on either host
- **THEN** its page has DNS prefetching turned off

#### Scenario: A changed image renders without a request of its own

- **WHEN** automatic images are off and a pull-request window shows the versions of a changed `icons/app.png`, and the description embeds `![app](https://img.example/app.png)`
- **THEN** the versions render from bytes the image read returned, and the only requests made for them went to the provider's API
- **AND** the description's image still renders as a labelled link, and no request is made to `img.example`

#### Scenario: Opted-in Markdown images use only the checked read

- **WHEN** automatic images are on and an eligible supported image appears in a current published description or comment
- **THEN** it can preview only after the service authorises its source and validates its bytes
- **AND** raw HTML, Mermaid, identifiers, external links and workspace Markdown retain their existing policies

### Requirement: Desktop Link Opener

In the desktop application, a link in pull-request content, and a check's link, SHALL open only through `open_pull_request_link(reference, href)`. The command SHALL hand the platform opener only an href that parses as an absolute `http` or `https` URL with a host, and only while the reference has a cached detail. It SHALL refuse every other scheme, including `file`, `javascript`, `data` and custom application schemes, and SHALL never fetch the href. It SHALL check the href's form and the cached detail only, not whether the pull request's content contains the href.

`open_pull_request_link` SHALL be desktop-only: the web transport SHALL NOT expose it, and SHALL report it as an unknown command. It SHALL be the only open operation that pull-request content reaches, as the artifact opener is for workspace markdown.

In the browser skin, an absolute `http` or `https` link in pull-request content SHALL open in a new opener-isolated tab and SHALL NOT navigate the serving page (see the *Link Handling in the Browser Skin* requirement in the `web-ui` capability). A relative link in pull-request content SHALL show its target without navigating, on either host, and SHALL open nothing.

#### Scenario: An external link opens in the system browser

- **WHEN** the user activates an `https` link in a description in the desktop application, while the pull request's detail is cached
- **THEN** the link opens in the system browser through `open_pull_request_link`
- **AND** the window does not navigate

#### Scenario: Other schemes are refused

- **WHEN** `open_pull_request_link` is invoked with a `javascript:`, `file:`, `data:`, `mailto:` or custom-scheme href
- **THEN** it returns an error and nothing is opened

#### Scenario: Without a cached detail nothing opens

- **WHEN** `open_pull_request_link` is invoked for a reference with no cached detail
- **THEN** it returns an error and nothing is opened

#### Scenario: The web transport cannot open links on the host

- **WHEN** `open_pull_request_link` is sent to the web transport's dispatch surface
- **THEN** it is reported as an unknown command and nothing is opened on the serving host

#### Scenario: A relative link does not navigate

- **WHEN** the user activates a relative link such as `docs/setup.md` in a comment
- **THEN** its target is shown without navigating
- **AND** nothing is opened

#### Scenario: The browser skin opens links in an isolated tab

- **WHEN** the user activates an `https` link in pull-request content in the browser skin
- **THEN** it opens in a new tab with `noopener noreferrer` semantics
- **AND** the SpecForge page does not navigate

### Requirement: The Terminal Frontend Has No Pull-Request View

The terminal frontend SHALL NOT render a pull-request view, list or window, and SHALL make no detail read. The pull-request address kind SHALL NOT reach it, since it has no address bar. Its Settings screen SHALL gain no row for this capability: review progress is not a setting, and the pull-request window's size is a desktop-only setting.

#### Scenario: The terminal shows no pull request

- **WHEN** the terminal frontend runs while a pull-request provider is enabled
- **THEN** it renders no pull-request view or list
- **AND** it sends no detail request

#### Scenario: The terminal's Settings screen gains no row

- **WHEN** the terminal's Settings screen is shown
- **THEN** it offers no row for review progress or for the pull-request window's size

### Requirement: Pull-Request Image Reads

`get_pull_request_file_image(reference, path, head, base)` SHALL read one image file's two versions (see the *Image Comparison* requirement in the `diff-view` capability). It SHALL name the head and base commits the view rendered, and SHALL answer with one of three outcomes:

- `images`, carrying the old side and the new side, each an image, absent or refused, as *Image Comparison* defines them;
- `changed`, when no detail is cached, either commit differs from the cached detail's, or no file of the cached detail has that path. The view then reads the pull request again;
- `failed`, carrying a reason, when the versions could not be read. The view does not read again. The reason is one of:
  - `deferred`, with the time a read becomes possible;
  - `unauthenticated`;
  - `unavailable`;
  - `refused`;
  - `transient`;
  - `redirected`, when the provider answered a request with a redirect.

**What the caller supplies.** The caller supplies only the reference, the path and the two commits. The pull request's owner and repository SHALL come from the matched row, as a detail read takes them (see *Detail Reads Are Scoped to the Snapshot*). The file's old and new paths, its status and the commits SHALL come from the cached detail.

**Which versions.** An image read SHALL read the file's old path at the merge base of the cached detail's base and head commits, unless the file was added. It SHALL read the file's new path at the head commit, unless the file was deleted.
- **The merge base.** When a file read or an image read of the same cached detail has learned it, the read SHALL use that merge base and send no request for it. Otherwise it SHALL learn the merge base and keep it with the detail on the terms a file read keeps it. A new read of the pull request SHALL drop it when that read reports a different head or base commit. A read that reports the same commits under the same credential generation SHALL keep it (see *Detail Re-reads Reuse Unchanged Files*).
- **The ceiling.** Each version SHALL be read to at most 8 MiB and one byte, so a version past 8 MiB is refused as too large.
- **The checks.** Each version SHALL be checked as *Image Comparison* says, by its bytes and never by its name or by any type the provider reports.

**Governance.** An image read SHALL be governed as a file read is:
- it is admitted, deferred and counted as *Shared Backoff and Detail Budget* says, each of its requests counting against the provider's hourly budget;
- it sends only while the provider is enabled under the credential generation it started with;
- it keeps the merge base only under that same check.

A deferred image read SHALL send nothing. While a provider is disabled, `get_pull_request_file_image` SHALL answer `failed` with the reason `refused` for its pull requests.

**No bytes kept.** The service SHALL keep no version's bytes. A later image read of the same file sends its version requests again. Only the view keeps what a read returned (see *Image Comparison*).

**GitHub.** An image read SHALL send only requests 3 and 4 of *GitHub Detail Reads*: the compare for the merge base, and the raw contents of each version. They SHALL be sent and classified exactly as a file read's.

**BitBucket.** An image read SHALL send only these GETs, each to `api.bitbucket.org`, none following a redirect, and each carrying the credential only in its `Authorization` header. Each URL SHALL be built from the matched row's workspace and repository and the cached detail's commits and paths, never from a link in a payload.

1. `/2.0/repositories/{workspace}/{repo}/merge-base/{head}..{base}`, naming the cached detail's head and base commits, sent at most once per cached detail. Its reply SHALL be read as JSON whose `hash` is a 40-character hexadecimal commit.
2. `/2.0/repositories/{workspace}/{repo}/src/{commit}/{path}`, with each path segment percent-encoded. One request reads the old path at the merge base, unless the file was added. Another reads the new path at the head commit, unless it was deleted.

$$\text{requests per image read} \le 1 + 2$$

BitBucket's replies SHALL be classified as follows:
- **Unauthenticated:** a 401, or a 403.
- **Rate-limited:** a 429, which sets the shared deadline as *BitBucket Detail Reads* says.
- **Unavailable:** a 404.
- **Redirected:** a redirect. It SHALL NOT be followed.
- **Transient:** a merge-base reply that is not JSON with such a `hash`, a transport error, or any other status.

**Transports.** `get_pull_request_file_image` SHALL be served on both the desktop and the web transport.

#### Scenario: A GitHub image read sends at most three requests

- **WHEN** the reader asks to see a modified image file of a GitHub pull request, and no merge base is known for its cached detail
- **THEN** the read sends the compare GET, the contents GET of its old path at the merge base, and the contents GET of its new path at the head commit
- **AND** it answers `images` with both versions

#### Scenario: A merge base already learned is reused

- **WHEN** a file read of the same cached detail has already learned its merge base, and the reader asks to see an image file
- **THEN** the image read sends only its two contents GETs

#### Scenario: A merge base survives a re-read of the same commits

- **WHEN** an image read has learned a cached detail's merge base, and a new comment brings a read that reports the same head and base commits, and the reader then asks to see another image file
- **THEN** the image read sends no compare or `merge-base` request, only its version requests

#### Scenario: An added image reads only its new version

- **WHEN** the reader asks to see an image file the pull request adds
- **THEN** no request is sent for an old version
- **AND** the answer carries an absent old side

#### Scenario: A BitBucket image read reads the merge base and both versions

- **WHEN** the reader asks to see a modified image file of a BitBucket pull request for the first time since it was read, and no merge base is known for its cached detail
- **THEN** the read sends the `merge-base` GET naming its head and base commits, then the `src` GET of its old path at the merge base and of its new path at the head commit, all to `api.bitbucket.org`

#### Scenario: A BitBucket redirect is not followed

- **WHEN** BitBucket answers an image read's `src` GET with a redirect
- **THEN** the redirect is not followed and the credential is sent nowhere else
- **AND** the read answers `failed` with the reason `redirected`

#### Scenario: An image read counts against the budget

- **WHEN** a provider's hourly detail budget is spent and the reader asks to see an image file
- **THEN** no request is sent
- **AND** the read answers `failed` with the reason `deferred` and the time the budget next has room

#### Scenario: An image read after a push answers changed

- **WHEN** the view asks for an image file naming a head commit that differs from the cached detail's, because a push has been read since
- **THEN** the service answers `changed` and sends no request
- **AND** the view reads the pull request again

#### Scenario: The service keeps no bytes

- **WHEN** an image file was read once, and a second view of the same pull request asks for it
- **THEN** the second read sends its version requests again, and no compare or `merge-base` request

#### Scenario: The provider's word is not trusted

- **WHEN** an image read's new version of `icons/app.png` holds HTML text
- **THEN** that side is refused as not an image, and no image element is made for it

#### Scenario: A disabled provider reads no image

- **WHEN** the user has disabled GitHub and a view asks for a GitHub image file
- **THEN** no request is sent, and the service answers `failed` with the reason `refused`

#### Scenario: The browser skin reads images

- **WHEN** the browser skin sends `get_pull_request_file_image` for an image file of a listed pull request
- **THEN** the web transport dispatches it and returns the outcome the desktop application would receive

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

### Requirement: Detail Re-reads Reuse Unchanged Files

A pull request's changed files are fixed by its head commit and its base commit: the merge base follows from the two, and the files are the difference between the merge base and the head. A detail read SHALL therefore **reuse** the cached detail's files, rather than read them again, when every one of these conditions holds:

- the pull request has a cached detail stored under the credential generation the read started with (see *Detail Reads Are Scoped to the Snapshot*);
- the read's first reply names a head commit and a base commit, and reports the same ones as that cached detail. On GitHub these are the detail query's `headRefOid` and `baseRefOid`. On BitBucket they are the pull-request payload's `source.commit.hash` and `destination.commit.hash`. A reply that names no head or no base never reuses;
- on GitHub, the query's `files.totalCount`, when its reply carries one, equals the number of files the cached detail accounts for: those it lists and those it counts as unlisted. A files list that lagged the head commit it was read for then disagrees with the next query, and is read again rather than kept;
- on BitBucket, the payload's `links.diff` and `links.diffstat` are byte-identical to the links the cached detail was read by, and each names the payload's source and destination commits as its diff spec: its path ends `:{source}%0D{destination}`, as BitBucket writes a pull request's links, compared case-insensitively, the `%0D` separator and the hashes alike. An unchanged link then names unchanged content, whether or not BitBucket moves the payload's destination commit when the destination branch moves;
- the read is not a manual refresh.

The check SHALL be made after the first reply and before any file request. It SHALL be made under the cache's lock against the read's own generation, as storing a read's result is.

**What a reusing read sends.** A read that reuses SHALL send none of its provider's file requests: GitHub's files pages, or BitBucket's diffstat pages and diff. It SHALL still send every other request its provider's detail read sends.

**What the reused detail carries.** The read's result SHALL replace everything else the detail carries with what it read: the description, the conversation, the checks, the threads, the branches, the row and the read time. Its files SHALL be the cached detail's files exactly as they were cached, including:

- each file as the line and byte budgets left it, shown or withheld;
- each withheld file's hunks;
- what a file read found for a file sent without its patch;
- each file's hunk keys;
- the count of unlisted files;
- the merge base a file read or an image read learned.

A file read or an image read may keep its result for the cached detail while a reusing read is in flight. When the reusing read is then stored, that result SHALL be kept too.

**What other reads keep.** A read that does not reuse but reports the same head and base commits, under the same generation, SHALL keep the cached merge base and nothing else of the cached files. A read that reports a different head or base commit SHALL drop both the merge base and everything the cached files held.

**Manual refresh.** A manual refresh SHALL read the files in full, keeping the merge base on the terms above, so the files a reusing read carried across can always be replaced from the provider. At most one read of a pull request is in flight (see *Detail Reads Are Scoped to the Snapshot*): a manual refresh asked while another read of the same pull request is in flight joins that read and receives its outcome, which may have reused the files. A manual refresh asked once that read has ended reads the files in full.

Files that are not requested are not counted against the provider's hourly detail budget (see *Shared Backoff and Detail Budget*). The worst-case requests per read are unchanged.

#### Scenario: A push reads the files again

- **WHEN** a GitHub pull request's detail is cached, and a push brings a read whose query reports a different `headRefOid`
- **THEN** the read requests the files pages
- **AND** the cached merge base is dropped, and a file the reader had loaded must be loaded again

#### Scenario: A retargeted base reads the files again

- **WHEN** a pull request's detail is cached, and a read reports the same head commit but a different base commit
- **THEN** the read requests its provider's file requests in full

#### Scenario: A loaded file stays loaded across a re-read of the same commits

- **WHEN** the reader has loaded a file GitHub sent without its patch, and a CI status change brings a read that reports the same head and base commits
- **THEN** the file is answered from the cached detail with no request when the view asks for it again
- **AND** its hunks stay known, so its hunk marks keep their states

#### Scenario: A manual refresh reads the files again

- **WHEN** the user refreshes a pull request manually and the read reports the same head and base commits as its cached detail
- **THEN** the read requests its provider's file requests in full
- **AND** the merge base learned for the cached detail is kept

#### Scenario: A changed BitBucket diff link reads the files again

- **WHEN** a BitBucket read's payload reports the cached detail's commits but names a `links.diff` different from the one the cached detail was read by
- **THEN** the read requests the diffstat and the diff

#### Scenario: A BitBucket link that does not name the commits reads the files again

- **WHEN** a BitBucket read's payload reports the cached detail's commits and names the cached links, but a link's path does not end with `:{source}%0D{destination}` for the payload's commits
- **THEN** the read requests the diffstat and the diff

#### Scenario: A GitHub total that disagrees with the cached files reads them again

- **WHEN** a GitHub read's query reports the cached detail's `headRefOid` and `baseRefOid`, but a `files.totalCount` different from the number of files the cached detail lists and counts
- **THEN** the read requests the files pages

#### Scenario: A detail cached under another credential is not reused

- **WHEN** the user saves a GitHub credential, which drops GitHub's cached details, and a view then reads a pull request whose commits have not moved
- **THEN** the read requests the files pages

#### Scenario: A file read during a reusing read is kept

- **WHEN** a file read keeps its result for a cached detail while a reusing read of the same pull request is in flight
- **THEN** the detail the reusing read stores still carries that file read's result

### Requirement: Review Marks Re-render Only the Marked File

Marking or unmarking a file or a hunk viewed, and including or skipping a file, SHALL render again only the parts of the view whose state the action changed (see the *Review Progress* requirement). Those parts are the acted-on file's section, where its mark in flight shows its new state at once and its stored state then settles, and the header's progress count. Every other file's section SHALL keep its rows' elements and SHALL NOT render again. This applies to each step of the action: the mark in flight, the stored write, the progress read after it, and the mark leaving flight.

A `review-progress-changed` notice from another view SHALL likewise render again only the sections of files whose state the new progress changed. A progress read that changes no file's state SHALL render no section again.

The per-file guarantees of *Review Progress* SHALL be unchanged. A mark in flight shows its new state at once. A refused mark shows why on its own file. Hunk states apply only to the detail whose head and base they name. A completed file collapses once, as *Completing a file* says. A change of the detail's head or base SHALL render every file whose hunk states it changes.

#### Scenario: Marking one hunk leaves other files alone

- **WHEN** a pull request's view shows 30 files and the reader marks one hunk of the 4th file viewed
- **THEN** the hunk's checkbox shows it viewed at once and the hunk folds
- **AND** through the write, the progress read after it and the mark leaving flight, the other 29 sections keep every row's element and do not render again

#### Scenario: A mark from another window renders only that file

- **WHEN** two views show one pull request and the reader marks a file viewed in the other view
- **THEN** in this view that file's mark updates and the header count changes
- **AND** no other file's section renders again

#### Scenario: A refused mark stays on its file

- **WHEN** a mark is refused because the pull request's head moved
- **THEN** the refusal shows on the acted-on file only
- **AND** no other file's section renders again

### Requirement: Review File Groups

SpecForge SHALL keep, as an application setting, one ordered list of **file groups** per repository: the repository a pull request targets, identified by its provider, owner and name without regard to case, whether or not a workspace of it is registered. A repository's list SHALL apply to its pull requests alone. A group is a name and a list of patterns in the syntax of *Review Skip Patterns*, matched against the same paths: a file's new path and, when it was renamed or deleted, its old path. A repository SHALL have no groups until the reader stores some, and no list SHALL ship with SpecForge.

**Membership.** A file SHALL belong to the first group of the list with a pattern that matches it, and to none when no group's does. Membership SHALL be presentation alone: it SHALL NOT change a file's review state, its inclusion, or any count.

**What a list is accepted with.** At most 16 groups. Each name, once its surrounding whitespace is removed, SHALL be 1 to 40 characters, SHALL differ from every earlier name without regard to case, and SHALL NOT be "Skipped" in any case. Each pattern SHALL be one a list of skip patterns would be accepted with. A group MAY hold no patterns, and then holds no file. A list that is not accepted SHALL be refused whole, naming every refused name and pattern by its place and why, and nothing SHALL be stored. An accepted list SHALL be stored for its repository with each name and pattern trimmed; storing the empty list SHALL leave the repository with no groups and remove it from the settings. A list sent for a name that identifies no repository SHALL be an error, storing nothing.

**A hand-edited settings file.** A name or pattern the stored list holds that a list would not be accepted with SHALL be reported on its own field in Settings and kept in the file; grouping SHALL leave out a group with such a name, and such a pattern of any other group.

**Reading.** `get_review_progress` SHALL name each file's group, or none, and the accepted groups' names in the reader's order, against the list of the pull request's repository in effect at the read.

**Commands and event.** `get_review_file_groups` and `set_review_file_groups` SHALL be served on both transports. Storing a list SHALL emit `review-file-groups-changed` carrying the repository and the list now stored for it, on the transport that stored it, to every window or tab; a refused list SHALL emit nothing. Every pull-request view SHALL read its review progress again on that event, and an open Settings view SHALL show the list now stored.

**In Settings.** The groups SHALL be edited under Integrations, after the skip patterns and only while a pull-request provider is on, in one block per repository under the repository's name. Every repository with stored groups SHALL have a block, and Settings SHALL offer the repositories of the listed pull requests that have none, adding a block for the one chosen, which is stored with its first group. Within a block: per group a name field and a control that removes the group, one field per pattern with a control that removes it, an empty field that adds a pattern, and an empty field that adds a group. Every field SHALL persist by the one rule of `settings-view`, each commit and removal SHALL store the whole list, an emptied name SHALL remove its group, and a refusal SHALL be reported on the field that sent it.

#### Scenario: The list starts empty

- **WHEN** a settings file from before the groups is read
- **THEN** the groups are the empty list, no file belongs to a group, and the file's other settings are kept

#### Scenario: A file belongs to the first group that matches it

- **WHEN** a repository's groups are "Tests" with `**/tests/**` and "Docs" with `*.md`, and a pull request of it changes `src/tests/README.md`
- **THEN** the review progress names "Tests" as that file's group

#### Scenario: A renamed file is matched by its old path

- **WHEN** a pull request renames `tests/parse.rs` to `checks/parse.rs` and a group "Tests" holds `**/tests/**`
- **THEN** the review progress names "Tests" as the group of `checks/parse.rs`

#### Scenario: Groups belong to one repository

- **WHEN** the reader stores a group "Tests" for `acme/api` on GitHub
- **THEN** the review progress of that repository's pull requests names "Tests" on matching files
- **AND** the review progress of every other repository's pull requests names no group

#### Scenario: A repository is offered from the listed pull requests

- **WHEN** a pull request of `acme/cli` is listed and `acme/cli` has no groups
- **THEN** Settings offers `acme/cli`, and choosing it shows an empty block where its first group can be added
- **AND** nothing is stored until a group is added

#### Scenario: A repository's last group is removed

- **WHEN** the reader removes the only group of a repository
- **THEN** that repository has no groups and the settings file no longer names it

#### Scenario: Grouping moves no count

- **WHEN** a list of groups is stored for a repository
- **THEN** the viewed, skipped and total counts of its pull requests read as before

#### Scenario: A refused name

- **WHEN** a list is sent with a group named "Skipped", an empty name, or a name an earlier group has in another case
- **THEN** the list is refused naming that group and why, nothing is stored and no event is emitted

#### Scenario: A refused pattern

- **WHEN** a list is sent whose second group holds a pattern that does not compile
- **THEN** the list is refused naming that group and that pattern's place, and nothing is stored

#### Scenario: Another window stores a list

- **WHEN** a repository's list is stored in one window
- **THEN** every pull-request view of that transport reads its progress again, and those of that repository list files under the new groups
- **AND** an open Settings view shows the list without being reopened

#### Scenario: A hand-edited file degrades

- **WHEN** the settings file holds a group with an empty name and another whose first pattern does not compile
- **THEN** Settings reports each on its own field, the file keeps both, and the second group still groups by its other patterns

### Requirement: Review File Groups Can Be Reordered

In Settings, while a repository's block of *Review File Groups* holds more than one group, each group SHALL have two controls that move it one place up or down the list. A move SHALL store the repository's whole list in its new order, as every other edit of the groups does. After a move, keyboard focus SHALL stay with the moved group and its new place SHALL be announced.

#### Scenario: A group is moved up

- **WHEN** a repository's groups are "Tests" then "Docs" and the reader moves "Docs" up
- **THEN** the list is stored as "Docs" then "Tests", each with its patterns
- **AND** a file both groups match now belongs to "Docs", and the navigator lists the "Docs" section first

#### Scenario: The ends of the list

- **WHEN** a repository has several groups
- **THEN** the first cannot be moved up and the last cannot be moved down
- **AND** a repository with one group offers no move controls

#### Scenario: A group is moved several places

- **WHEN** the reader moves a group up with the keyboard and it is not yet first
- **THEN** focus is on that group's control for moving up, so pressing it again moves the group again
- **AND** once the group is first, focus is on its control for moving down

#### Scenario: A move that cannot be stored

- **WHEN** the reader moves a group and the list cannot be stored
- **THEN** the groups keep their order and the failure is reported on that group

### Requirement: Pull-Request State and Reviewers

The detail SHALL carry the pull request's **state** as its read saw it: `open`, `closed` or `merged`. GitHub's `OPEN`, `CLOSED` and `MERGED` SHALL map to those three. BitBucket's `OPEN` and `MERGED` SHALL map to open and merged, and its `DECLINED` and `SUPERSEDED` to closed. An absent or unknown value SHALL read as open. A pull request that has left its provider's list is never read again (see *Detail Reads Are Scoped to the Snapshot*), so its state SHALL stay what its last read saw. The header SHALL name a pull request whose state is merged as "Merged", and one whose state is closed as "Closed" on GitHub and "Declined" on BitBucket.

The detail SHALL also carry the pull request's **reviewers**, each a name with where they stand, its **awaited reviewers**, by name, and how many **awaited teams** it has. Both SHALL derive from what the detail read already receives, and SHALL add no request:

- **GitHub.** For each person other than the pull request's author, their latest approval or request for changes as GitHub's latest opinionated reviews report it, read in the same query for up to 100 reviewers; otherwise, over the submitted reviews the read received in submission order, their latest dismissal, else that they commented. A deleted account SHALL name no reviewer. Awaited reviewers SHALL be the pull request's outstanding review requests for a person, a bot or a mannequin, by login. A request for a team, for any reviewer kind this version does not know, or one the token may not see (answered as null), and any request past the 20 the query lists (from its total), SHALL be counted, never named: the query SHALL read no field of a team, since naming one needs a token scope the documented token does not carry (see the *The GitHub Token Is Stored Write-Only* requirement in the `github-pull-requests` capability), and a query that asks for it would fail as unauthenticated for every pull request.
- **BitBucket.** Each participant other than the author who approved or requested changes, as having done so. Awaited reviewers SHALL be the pull request's reviewers who have done neither.

A reviewer whose review was requested again after they responded SHALL appear both with where they stand and as awaited, as the provider's pending count counts them. Overview SHALL list the reviewers with where they stand, then the awaited reviewers and the count of awaited teams (see the *PR Working Views and Resumption* requirement in the `pr-review-workspace` capability).

#### Scenario: A merged pull request says so

- **WHEN** the reviewer merges a listed pull request from SpecForge and the view reads it again while it is still listed
- **THEN** the header names it merged
- **AND** neither Merge nor Close is offered

#### Scenario: A bare approval names its reviewer

- **WHEN** a GitHub reviewer approves without writing a body
- **THEN** Overview lists them as approved
- **AND** the conversation shows a single line for that approval

#### Scenario: A later bare approval replaces a request for changes

- **WHEN** a GitHub reviewer requested changes with a comment and later approved without one
- **THEN** Overview lists them as approved

#### Scenario: Awaited reviewers are named

- **WHEN** a GitHub pull request has outstanding review requests for the user `sam-okoro` and the team `acme/platform`
- **THEN** Overview names `sam-okoro` as awaited and counts one awaited team
- **AND** the detail query reads no field of the team, and no request beyond the detail read is sent

#### Scenario: BitBucket names its reviewers

- **WHEN** a BitBucket pull request's participants include one approval and one request for changes, and one of its reviewers has done neither
- **THEN** Overview lists the first two with where they stand
- **AND** names the third as awaited

#### Scenario: The author names no reviewer

- **WHEN** a GitHub pull request's author submits a review on it
- **THEN** Overview does not list the author as a reviewer

#### Scenario: A pull request that left the list keeps its last-read state

- **WHEN** a pull request last read as open leaves its provider's list
- **THEN** no request is sent to learn its state
- **AND** its header names neither merged nor closed

### Requirement: Detail Lists Keep the Newest Entries

A GitHub detail read's query SHALL ask for the newest entries of each list it reads, never the oldest: the newest 100 conversation comments, the newest 50 submitted reviews and the newest 100 review threads, each with its total count; and, of each review thread, its first comment and its newest 49 further comments, with the thread's total count. The detail SHALL carry how many conversation entries (comments, reviews and thread comments) and how many review threads the read could not include, each counted from what the query received before the account's own pending comments are dropped:

$$\text{omitted} = \max(0,\ \text{total} - \text{received})$$

A BitBucket detail read SHALL count, from its comment listing's reported size, the comments its page cap left out, as omitted conversation entries.

When the detail omits conversation entries, Discussion SHALL say, above the conversation, how many are not shown, without calling them older or newer, since providers order what they leave out differently. When it omits review threads, Discussion's thread index and Files SHALL each say how many are not shown. Each notice SHALL point to the pull request's page on its provider. When nothing is omitted, nothing SHALL be said.

#### Scenario: A busy pull request keeps its newest comments

- **WHEN** a GitHub pull request has 140 conversation comments
- **THEN** the detail holds the newest 100
- **AND** Discussion says 40 comments are not shown, pointing to the pull request's page on GitHub

#### Scenario: A long thread keeps its first comment

- **WHEN** a review thread has 60 comments
- **THEN** the detail holds its first comment and its newest 49
- **AND** the 10 between them are counted as not shown

#### Scenario: Nothing omitted says nothing

- **WHEN** every list a detail read asks for fits its window
- **THEN** neither Discussion nor Files shows a notice of entries not shown

#### Scenario: BitBucket counts what its page cap left

- **WHEN** a BitBucket pull request's comment listing reports 1,200 comments and the read stops at its page cap
- **THEN** the 200 comments it did not read are counted as not shown

### Requirement: Suggested Changes Render as Changes

A fence whose info string is `suggestion`, in pull-request content shown in a review thread, a draft comment or the Finish review sheet, SHALL render under the heading "Suggested change" as a small diff. When the comment is anchored to current lines the view renders, those lines SHALL show as removed and the fence's lines as added. Otherwise, as for an outdated thread, a file not loaded or a general comment, the fence's lines SHALL show as added alone. The fence's text SHALL render as escaped code under every rule of *Pull-Request Content Is Untrusted*, and nothing in it SHALL become markup. Rendering SHALL NOT change the body, apply the change or send anything. A `suggestion` fence anywhere else SHALL render as any other fence.

#### Scenario: A suggestion on current lines
- **WHEN** a thread on new lines 24–25 holds a comment whose `suggestion` fence has one line
- **THEN** the comment shows "Suggested change" with new lines 24 and 25 as removed and the fence's line as added

#### Scenario: An outdated suggestion
- **WHEN** a thread the provider reports outdated holds a `suggestion` fence
- **THEN** the comment shows "Suggested change" with the fence's lines as added only

#### Scenario: A draft's suggestion
- **WHEN** the reviewer adds a comment whose body holds a `suggestion` block on new lines 24–27
- **THEN** the draft card and the Finish review sheet show it as a change against those lines

### Requirement: Pull-Request File Text Reads

`get_pull_request_file_text(reference, path, head, base)` SHALL read one changed file's new version as text, for context expansion (see the *Hidden Context Can Be Expanded* requirement in the `diff-view` capability). It SHALL name the head and base commits the view rendered, and SHALL answer with one of three outcomes:

- `text`, carrying the version's lines;
- `changed`, when no detail is cached, either commit differs from the cached detail's, or no file of the cached detail has that path, after which the view reads the pull request again;
- `failed`, carrying a reason the view words: `deferred` with the time a read becomes possible, `unauthenticated`, `unavailable`, `refused` (a deleted file, a version past 8 MiB, a NUL byte or invalid UTF-8), `transient` or `redirected`.

The pull request's owner and repository SHALL come from the matched row, and the file's new path and the head commit from the cached detail, as an image read takes them (see *Pull-Request Image Reads*). A read SHALL send exactly one request: on GitHub, a contents `GET` of the new path at the head commit with the raw media type; on BitBucket, a `src` `GET` of the new path at the head commit. It SHALL be classified, deadlined and counted against the detail budget as that provider's file or image reads are, SHALL follow no redirect, and SHALL be refused before anything is sent while the provider is disabled, the pull request is not listed, or a path segment is `.` or `..`. The text SHALL be kept with the cached file while the credential generation and the commits stay the same, so a second expansion of the same file sends nothing, and dropped by a read reporting other commits.

#### Scenario: One read serves every expansion of a file
- **WHEN** the reader expands above two hunks of `src/api.ts` in a listed pull request
- **THEN** one request reads `src/api.ts` at the head commit, and the second expansion sends nothing

#### Scenario: A push since the view's read
- **WHEN** the reader expands context after the branch received a push the view has not read
- **THEN** the answer is `changed` and the view reads the pull request again

#### Scenario: A deleted file has no context to read
- **WHEN** a text read is asked for a deleted file
- **THEN** it answers `failed` as refused and sends nothing

### Requirement: Pull-Request Commit Reads

`get_pull_request_commits(reference, head, base)` SHALL read a listed pull request's commits for the rail, newest first, and SHALL answer `commits` (each with its id, headline, author name, commit time and, when it passes the provider's prefix check, its page on the provider; plus the total the provider reports), `changed` (as a text read answers it), or `failed` with the reasons an image read gives. It SHALL send exactly one request:

- on GitHub, one `POST` to `https://api.github.com/graphql` carrying a second read-only query fixed at build time, `SpecForgePullRequestCommits`, whose only variables are the matched row's owner, repository name and number, for the newest 100 commits and their total;
- on BitBucket, one `GET` of the `links.commits` URL the cached detail's payload named, with `pagelen=50`, only when that link passed the checks a detail read applies to payload links and its path is `/2.0/repositories/{workspace}/{repo}/pullrequests/{id}/commits` for the matched row (workspace and repository compared ignoring case), replacing any page length the link names, reading no `next` link.

It SHALL follow no redirect, SHALL be classified, deadlined and counted against the detail budget as that provider's detail requests are, and SHALL be refused before anything is sent while the provider is disabled or the pull request is not listed. A commit's provider page SHALL be kept only when it starts with `https://github.com/` or `https://bitbucket.org/`. Commits that do not include the head commit the view rendered (an id naming it in full or by a prefix of at least seven characters, ignoring case) were read after a push the view has not read: the read SHALL answer `changed` and keep nothing. The commits SHALL be kept with the cached detail while the credential, its generation and its commits stay the same, so showing the rail again sends nothing.

The rail SHALL list each commit's short id, headline (with hidden-character escapes), author and age, and SHALL mark as new every commit after the head commit named by the review progress's last mark; when that commit is not in the list and the list holds every commit, it SHALL mark none and say the history changed since the last mark; when the provider holds more commits than the list, or does not say how many, it SHALL mark every listed commit new and say more than that many are new. While the view shows no detail, the rail SHALL read nothing and say why, in the view's notice, or that the commits show once the pull request is read. A failure SHALL be headed "Commits unavailable", never as an empty list; a deferred read SHALL be read again when its deferral ends. When the provider reports more commits than the list holds, the rail SHALL say how many are shown with the pull request's provider page. Commit links SHALL follow *Desktop Link Opener*.

#### Scenario: Opening a pull request with the rail shown
- **WHEN** commit history is on and the reader opens a listed pull request
- **THEN** one commits read is sent and the rail lists its commits newest first

#### Scenario: Commits since the last look
- **WHEN** the reader last marked a file at commit `abc1234` and two commits were pushed after it
- **THEN** those two commits are marked new

#### Scenario: Showing the rail again reads nothing
- **WHEN** the reader switches away and back to the same pull request with the same commits
- **THEN** no request is sent and the kept commits are shown

#### Scenario: A push between the view's read and the rail's
- **WHEN** a commits read lists commits that do not include the head commit the view rendered
- **THEN** it answers `changed` and keeps nothing

#### Scenario: Detail reads are unchanged
- **WHEN** a BitBucket pull request's detail is read
- **THEN** the detail read sends the same requests it did before, and no commits GET

### Requirement: Generated Files Are Collapsed

A pull request's **generated files** SHALL be those its base commit's root `.gitattributes` marks with `linguist-generated` set, as linguist reads the attribute, by the last matching line, read with git's attribute pattern rules for that file: the attribute set, or given any value but `false` (`linguist-generated`, `=true`, `=1`, `=yes`), SHALL mark the file; `-linguist-generated`, `!linguist-generated` and `linguist-generated=false` SHALL NOT. No other attribute, macro or nested `.gitattributes` SHALL be honoured.

**Never the rules' own file.** A file whose new or old path is the root `.gitattributes`, compared without regard to ASCII case, SHALL never be generated, so neither a change to the rules nor a rename out of them is hidden.

**The base branch's, never the pull request's own.** The attributes SHALL be read at the cached detail's base commit, the base branch's, never at the head and never from the diff: a pull request's own changes to `.gitattributes` SHALL NOT decide which of its files are generated. While a pull request changes `.gitattributes`, Files SHALL say so in a note above its file list, whether or not any file is generated ("This pull request changes .gitattributes; generated files follow the base branch's").

**Collapsed, never skipped.** The base is not always reviewed code: in a stacked pull request, or one retargeted to a branch the author owns, the author writes it too. A generated file SHALL therefore never be skipped and SHALL NOT leave the files to view, as GitHub's convention has it: it SHALL count in "n of m files viewed", Previous and Next SHALL reach it, and it SHALL be marked and unmarked as any file is. Its progress SHALL carry the `generated` flag (see *Review Progress*). The view SHALL label it "Generated (.gitattributes)" in its header and with a quiet "generated" marker in its file-tree row, whose tooltip says it in full, and SHALL start its section collapsed the first time a progress read flags it, once: the reader can expand it, and a later read, a push included, SHALL NOT collapse it again while the view lives. A reader who wants a file out of the review uses their own skip patterns (see *Review Skip Patterns*).

The `.gitattributes` text SHALL come, once per cached detail's base commit and credential, whatever the head, from one **attributes read**, sent when review progress is first asked for at those commits: a GitHub contents `GET` of `.gitattributes` at the base commit, or a BitBucket `src` `GET` of `.gitattributes` at the base commit, scoped, budgeted, deadlined, redirect-free and classified as that provider's file text reads are (see *Pull-Request File Text Reads*). A base that is not a whole commit id (40 hexadecimal digits on GitHub; a payload commit on BitBucket) SHALL send nothing and leave nothing generated. A 404 SHALL mean no file and nothing generated. Any failure SHALL leave nothing generated and SHALL send nothing more until the next detail read of the pull request, which SHALL allow one retry, whether or not it reports new commits. A push while a read is out SHALL keep what it learns. When the attributes are learnt, the service SHALL raise `review-progress-changed` for the pull request. The text SHALL be kept with the cached detail under the terms its files are kept.

#### Scenario: The attributes are read once
- **WHEN** a pull request's progress is asked for twice at the same commits
- **THEN** one attributes read is sent

#### Scenario: No .gitattributes
- **WHEN** the attributes read answers 404
- **THEN** no file is generated and progress is unchanged

#### Scenario: Unset wins when it comes last
- **WHEN** `.gitattributes` holds `*.js linguist-generated` then `src/*.js -linguist-generated`
- **THEN** `src/app.js` is not generated and `dist/app.js` is

#### Scenario: Any value but false sets it
- **WHEN** `.gitattributes` holds `*.js linguist-generated=1` and `*.json linguist-generated=false`
- **THEN** `app.js` is generated and `app.json` is not

#### Scenario: A failed read is retried once per detail read
- **WHEN** the attributes read answers 500, and progress is asked for again
- **THEN** no second read is sent
- **AND** after a re-read of the same commits, the next progress ask sends one read

#### Scenario: A pull request cannot skip its own files
- **WHEN** the base commit has no `.gitattributes` and the pull request adds one holding `src/** linguist-generated`
- **THEN** no file is generated, every changed file under `src/` stays to be viewed
- **AND** Files says the pull request changes `.gitattributes`

#### Scenario: .gitattributes is never generated
- **WHEN** the base commit's `.gitattributes` holds `* linguist-generated` and the pull request changes `.gitattributes`, or renames `.GitAttributes` to `attributes.txt`
- **THEN** that file is not generated, and every other changed file is
- **AND** every file, generated or not, counts among the files to view

#### Scenario: A generated file starts collapsed once
- **WHEN** the reader expands a generated file's section and a later progress read, after a push, still flags it generated
- **THEN** the section stays expanded

#### Scenario: A base that is not a commit id sends nothing
- **WHEN** a GitHub pull request's cached base commit is not 40 hexadecimal digits
- **THEN** no attributes read is sent and no file is generated

### Requirement: GitHub Viewed Marks Can Be Imported

A GitHub detail read's query SHALL also read, for the first 100 changed files, each file's path and `viewerViewedState`, in the same constant query (see *GitHub Detail Reads*), and the detail SHALL carry the paths reported `VIEWED`. A BitBucket detail SHALL carry none. Reading them SHALL send no request beyond the detail read's own.

When some of those paths name listed files whose state here is unviewed or partly viewed, Files SHALL show a notice naming how many ("12 files you marked viewed on GitHub aren't viewed here") with a "Mark them viewed" control. Activating it SHALL mark each such file viewed through the same local write a reader's mark uses, at its current patch, one write per file, in turn, leaving the selection and the file shown as they are, and the notice SHALL then leave. A file whose write fails SHALL be offered again; a file it took SHALL NOT be offered again at the displayed commits, even if the reader unmarks it here, while a file marked on GitHub later SHALL be. When the pull request lists more than the 100 files the detail read reports viewed state for, the notice SHALL say it counted the first 100. Skipped files, files already viewed and files changed since viewed SHALL NOT be marked. Nothing SHALL be written to GitHub, no local mark SHALL change without that activation, and the notice SHALL be dismissible for the displayed commits.

#### Scenario: Continuing a review started on GitHub
- **WHEN** GitHub reports five of a pull request's files viewed and none is viewed here
- **THEN** Files says 5 files you marked viewed on GitHub aren't viewed here
- **AND** Mark them viewed marks those five viewed locally and sends nothing to GitHub

#### Scenario: Local marks win
- **WHEN** a file GitHub reports viewed is changed since viewed here
- **THEN** it is neither counted in the notice nor marked by it

#### Scenario: A failed import is offered again
- **WHEN** the reader activates Mark them viewed for two files and the write of one is refused
- **THEN** the notice comes back offering that one file

#### Scenario: Nothing is imported by itself
- **WHEN** a detail read reports files viewed on GitHub
- **THEN** no local mark changes until the reader activates Mark them viewed
