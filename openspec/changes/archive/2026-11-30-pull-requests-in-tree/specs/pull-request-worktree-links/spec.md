## ADDED Requirements

### Requirement: Pull Requests Belong to Tracked Repositories

A pull request SHALL **belong to** a tracked git repository exactly when some remote identity of that repository agrees with the pull request's destination repository, or with its head repository when the provider reports one. Agreement SHALL be the identity agreement that the *Matching a Pull Request to a Worktree* requirement defines for a head repository, applied in the same way to the destination repository. With $$R$$ the repository's remote identities, $$B_p$$ the pull request's destination repository, $$H_p$$ its head repository and $$\simeq$$ that agreement:

$$\text{belongs}(p, R) \iff \exists\, r \in R : \big(r \simeq B_p \;\vee\; (H_p \ne \varnothing \,\wedge\, r \simeq H_p)\big)$$

The destination is the repository a reader thinks of as the pull request's own. The head repository covers a clone of the reader's own fork whose only remote is the fork: matching the destination alone would leave that clone's pull requests belonging nowhere.

- The repositories considered SHALL be the tracked git repositories that are not disabled, the same ones whose remotes are read (see *Repository Remote Identities*). No pull request SHALL belong to a disabled repository or to a flat (non-git) workspace.
- A row without a web URL SHALL belong to no repository, because the web URL is the key by which the links snapshot names a pull request.
- Belonging SHALL be many-to-many: a pull request belongs to every tracked clone one of whose remotes agrees, and a repository has every listed pull request that one of its remotes agrees with.
- Belonging SHALL NOT depend on a branch being checked out. The repository of every worktree linked to a pull request SHALL be among the repositories that pull request belongs to, since both link rules require a remote that agrees with the head repository.
- Deciding it SHALL send no network request, SHALL read no credential, and SHALL spawn no git invocation beyond the one that reads a repository's remotes.

#### Scenario: A remote that agrees with the destination

- **WHEN** a tracked repository's `origin` points at `github.com/acme/api` and GitHub lists a pull request into `acme/api` whose head branch is checked out in no tracked worktree
- **THEN** the pull request belongs to that repository
- **AND** it is linked to no worktree

#### Scenario: A fork clone matches on the head repository

- **WHEN** a tracked repository's only remote points at `github.com/ada/api`, and GitHub lists a pull request into `acme/api` whose head repository is `ada/api`
- **THEN** the pull request belongs to that repository, although no remote of it agrees with `acme/api`

#### Scenario: No remote agrees

- **WHEN** GitHub lists a pull request into `acme/docs` from `acme/docs`, and no tracked repository has a remote that agrees with `acme/docs`
- **THEN** the pull request belongs to no tracked repository

#### Scenario: A row without a web URL belongs nowhere

- **WHEN** a listed row's web URL is empty and its destination repository agrees with a tracked repository's remote
- **THEN** the row belongs to no tracked repository

#### Scenario: Two clones both have the pull request

- **WHEN** two tracked clones, at `/code/b/api` and `/code/a/api`, each have a remote pointing at `github.com/acme/api`, and GitHub lists a pull request into `acme/api`
- **THEN** the pull request belongs to both, `/code/a/api` listed first

#### Scenario: A linked worktree's repository is always among them

- **WHEN** a pull request is linked to a worktree by either link rule
- **THEN** the pull request belongs to that worktree's repository

#### Scenario: A disabled repository has no pull request

- **WHEN** a registered repository is disabled and one of its remotes would agree with a listed pull request's destination repository
- **THEN** the pull request does not belong to it
- **AND** no git invocation reads that repository's remotes

#### Scenario: A host that does not agree does not match

- **WHEN** a tracked repository's remote points at `bitbucket.org/acme/api` and GitHub lists a pull request into `acme/api`
- **THEN** the pull request does not belong to that repository

## MODIFIED Requirements

### Requirement: The Pull-Request Links Snapshot

