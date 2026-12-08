# pull-request-worktree-links Specification

## Purpose

Defines how SpecForge joins the pull requests its BitBucket and GitHub pollers list with the repositories and worktrees it tracks: reading each warm repository's remotes lazily and re-reading them only when its git configuration changes, recording each worktree's upstream from the status it already reads, carrying each row's head repository, the matching rule shaped against a fork's same-named branch and the shared branch a worktree was created from, which tracked repositories a pull request belongs to whether or not its branch is checked out, and the links snapshot both transports serve and when a frontend re-reads it.

## Requirements

### Requirement: Repository Remote Identities

For each tracked git repository that is not disabled, the system SHALL read the repository's remotes and their fetch URLs as git resolves them — including `url.<base>.insteadOf` rewrites — with a single git invocation the first time pull-request links are computed for that repository, and SHALL remember the result until the repository's git configuration file changes. A disabled repository SHALL cause no such invocation at any time, whether or not its git configuration changes (see the *Cold Aggregation of Disabled Rows* requirement in the `workspace-registry` capability); a flat (non-git) workspace has no remotes. A change to the repository's remote-tracking refs alone — a fetch, pull or push — SHALL NOT cause the remotes to be re-read.

Each URL SHALL be parsed into a **remote identity** of a transport — SSH for the scp-like and `ssh://` forms, HTTPS for `https://` — a host, and an `owner/name` path, accepting the scp-like form (`git@host:owner/name.git`), `ssh://` URLs with or without a user and port, and `https://` URLs with or without a user and port, ignoring a trailing `.git` and a trailing slash. Host and path SHALL be compared case-insensitively. A URL that fits none of these forms, or whose path is not exactly two segments, SHALL have no identity and SHALL link nothing.

When a repository's git configuration file changes, the system SHALL forget its remembered remotes and SHALL refresh that repository's working-tree status and announce the refresh — the existing announcement that makes every open view re-read — so a changed remote, and an upstream set or changed through configuration alone (`git branch -u`, `git push -u`), take effect without a restart. For a disabled repository this refresh SHALL spawn nothing, as every refresh of a disabled repository does today.

#### Scenario: The usual URL forms parse to the same identity

- **WHEN** a repository's remotes are `git@github.com:Acme/Api.git`, `ssh://git@github.com:22/acme/api`, and `https://user@github.com/acme/api/`
- **THEN** all three parse to the host `github.com` and the path `acme/api`
- **AND** the first two are SSH and the third HTTPS

#### Scenario: An unparseable URL links nothing

- **WHEN** a remote's URL is a local path such as `/srv/git/api.git`
- **THEN** it has no remote identity and no pull request is linked through it

#### Scenario: Remotes are read once and remembered

- **WHEN** links are computed twice for the same repository with no change to its git configuration in between
- **THEN** exactly one git invocation has read its remotes

#### Scenario: A disabled repository reads no remotes

- **WHEN** a registered repository is disabled and its git configuration file is rewritten
- **THEN** no git invocation reads its remotes or its status

#### Scenario: A fetch does not re-read remotes

- **WHEN** `git fetch` updates a tracked repository's remote-tracking refs and leaves its git configuration unchanged
- **THEN** its remotes are not re-read

#### Scenario: A remote change reaches open views

- **WHEN** the user runs `git remote set-url origin` on a tracked repository while SpecForge is open
- **THEN** the repository's remotes are re-read the next time links are computed, and a refresh of the repository is announced
- **AND** links through the old identity disappear and links through the new one appear without a restart

#### Scenario: An upstream set through configuration takes effect

- **WHEN** the user runs `git branch -u origin/feature` in a tracked worktree while SpecForge is open
- **THEN** the worktree's recorded upstream becomes `origin/feature` without any file in the worktree changing

### Requirement: Worktree Upstreams Are Recorded

For each tracked worktree the system SHALL record the upstream of its current branch — the remote and the remote branch it tracks — from the working-tree status it already reads, without an additional git invocation. The upstream SHALL be split into remote and branch by the longest name among the repository's remotes that prefixes it followed by `/`. A worktree with a detached HEAD, a branch without an upstream, or an upstream whose remote is not among the repository's remotes SHALL have no upstream.

#### Scenario: An upstream is split by the known remote names

- **WHEN** a repository has remotes `origin` and `origin/mirror`, and a worktree's upstream is `origin/mirror/feature`
- **THEN** its upstream remote is `origin/mirror` and its upstream branch is `feature`

#### Scenario: Recording upstreams costs no git invocation

- **WHEN** a worktree's status is refreshed
- **THEN** its upstream is recorded from that same status invocation
- **AND** no git invocation is added to the status refresh

### Requirement: Pull-Request Rows Carry Their Head Repository

Every pull-request row, in the BitBucket snapshot and in both lists of the GitHub snapshot, SHALL carry the full name of its **head repository** — the repository its source branch lives in — in addition to the destination repository it already carries: BitBucket's `source.repository.full_name`, GitHub's `headRepository.nameWithOwner`. When the provider reports no head repository (for example, a deleted fork), the field SHALL be empty and the row SHALL link to no worktree.

#### Scenario: A fork's pull request names the fork

- **WHEN** a pull request into `acme/api` comes from the branch `fix` of the fork `ada/api`
- **THEN** its row's destination repository is `acme/api` and its head repository is `ada/api`

#### Scenario: A deleted fork links nothing

- **WHEN** a row's head repository is empty
- **THEN** the row is linked to no worktree

### Requirement: Matching a Pull Request to a Worktree

A worktree $$w$$ SHALL be linked to a pull request $$p$$ exactly when either rule holds, where $$b_p$$ is the pull request's head branch, $$H_p$$ its head repository, $$B_p$$ its destination repository, $$\beta_w$$ the worktree's branch, $$u_w$$ its upstream, $$R$$ the remote identities of the worktree's repository, and $$\simeq$$ is identity agreement as defined below:

