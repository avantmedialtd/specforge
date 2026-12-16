## ADDED Requirements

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
