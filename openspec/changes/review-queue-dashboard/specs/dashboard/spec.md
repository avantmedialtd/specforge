## ADDED Requirements

### Requirement: Waiting on You

While at least one pull-request provider is enabled, the Dashboard SHALL show a "Waiting on you" card built from the providers' enabled flags and current snapshots alone, adding no request. It SHALL list, in this fixed order, under these group headings:

1. **Review requested**: the pull requests each snapshot lists as awaiting the account's review;
2. **Changes requested**: the account's own pull requests whose review summary counts at least one request for changes;
3. **Failing checks**: the account's own pull requests whose checks fail and that the second group does not already list.

Within a group, rows SHALL keep their snapshot's order, newest updated first, GitHub's before BitBucket's. No other ordering, score or urgency SHALL be applied. A group with no rows SHALL be omitted. Each row SHALL show the pull request's number, title (with hidden-character escapes), draft marker when it is a draft, repository and provider, and the update badge the tree shows for it (see the *Pull-Request Update Badges* requirement in the `spec-browser` capability), and SHALL open the pull request as its tree row does: in the center pane on activation, in its own window on the new-window gesture. Rows of a stale snapshot SHALL show as stale, as the tree shows them. A row that keeps keyboard focus SHALL keep it when a refresh moves the row. The card SHALL only navigate (see *Read-Only Operation*).

The card SHALL follow each provider's enabled flag, not its snapshot, since a snapshot reads as disabled until its first refresh lands. Each enabled provider SHALL be in one of these states:

- **checking**: no list has landed yet; the card says "Checking <provider>…";
- **signed out**: its credential needs attention; the card says so in the words the tree's notice uses, with the same way to Settings › Integrations;
- **unavailable**: it could not be reached and kept no list; the card says why, as the tree's notice does;
- **listed**: its rows are on the card; a list kept from an earlier refresh, or one missing results (results withheld, workspaces skipped), adds the tree's line for that.

After the groups, the card SHALL show one line for each enabled provider not listed fresh and in full. With no rows, the card SHALL say "Nothing waiting on you" only when every enabled provider is listed fresh and in full; when only some providers are listed, it SHALL say "Nothing waiting on you on" those providers, followed by the others' lines; when none is listed, it SHALL show the lines alone. With every provider's flag off the card SHALL be absent, and while the flags have not been read it SHALL show nothing; it SHALL appear as soon as a flag says a provider is enabled, reserving no space for a provider being checked. The card SHALL show above the Dashboard's empty state when no workspace is registered and when the Dashboard cannot be read.

#### Scenario: A morning queue
- **WHEN** GitHub lists two pull requests awaiting the account's review and one of the account's own with requested changes, and BitBucket lists one awaiting review
- **THEN** the card shows Review requested with the two GitHub rows then the BitBucket row, then Changes requested with the one row

#### Scenario: A failing pull request with requested changes is listed once
- **WHEN** one of the account's own pull requests has requested changes and failing checks
- **THEN** it is listed under Changes requested only

#### Scenario: Nothing waiting
- **WHEN** every enabled provider is listed fresh and in full and nothing matches any group
- **THEN** the card says "Nothing waiting on you"

#### Scenario: A signed-out provider is not "nothing waiting"
- **WHEN** GitHub is listed with nothing for the account and BitBucket is enabled but signed out
- **THEN** the card says "Nothing waiting on you on GitHub"
- **AND** it shows BitBucket's signed-out line with its way to Settings › Integrations

#### Scenario: A cold start
- **WHEN** both providers are enabled and neither snapshot has landed
- **THEN** the card is shown, saying "Checking GitHub…" and "Checking BitBucket…", and not "Nothing waiting on you"
- **AND** when both lists land, the card shows their groups instead

#### Scenario: Both providers disabled
- **WHEN** both providers' flags are off
- **THEN** the Dashboard shows no "Waiting on you" card

#### Scenario: No workspace registered
- **WHEN** no workspace is registered and a provider lists a pull request awaiting the account's review
- **THEN** the card shows that pull request above the Dashboard's empty state

#### Scenario: Opening from the card
- **WHEN** the reader activates a row of the card
- **THEN** the pull request opens in the center pane, as from its tree row

## MODIFIED Requirements

### Requirement: Read-Only Operation

The Dashboard SHALL expose no operation that mutates a spec file, a repository, or any workspace state. Interacting with the Dashboard SHALL only navigate (select a change or a pull request, or follow a provider line to Settings) or render metrics; it SHALL NOT edit specs, toggle task checkboxes, move changes, act on a pull request, or run any git operation that changes history or working-tree state.

Recording observed achievements to the activity log SHALL persist only to the application's data directory and SHALL NOT write into any workspace's `openspec/` tree; this persistence does not constitute a mutation of workspace state.

#### Scenario: No mutating actions are offered

- **WHEN** the user interacts with the Dashboard
- **THEN** no action that edits a spec, toggles a task, archives a change, acts on a pull request, or mutates git state is available
- **AND** the only effect of selecting a Dashboard element is navigation: to a change, to a pull request, or to Settings

#### Scenario: Activity recording does not mutate the workspace

- **WHEN** the Dashboard records an observed achievement
- **THEN** the record is written only to the application's data directory
- **AND** no file under any workspace's `openspec/` tree is created or modified

### Requirement: Dashboard Section Order

The Dashboard SHALL present its sections in a fixed vertical order: the
developer profile and streak, today's progress counts, the "Waiting on you"
card (while a pull-request provider is enabled; see *Waiting on You*), today's
ships feed, the contribution heatmap, then the commit garden. That order SHALL
NOT depend on whether a section is in its quiet state, so no section changes
position as the day's activity accumulates.

The terminal frontend SHALL present the sections it renders in the same relative
order, so the two frontends do not disagree about what the Dashboard leads with.

#### Scenario: Today's ships precedes the heatmap

- **WHEN** the Dashboard renders
- **THEN** the today's ships feed appears above the contribution heatmap
- **AND** it appears below today's progress counts and, when shown, the "Waiting on you" card

#### Scenario: A quiet section does not move its neighbours

- **WHEN** no change has been archived on the viewer's local today
- **THEN** the today's ships feed still occupies its position between the
  sections above it (today's progress counts, then the "Waiting on you" card
  when shown) and the contribution heatmap
- **AND** no section below it moves up the page

#### Scenario: The commit garden is last

- **WHEN** the Dashboard renders
- **THEN** the commit garden is the final section of the Dashboard's content
- **AND** no analytics band is rendered between the heatmap and the garden

#### Scenario: The terminal frontend agrees on the order

- **WHEN** the terminal frontend renders its dashboard screen
- **THEN** its ships-today section appears above its activity section