$$\text{linked}(w,p) \iff \underbrace{\big(u_w \ne \varnothing \,\wedge\, \iota(u_w.\text{remote}) \simeq H_p \,\wedge\, u_w.\text{branch} = b_p \,\wedge\, (u_w.\text{branch} = \beta_w \vee H_p \ne B_p)\big)}_{\text{upstream rule}} \;\vee\; \underbrace{\big(\beta_w = b_p \,\wedge\, (u_w = \varnothing \vee u_w.\text{branch} \ne \beta_w) \,\wedge\, \exists\, r \in R : r \simeq H_p\big)}_{\text{branch-name rule}}$$

- A remote identity **agrees** with a pull request's head repository when their `owner/name` paths are equal ignoring case and either the remote's host is the pull request's provider host — `github.com` for GitHub, `bitbucket.org` for BitBucket, each also accepting its documented SSH-over-HTTPS host `ssh.github.com` or `altssh.bitbucket.org` — or the remote is an SSH remote whose host is none of those known hosts (an SSH host alias), in which case the path alone decides. An HTTPS remote on any other host SHALL NOT agree.
- Head and destination repositories SHALL be compared ignoring case; branch names SHALL be compared exactly.
- The **upstream rule** SHALL apply when the upstream branch has the same name as the worktree's branch, or when the pull request's head repository differs from its destination — a pull request from a fork, whose local branch may be named differently. An upstream that only records the shared branch a worktree was created from — a differently named branch in the same repository — SHALL NOT link, so a feature worktree created from `develop` is never linked to a pull request whose head is `develop`.
- The **branch-name rule** SHALL match only against the head repository, never the destination repository, so a local branch is never linked to a fork's pull request that merely shares its name; and a worktree whose upstream has the same branch name as the worktree's branch is governed by the upstream rule alone.
- Worktrees without a branch, worktrees the registry does not track, worktrees of disabled repositories, flat workspaces, and rows without a web URL SHALL link nothing.

Links SHALL be many-to-many. A pull request's linked worktrees SHALL be ordered with main worktrees before the others, and by path within each group; a worktree's linked pull requests SHALL be ordered as they appear in their snapshots, BitBucket before GitHub, and within GitHub authored before review-requested.

#### Scenario: A branch pushed with tracking links through its upstream

- **WHEN** a worktree on branch `feature` tracks `origin/feature`, `origin` points at `github.com/acme/api`, and a GitHub pull request into `acme/api` has head `feature` in `acme/api`
- **THEN** the worktree is linked to that pull request by the upstream rule

#### Scenario: A renamed local branch in the same repository does not link

- **WHEN** a worktree on local branch `wip` tracks `origin/feature`, and a pull request into `acme/api` has head `feature` in `acme/api`
- **THEN** the worktree is not linked to that pull request

#### Scenario: A branch pushed without tracking links by name

- **WHEN** a worktree on branch `feature` has upstream `origin/main`, `origin` points at `acme/api`, and a pull request's head is `feature` in `acme/api`
- **THEN** the worktree is linked to that pull request by the branch-name rule

#### Scenario: A worktree branched from a shared branch does not link to its release pull request

- **WHEN** a worktree on branch `feature` was created from `origin/develop` and tracks it, and a pull request from `develop` into `main` is open in the same repository `acme/api`
- **THEN** the worktree is not linked to that pull request

#### Scenario: A fork's same-named branch does not link

- **WHEN** a worktree on branch `main` tracks `origin/main`, `origin` points at `acme/api`, and a pull request into `acme/api` has head `main` in the fork `ada/api`
- **THEN** the worktree is not linked to that pull request

#### Scenario: A checked-out fork links through its upstream

- **WHEN** a repository has a remote `ada` pointing at `github.com/ada/api`, a worktree on local branch `ada-fix` tracks `ada/fix`, and a pull request into `acme/api` has head `fix` in `ada/api`
- **THEN** the worktree is linked to that pull request by the upstream rule

#### Scenario: An SSH alias matches on the path

- **WHEN** a remote's URL is `git@github-work:acme/api.git` and a GitHub pull request's head repository is `acme/api`
- **THEN** that remote agrees with the head repository

#### Scenario: An unknown HTTPS host does not agree

- **WHEN** a remote's URL is `https://gitlab.com/acme/api.git` and a GitHub pull request's head repository is `acme/api`
- **THEN** that remote does not agree with the head repository

#### Scenario: Hosts must agree when both are known

- **WHEN** a remote points at `bitbucket.org/acme/api` and a GitHub pull request's head repository is `acme/api`
- **THEN** that remote does not agree with the head repository

#### Scenario: Two clones both link, in a stated order

- **WHEN** two registered clones of `acme/api`, at `/code/b/api` and `/code/a/api`, each have their main worktree on the pull request's head branch
- **THEN** the pull request is linked to both worktrees, `/code/a/api` first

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

### Requirement: Draft Visibility by Destination Repository
SpecForge SHALL include draft pull requests in its existing GitHub and BitBucket lists and links by default. Settings → Integrations SHALL allow hiding and restoring drafts independently per provider and destination repository. A saved choice SHALL apply to cached rows immediately and persist across restarts.

#### Scenario: An existing installation has no preference
- **WHEN** a provider returns a draft that qualifies for its feed
- **THEN** the draft appears alongside ready pull requests.

#### Scenario: Hide and restore a repository's drafts
- **WHEN** the reader disables draft visibility for one repository
- **THEN** only its draft rows and corresponding worktree links disappear
- **AND** the repository remains available in Settings even if every row was hidden
- **AND** enabling its switch restores the cached drafts.
