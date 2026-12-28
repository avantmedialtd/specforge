## MODIFIED Requirements

### Requirement: Pull-Request Update Badges

The desktop and browser tree SHALL show one passive “Updated” badge on each openable PR row whose build, feedback, head commit or comment count differs from its baseline, kept as the *Update Baselines Are Kept by the Service* requirement says. On hover and to assistive technology the badge SHALL name each kind of news, in this order and joined by " · ": new commits, counted ("2 new commits") when the row carries a commit count and otherwise "New commits"; new comments, counted ("3 new comments"); then "Build updated" and "Feedback updated" as before. Any change of head commit SHALL be named as new commits, counted only when the commit count rose. A comment count that fell, such as comments deleted, SHALL be named as feedback updated rather than counted. A baseline stored before these signals existed SHALL be read, and its first comparison SHALL take the missing signals quietly as the new baseline. The first observation SHALL establish the baseline quietly, and SHALL never replace a baseline a view showing that PR has acknowledged. Until the frontend has received the baselines, it SHALL show no badge and SHALL establish none. Showing the PR in a visible view SHALL acknowledge its current signals across all placements, in every window and every browser tab of the same SpecForge, taking a signal the view has read more recently than the row (its head after a push, the comments after the reader's own action) as unknown rather than as the row's older value, so the next poll adopts it quietly.

#### Scenario: Build changes without a timestamp change

- **WHEN** a listed PR's checks move from pending to failing with the same update time
- **THEN** its ordinary and merged rows show a build update without moving or taking focus

#### Scenario: Review activity changes

- **WHEN** approvals, requested changes, pending reviews, unresolved conversations or open tasks change
- **THEN** the badge reports feedback, including under Other repositories
- **AND** if checks also changed the same badge reports both

#### Scenario: No news

- **WHEN** a PR first appears or only metadata, freshness or list order changes
- **THEN** no update is created and no extra provider read is made

#### Scenario: Updates survive until seen

- **WHEN** an updated PR is still different after a refresh, tree collapse, keyboard focus, reload or restart of SpecForge
- **THEN** the badge remains on all copies of that PR
- **AND** another repository or provider with the same PR number is unaffected

#### Scenario: Reading the PR

- **WHEN** the reader sees the PR in the center pane or a detached PR view
- **THEN** its badge clears and signals received while that view is visible are acknowledged
- **AND** a hidden tab does not acknowledge changes until it becomes visible

#### Scenario: Read in one place, read everywhere

- **WHEN** an updated PR is read in the desktop app while a browser tab of the same SpecForge lists it
- **THEN** its badge clears in the browser tab without a reload
- **AND** it leaves the Dashboard's Recently updated card there

#### Scenario: A push is news
- **WHEN** a listed GitHub PR receives two commits and three comments while its checks stay the same
- **THEN** its row shows Updated, named "2 new commits · 3 new comments"

#### Scenario: An older baseline stays quiet
- **WHEN** a PR's baseline was stored before head commits and comment counts were compared
- **THEN** the first refresh after the update adopts them without showing Updated

#### Scenario: Nothing is badged before the baselines arrive

- **WHEN** the pull-request lists are shown before the frontend has received the baselines
- **THEN** no row carries a badge and no baseline is written
- **AND** once they arrive, a PR that changed since it was last seen is badged

## ADDED Requirements

### Requirement: Update Baselines Are Kept by the Service

The baselines of the *Pull-Request Update Badges* requirement SHALL be kept by the application service in `pull-request-seen.json` in the shared configuration directory, on this machine only and sent to no provider. They SHALL be an ordered list of pairs, a pull request's key and its baseline, oldest first. A key SHALL be `<provider>/<owner>/<repo>/<number>`, the provider `github` or `bitbucket` and the owner and repository in ASCII lower case. A baseline SHALL be `<build>:<feedback>:<head>:<commits>:<comments>`: the build one of `none`, `passing`, `failing` and `pending`; the feedback five counts joined by commas, the approvals, requests for changes, pending reviews, unresolved conversations and open tasks; then the head commit, the commit count and the comment count. Every part but the build SHALL be empty when unknown, and a baseline MAY end after the feedback.

The file SHALL be read afresh by every call and replaced atomically by every write, as the review progress is, so a second SpecForge on the same configuration directory reads what the first stored. A write SHALL hold a lock on `pull-request-seen.json.lock`, beside the file, from the read it is made from until the file is replaced, so that two SpecForges on the same configuration directory never store over each other's writes. A file that does not parse SHALL read as no baselines and SHALL be moved aside before the first write replaces it.

Two commands SHALL carry the baselines on both transports, under the same names and shapes. `get_pull_request_seen` SHALL answer the list. `update_pull_request_seen` SHALL take keys to remove, pairs to seed, baselines to adopt and pairs to set, `{ "seed": [[key, baseline], …], "adopt": [[key, from, to], …], "set": [[key, baseline], …], "remove": [key, …] }` with any of the four left out when empty. It SHALL apply the removals, then the seeds, each stored at the end of the list only while its key holds no baseline, then the adoptions, each storing `to` only while its key holds `from`, then the sets, an adopted or set key moving to the end of the list, and store the result. The frontend SHALL send a first observation as a seed, the signals a baseline lacks as an adoption from that baseline, and an acknowledgement as a set, so that nothing the tree writes replaces what a view acknowledged. A stored value the frontend cannot read as a baseline SHALL be replaced by its row's signals through an adoption from that value. It SHALL refuse a key longer than 512 bytes or empty, a baseline longer than 256 bytes, an adoption's `from` included, and an update that carries more than 2048 entries in any one of its four lists, storing nothing of the call. The list SHALL hold at most 2048 pairs: a write that would exceed it SHALL drop the oldest. Both commands SHALL count as local review-progress operations wherever a requirement grants those: the web server's command mirror (see *Command Transport Mirrors the Desktop Command Surface* in the `web-ui` capability) and the pull-request window's capability (see *Application Commands Are Granted Per Window Kind* in the `pull-request-actions` capability).

After a write that changed the list, the service SHALL raise the notice `pull-request-seen-changed` carrying what changed, `{ "set": [[key, baseline], …], "remove": [key, …] }`: the pairs now stored that were not, and the keys no longer stored. A write that changes nothing SHALL store nothing and raise nothing. Notices SHALL be raised in the order their writes were stored. The frontend SHALL hold the list the service last answered with every notice since applied, and SHALL read the list again before it establishes baselines for a refreshed pull-request list, before it acknowledges a pull request, and when its page becomes visible again, so a notice that went missing neither leaves a badge on a pull request being read nor outlasts the reader's return. A view SHALL acknowledge again at each refreshed row and each time its page becomes visible.

Baselines an earlier version kept in the web view's local storage under `specforge.prSeen.v1` SHALL be sent to the service once, as seeds, so they are stored only for keys the service holds no baseline for, and the local-storage entry SHALL then be removed. While the entry is still held because the service could not store it, the frontend SHALL seed no baseline for a key the entry holds, so that a first observation never stands where the baseline still to be handed over belongs.

#### Scenario: Baselines survive a restart

- **WHEN** a pull request is read, SpecForge is quit and started again, and the pull request has not changed
- **THEN** its row carries no badge
- **AND** `pull-request-seen.json` holds its baseline

#### Scenario: A change reaches every client

- **WHEN** a window acknowledges a pull request through `update_pull_request_seen`
- **THEN** every desktop window and every browser tab of the same service receives `pull-request-seen-changed` naming that pull request's key and new baseline
- **AND** a later `get_pull_request_seen` answers the list with that pair last

#### Scenario: A write that changes nothing is silent

- **WHEN** `update_pull_request_seen` sets a pair that is already stored, seeds a key that holds a baseline, adopts over a baseline that is not the one held and removes a key that is not stored
- **THEN** the file is not written and no notice is raised

#### Scenario: A first observation never replaces an acknowledgement

- **WHEN** a view acknowledges a pull request and the tree's first observation of the same pull request reaches the service after it
- **THEN** the acknowledged baseline stays stored
- **AND** no notice is raised for the seed

#### Scenario: An oversized pair is refused

- **WHEN** `update_pull_request_seen` carries a baseline of 300 bytes beside valid pairs
- **THEN** the command fails and none of its pairs is stored

#### Scenario: A fill-in never replaces an acknowledgement

- **WHEN** the tree adopts a head into the baseline it read, and a view in another window has acknowledged that pull request's new build since
- **THEN** the acknowledged baseline stays stored
- **AND** the pull request being read carries no badge

#### Scenario: An acknowledgement survives a lost notice

- **WHEN** a client missed the notice of another client's acknowledgement, and the reader then looks at that pull request there
- **THEN** its acknowledgement is made from the list the service holds
- **AND** the pull request carries no badge after the next refresh

#### Scenario: A refused acknowledgement is made again

- **WHEN** an acknowledgement could not be stored, and the pull-request list is refreshed with the same signals while the view is still shown
- **THEN** the view acknowledges again and the badge clears

#### Scenario: A value that is no baseline is replaced

- **WHEN** the service holds, for a listed pull request, a value the frontend cannot read as a baseline
- **THEN** the tree replaces it with the row's signals, without a badge
- **AND** later changes of that pull request are badged

#### Scenario: Returning to the page

- **WHEN** a pull request was read elsewhere while a browser tab heard no notice, and the reader returns to that tab
- **THEN** the tab reads the baselines again and the badge clears

#### Scenario: The list is bounded

- **WHEN** a write would leave more than 2048 pairs
- **THEN** the oldest pairs are dropped down to 2048
- **AND** the notice names them as removed

#### Scenario: An update with too many entries is refused

- **WHEN** `update_pull_request_seen` carries 2049 seeds
- **THEN** the command fails and none of its pairs is stored

#### Scenario: Two SpecForges write at once

- **WHEN** the desktop app and a standalone server on the same configuration directory each store an acknowledgement of a different pull request at the same moment
- **THEN** `pull-request-seen.json` holds both baselines

#### Scenario: Another program reads what SpecForge shows

- **WHEN** a local program reads the pull-request lists and `get_pull_request_seen` through the web server
- **THEN** comparing each listed pull request with its baseline tells it which rows SpecForge badges as Updated
- **AND** reading a pull request in SpecForge reaches it as `pull-request-seen-changed`

#### Scenario: Baselines from local storage are adopted once

- **WHEN** a web view that holds baselines under `specforge.prSeen.v1` first receives the service's list
- **THEN** it sends them as seeds, and removes the local-storage entry once they are stored
- **AND** a key the service already holds keeps the service's baseline

#### Scenario: A hand-over that failed is not seeded over

- **WHEN** the service could not store the baselines from local storage, and the pull-request list is refreshed
- **THEN** no baseline is seeded for a pull request local storage holds one for
- **AND** once they are stored, a pull request that changed since its local-storage baseline carries a badge

#### Scenario: An unreadable file is preserved

- **WHEN** `pull-request-seen.json` does not parse
- **THEN** it reads as no baselines
- **AND** the first write moves it aside before replacing it