The system SHALL serve a `get_pull_request_links` command on both the desktop and the browser transports returning, for every linked worktree, its path and its linked pull requests — each with provider, number, title, web URL, destination repository, draft flag, checks state, conflicting flag, review summary, and whether it is the viewer's own or awaiting their review — and, for every linked pull request, its web URL and its linked worktrees as repository id, worktree path and branch. It SHALL also return, for every listed pull request that has a web URL, that URL and the ids of the tracked repositories it belongs to (see *Pull Requests Belong to Tracked Repositories*), so that a pull request whose branch is checked out nowhere is still known to be a tracked repository's. That list SHALL hold one entry per such pull request, in the order the pull requests appear in their snapshots: BitBucket, then GitHub authored, then GitHub review-requested. An entry's repository ids SHALL be ordered by path and SHALL hold no duplicate, and a pull request that belongs to no tracked repository SHALL have an entry with no repository id. Every pull request the snapshot was computed from is therefore named: a frontend holding a newer pull-request list can tell a pull request that belongs nowhere from one this snapshot has not been computed for yet. A row without a web URL SHALL have no entry. The snapshot SHALL be computed in the headless application layer from the current pull-request snapshots, the current repository data and the remembered remotes, SHALL make no network request, and SHALL read no credential.

A frontend SHALL re-read the snapshot whenever it re-reads the workspace views and whenever either pull-request snapshot is announced as updated, so a link appears or disappears no later than the next of those announcements.

#### Scenario: The command is a pure read

- **WHEN** `get_pull_request_links` is invoked over the browser transport
- **THEN** it returns the links snapshot
- **AND** no request is sent to any pull-request provider and no host-side effect occurs

#### Scenario: Switching branch updates the link

- **WHEN** the user checks out a pull request's head branch in a tracked worktree
- **THEN** after the worktree's status refresh is announced, the links snapshot links that worktree to the pull request

#### Scenario: Disabling a provider removes its links

- **WHEN** the GitHub feature is disabled
- **THEN** once its snapshot is announced as disabled, the links snapshot contains no GitHub pull request

#### Scenario: A pull request names its repository without a checked-out branch

- **WHEN** a listed pull request belongs to a tracked repository and its head branch is checked out in no tracked worktree
- **THEN** the links snapshot holds an entry with that pull request's web URL and that repository's id
- **AND** the pull request appears among no worktree's linked pull requests

#### Scenario: A pull request of no tracked repository has an empty entry

- **WHEN** a listed pull request with a web URL belongs to no tracked repository
- **THEN** the snapshot's list of repositories holds an entry for its web URL with no repository id

#### Scenario: A row without a web URL has no entry

- **WHEN** a listed pull request carries no web URL
- **THEN** the snapshot's list of repositories holds no entry for it

#### Scenario: Two clones are listed once each, by path

- **WHEN** a pull request belongs to the tracked clones at `/code/b/api` and `/code/a/api`
- **THEN** its entry names `/code/a/api` then `/code/b/api`, each once

### Requirement: An Unchanged Links Snapshot Is Not Re-applied

A frontend SHALL re-read the links snapshot at every point *The Pull-Request Links Snapshot* requirement names: each time it re-reads the workspace views, and each time either pull-request snapshot is announced as updated. A re-read of the workspace views SHALL trigger a links re-read even when the views it returned equal those held, because a remote can change while the views stay equal. When a links read returns a snapshot equal to the one held, the frontend SHALL keep the one it holds. No tree row, chip or window title derived from the links SHALL render again. When the snapshot differs, only the parts showing the changed links SHALL render again.

A later links read SHALL supersede an earlier one still in flight, so an older reply never replaces a newer snapshot. A failed read SHALL leave the held snapshot in place.

#### Scenario: An equal snapshot changes nothing on screen

- **WHEN** a cache notification causes a views read and the links re-read after it returns a snapshot equal to the held one
- **THEN** the links re-read was made
- **AND** no pull-request row of the workspace tree, change-header chip or instance-switcher marker renders again

#### Scenario: A remote change with equal views still updates the links

- **WHEN** a repository's remote is changed so that a listed pull request now matches one of its worktrees, and the views read that follows returns views equal to those held
- **THEN** the links re-read still happens
- **AND** the pull request's row sits in that worktree's branch group after it

## REMOVED Requirements

### Requirement: Pull-Request Rows Lead to Their Worktree

**Reason**: The worktree marker beside a panel row is removed with the panels. A pull request now sits in the workspace tree under the branch it is linked to, beside the changes on that branch, so nothing has to lead from the pull request back to its worktree.

**Migration**: The link is read from the tree: see the *Branch Groups in a Repo Group* requirement in the `spec-browser` capability. The pull-request view's own control that leads to the linked change stays, and now states its destination itself (see the *Linked Change in the Pull-Request View* requirement in the `pull-request-viewer` capability).
