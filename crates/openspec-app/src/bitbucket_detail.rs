//! The pull-request viewer's BitBucket detail read (`pull-request-viewer`:
//! *BitBucket Detail Reads*; `bitbucket-pull-requests`: *Privacy and Safety*;
//! design D7), ported from artifex's client as the list's recipe was.
//!
//! A read sends only GETs, each to `api.bitbucket.org`, none following a
//! redirect, each carrying the credential only in its `Authorization` header:
//!
//! 1. the pull request, `/2.0/repositories/{workspace}/{repo}/pullrequests/{id}`,
//!    for its description, author, branches and commits, and its `links.diff`
//!    and `links.diffstat`;
//! 2. its diffstat, at `links.diffstat`, for counts, and for the status and
//!    rename of every file the diff does not reach, up to
//!    [`DETAIL_MAX_PAGES`] pages;
//! 3. its diff, at `links.diff`, read up to [`DIFF_LIMIT`];
//! 4. its comments, `…/comments?pagelen=100`, up to [`DETAIL_MAX_PAGES`]
//!    pages;
//! 5. its build statuses, `…/statuses?pagelen=100`, one page.
//!
//! It keeps the payload's `links.commits` when it may be followed, and never
//! requests it: a commits read, asked for by the rail, sends that one GET
//! (`pull-request-viewer`: *Pull-Request Commit Reads*).
//!
//! It never requests the pull-request-scoped `/diff` or `/diffstat`, which
//! answer with a redirect: the payload's own links name their destinations.
//! A link taken from a payload, a page's `next` included, is followed only
//! when [`followable`] says so, since the credential goes with it.
//!
//! A read whose payload reports the cached detail's commits and names the
//! links it was read by sends neither 2 nor 3: it reuses the cached files
//! (`pull-request-viewer`: *Detail Re-reads Reuse Unchanged Files*). Reuse
//! is asked only of links that name the payload's own commits as their diff
//! spec (`…:{source}%0D{destination}`), so the files reused are what those
//! very links would serve again, whatever moves a branch without moving the
//! payload's commits.
//!
//! The recipe runs over an injected transport and asks, before each request,
//! whether it may still send, as `crate::github_detail` does. No outcome
//! carries the text of a reply it failed on.
//!
//! A read that fails on a request reports it once, through the caller's
//! `report`, to standard error (`bitbucket-pull-requests`: *Failures Are
//! Reported on Standard Error*): the request by its path template, never its
//! URL, why it failed, and, for a transport failure, the TLS or I/O error's
//! own message. A read stopped between requests, or held back before one,
//! did not fail on a request and reports nothing.

use std::collections::HashMap;
use std::io::Read as _;

use openspec_core::{parse_diff_with_spans, DiffContent, DiffFile, FileStatus, SpannedFile};
use serde_json::Value;

use crate::bitbucket::{
    encode, has_approved, has_requested_changes, same_account, BitbucketLimits, API_BASE,
    DETAIL_MAX_PAGES, USER_AGENT,
};
use crate::gitattributes::ATTRIBUTES_PATH;
use crate::github_detail::{is_commit, VERSION_READ_LIMIT};
use crate::pull_request_cache::{AttributesFetch, CommitsFetch, ImageFetch, TextFetch};
use crate::pull_request_detail::{
    file_path, hunk_digests, ConversationEntry, DetailReviewer, DiffSide, PatchDigest,
    PullRequestCheck, PullRequestCheckState, PullRequestComment, PullRequestCommit,
    PullRequestReference, PullRequestState, ReadCommits, ReadEnd, ReadFile, ReadFiles, ReadLinks,
    ReadParts, ReusedFiles, ReviewState, ReviewThread, Versions,
};
use crate::pull_request_limits::Deadlines;
use crate::pull_requests::saturating_u32;
use crate::quota::parse_rfc3339_to_unix;
use crate::usage_http::{self, Auth, RequestFailure, TransportFailure, UnavailableReason, Verdict};

/// How much of a pull request's diff a read takes. Every file past it is too
/// large to preview, with its diffstat's status, rename and counts.
pub const DIFF_LIMIT: usize = 8 * 1024 * 1024;
/// How much of a JSON page's body a read takes: ureq's own limit for a body
/// read whole.
const JSON_LIMIT: usize = 10 * 1024 * 1024;
/// Comments and statuses asked for per page: BitBucket's largest.
const PAGE_LEN: u32 = 100;
/// The commits a commits read asks for, on its one page, and the most it
/// keeps (`pull-request-viewer`: *Pull-Request Commit Reads*).
pub const COMMITS_PAGE_LEN: usize = 50;
/// Where a link from a payload may lead: the API itself, over `https`, with
/// no user information and no explicit port, beneath `/2.0/`.
const FOLLOWABLE_ROOT: &str = "https://api.bitbucket.org/2.0/";
/// Where a comment's web page may live. Only a link on BitBucket's own site
/// survives into the model, as only one does into a row.
const WEB_URL_PREFIX: &str = "https://bitbucket.org/";

// What a failed read's line names each of its requests by: the path as a
// template, with `{workspace}`, `{repo}`, `{id}` and the diff spec in place of
// the values (`bitbucket-pull-requests`: *Failures Are Reported on Standard
// Error*). A payload link's or a page's own URL never reaches the line.
const PULL_REQUEST_PATH: &str = "/2.0/repositories/{workspace}/{repo}/pullrequests/{id}";
const DIFFSTAT_PATH: &str = "/2.0/repositories/{workspace}/{repo}/diffstat/{spec}";
const DIFF_PATH: &str = "/2.0/repositories/{workspace}/{repo}/diff/{spec}";
const COMMENTS_PATH: &str = "/2.0/repositories/{workspace}/{repo}/pullrequests/{id}/comments";
const STATUSES_PATH: &str = "/2.0/repositories/{workspace}/{repo}/pullrequests/{id}/statuses";

/// What one GET reads: a JSON page, the diff's text, or a file's raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    Json,
    Diff,
    Raw,
}

impl Body {
    /// The `Accept` header artifex sends for it.
    fn accept(self) -> &'static str {
        match self {
            Body::Json => "application/json",
            Body::Diff => "text/plain, */*",
            Body::Raw => "*/*",
        }
    }

    /// How much of it is read: a diff to its ceiling, and a file's version to
    /// one byte past the per-file ceiling, so a longer one is known to be too
    /// large without reading it all.
    fn limit(self) -> usize {
        match self {
            Body::Json => JSON_LIMIT,
            Body::Diff => DIFF_LIMIT,
            Body::Raw => VERSION_READ_LIMIT,
        }
    }
}

/// One reply, reduced to what the read reads off it: its status, its
/// `Retry-After`, and for a 2xx its body, as received, up to its limit. A
/// transport error is no reply, but the [`TransportFailure`] that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) retry_after: Option<String>,
    pub(crate) body: Vec<u8>,
}

impl Reply {
    /// Reads a response into a reply, its body only for a 2xx and only up to
    /// `body`'s limit. A body that cannot be read is a transport failure.
    pub(crate) fn read(
        mut response: ureq::http::Response<ureq::Body>,
        body: Body,
    ) -> Result<Self, TransportFailure> {
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("Retry-After")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let mut bytes = Vec::new();
        if (200..=299).contains(&status) {
            response
                .body_mut()
                .as_reader()
                .take(body.limit() as u64)
                .read_to_end(&mut bytes)
                .map_err(|error| TransportFailure::of(&ureq::Error::from(error)))?;
        }
        Ok(Self {
            status,
            retry_after,
            body: bytes,
        })
    }
}

/// One authenticated GET. The credential is only ever inside the header, and
/// a failure carries only its classified reason and the TLS or I/O error's own
/// message, never the URL or the reply.
// coverage:off — the one real HTTPS GET of a detail read, reached only through `LiveIo`. The reply it gets is read by `Reply::read`, tested on built responses, its failure by `TransportFailure::of`, and every decision it feeds is made in `read_with`, tested over an injected transport.
pub(crate) fn send_get(
    url: &str,
    username: &str,
    token: &str,
    body: Body,
) -> Result<Reply, TransportFailure> {
    let response = usage_http::get_without_redirects(url, Auth::Basic { username, token })
        .header("Accept", body.accept())
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| TransportFailure::of(&error))?;
    Reply::read(response, body)
}
// coverage:on

/// The pull request's own resource, beneath which its comments and statuses
/// lie.
fn pull_request_url(pull_request: &PullRequestReference) -> String {
    format!(
        "{API_BASE}/repositories/{}/{}/pullrequests/{}",
        encode(&pull_request.owner),
        encode(&pull_request.repo),
        pull_request.number,
    )
}

/// Whether a link taken from a payload may be requested, the credential with
/// it: an `https` URL whose host is exactly `api.bitbucket.org`, with no user
/// information and no explicit port, and a path under `/2.0/` that no dot
/// segment, plain or percent-encoded, leads out of. A backslash, which some
/// parsers read as a slash, is refused too.
///
/// The review-action transport shares the guard: no BitBucket review
/// request may go to a URL a call handed over that a payload link could
/// not have named.
pub(crate) fn followable(link: &str) -> bool {
    let Some(rest) = link.strip_prefix(FOLLOWABLE_ROOT) else {
        return false;
    };
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    !path.contains('\\') && !path.split('/').any(is_dot_segment)
}

/// `.` or `..`, with any of its dots written `%2e`.
fn is_dot_segment(segment: &str) -> bool {
    let decoded = segment.to_ascii_lowercase().replace("%2e", ".");
    decoded == "." || decoded == ".."
}

/// The link at `pointer`, when it may be followed.
fn followable_link(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .filter(|link| followable(link))
        .map(str::to_string)
}

/// Whether `link`, a diff or diffstat link from a payload, names `head` and
/// `base` as its diff spec: its path ends `:{head}%0D{base}`, as BitBucket
/// writes a pull request's links, compared case-insensitively, the encoded
/// separator and the hashes alike. Only then does an unchanged link name
/// unchanged content.
fn names_commits(link: &str, head: &str, base: &str) -> bool {
    let path = link.split(['?', '#']).next().unwrap_or_default();
    path.to_ascii_lowercase()
        .ends_with(&format!(":{head}%0d{base}").to_ascii_lowercase())
}

/// One read of `pull_request`, spelt as its matched row spells it, over an
/// injected transport: `get` sends one GET and reads its body as asked.
/// Once the payload's links may be followed, and when both name its
/// commits, `reuse` is asked once with its source and destination commits
/// and its links: when it gives the cached detail's files, the read sends
/// neither the diffstat nor the diff, and carries those
/// (`pull-request-viewer`: *Detail Re-reads Reuse Unchanged Files*). `clear`
/// is asked before every request and ends the read when it may not be sent.
/// A read that fails on a request hands that failure to `report`, once
/// ([`Sent::failure`]); its result is the same either way.
pub(crate) fn read_with(
    pull_request: &PullRequestReference,
    mut get: impl FnMut(&str, Body) -> Result<Reply, TransportFailure>,
    reuse: impl FnOnce(&str, &str, &ReadLinks) -> Option<ReusedFiles>,
    clear: impl Fn() -> Result<(), ReadEnd>,
    limits: &BitbucketLimits,
    now: impl Fn() -> u64,
    report: impl FnOnce(&RequestFailure),
) -> Result<ReadParts, ReadEnd> {
    let mut last = None;
    let read = read_parts(
        pull_request,
        &mut |url: &str, body: Body, template: &'static str| {
            clear()?;
            let reply = get(url, body);
            last = Some(Sent::of(template, &reply));
            verdict(reply, limits, now())
        },
        reuse,
    );
    if let Err(end) = &read {
        if let Some(failure) = last.and_then(|sent| sent.failure(end)) {
            report(&failure);
        }
    }
    read
}

/// The last request a read sent, by its path template, and what came of it:
/// its reply's status, or why it produced none.
struct Sent {
    template: &'static str,
    outcome: Result<u16, TransportFailure>,
}

impl Sent {
    fn of(template: &'static str, reply: &Result<Reply, TransportFailure>) -> Self {
        Self {
            template,
            outcome: reply
                .as_ref()
                .map(|reply| reply.status)
                .map_err(Clone::clone),
        }
    }

    /// What a read that ended with `end`, this its last request, failed on.
    /// Nothing when it did not fail on a request: when it was stopped, or held
    /// back by a deadline or the budget, before its next one. Otherwise the
    /// transport failure; a 429; any other non-success status; or a 2xx reply
    /// the read could not use as it expected.
    fn failure(self, end: &ReadEnd) -> Option<RequestFailure> {
        let reason = match (self.outcome, end) {
            (_, ReadEnd::Abandoned) => return None,
            (Err(failure), _) => return Some(RequestFailure::transport(self.template, failure)),
            (Ok(429), _) => UnavailableReason::RateLimited,
            (Ok(_), ReadEnd::Deferred { .. }) => return None,
            (Ok(status), _) if !(200..=299).contains(&status) => {
                UnavailableReason::HttpStatus { status }
            }
            (Ok(_), _) => UnavailableReason::UnexpectedResponse,
        };
        Some(RequestFailure::because(self.template, reason))
    }
}

/// The read itself, over `fetch`, which sends one GET, names it by its path
/// template, and gives its body or how the read ends.
fn read_parts(
    pull_request: &PullRequestReference,
    fetch: &mut impl FnMut(&str, Body, &'static str) -> Result<Vec<u8>, ReadEnd>,
    reuse: impl FnOnce(&str, &str, &ReadLinks) -> Option<ReusedFiles>,
) -> Result<ReadParts, ReadEnd> {
    let base = pull_request_url(pull_request);
    let read = json(&fetch(&base, Body::Json, PULL_REQUEST_PATH)?)?;
    // A payload that lacks either link, or names one `followable` refuses,
    // is unavailable: the payload parsed, and it says this pull request
    // cannot be read the way the requirement allows.
    let (Some(diffstat), Some(diff)) = (
        followable_link(&read, "/links/diffstat/href"),
        followable_link(&read, "/links/diff/href"),
    ) else {
        return Err(ReadEnd::Unavailable);
    };
    let links = ReadLinks {
        diff,
        diffstat,
        commits: followable_link(&read, "/links/commits/href"),
    };
    let head_commit = text(&read, "/source/commit/hash");
    let base_commit = text(&read, "/destination/commit/hash");
    let reused = [&links.diff, &links.diffstat]
        .into_iter()
        .all(|link| names_commits(link, &head_commit, &base_commit))
        .then(|| reuse(&head_commit, &base_commit, &links))
        .flatten();
    let files = match reused {
        Some(reused) => ReadFiles::Reused(reused),
        None => {
            let (diffstat, size) = pages(fetch, links.diffstat.clone(), DIFFSTAT_PATH)?;
            let diff = fetch(&links.diff, Body::Diff, DIFF_PATH)?;
            let (files, unlisted) = files(&diffstat, size, &diff);
            ReadFiles::Listed { files, unlisted }
        }
    };
    let (comments, size) = pages(
        fetch,
        format!("{base}/comments?pagelen={PAGE_LEN}"),
        COMMENTS_PATH,
    )?;
    let statuses = json(&fetch(
        &format!("{base}/statuses?pagelen={PAGE_LEN}"),
        Body::Json,
        STATUSES_PATH,
    )?)?;

    // The comments the page cap left out, by the listing's own count.
    let omitted_comments = size.map_or(0, |size| size.saturating_sub(comments.len() as u64));
    let (conversation, threads) = conversation_and_threads(&comments);
    let (reviewers, awaited_reviewers) = reviewers(&read);
    Ok(ReadParts {
        head_branch: text(&read, "/source/branch/name"),
        base_branch: text(&read, "/destination/branch/name"),
        checks: checks(&statuses, &head_commit),
        head_commit,
        base_commit,
        author: read
            .pointer("/author/display_name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_string),
        description: read
            .get("description")
            .and_then(Value::as_str)
            .or_else(|| read.pointer("/summary/raw").and_then(Value::as_str))
            .unwrap_or_default()
            .to_string(),
        conversation,
        threads,
        files,
        links: Some(links),
        state: pull_request_state(&text(&read, "/state")),
        reviewers,
        awaited_reviewers,
        // BitBucket's reviewers are people.
        awaited_teams: 0,
        omitted_comments: saturating_u32(omitted_comments),
        omitted_threads: 0,
        // BitBucket keeps no viewed state of its own to bring over.
        provider_viewed: Vec::new(),
    })
}

/// The pull request's state: `OPEN` and `MERGED` as themselves, `DECLINED`
/// and `SUPERSEDED` as closed, and open for a value this version does not
/// know, or none.
fn pull_request_state(state: &str) -> PullRequestState {
    match state {
        "MERGED" => PullRequestState::Merged,
        "DECLINED" | "SUPERSEDED" => PullRequestState::Closed,
        _ => PullRequestState::Open,
    }
}

/// A user's name as the view shows it: their `display_name`, else their
/// `nickname`; `None` for a user with neither.
fn user_name(user: Option<&Value>) -> Option<String> {
    let user = user?;
    ["display_name", "nickname"]
        .into_iter()
        .find_map(|key| {
            user.get(key)
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
        })
        .map(str::to_string)
}

/// The participants other than the author who approved or requested
/// changes, as having done so, and the pull request's reviewers who have
/// done neither, by name: the people the list's review summary counts
/// (design D3).
fn reviewers(pull_request: &Value) -> (Vec<DetailReviewer>, Vec<String>) {
    let author = pull_request.get("author");
    let participants: Vec<&Value> = pull_request
        .get("participants")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|participant| has_approved(participant) || has_requested_changes(participant))
        .collect();
    let responded = participants
        .iter()
        .filter(|participant| !same_account(participant.get("user"), author))
        .filter_map(|participant| {
            let stance = if has_approved(participant) {
                ReviewState::Approved
            } else {
                ReviewState::ChangesRequested
            };
            Some(DetailReviewer {
                name: user_name(participant.get("user"))?,
                stance,
            })
        })
        .collect();
    let awaited = pull_request
        .get("reviewers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|reviewer| {
            !participants
                .iter()
                .any(|participant| same_account(participant.get("user"), Some(reviewer)))
        })
        .filter_map(|reviewer| user_name(Some(reviewer)))
        .collect();
    (responded, awaited)
}

/// The merge base of the cached detail's `head` and `base`, which an image
/// read reads a file's old version at (`pull-request-viewer`: *Pull-Request
/// Image Reads*).
pub(crate) fn merge_base_url(
    pull_request: &PullRequestReference,
    head: &str,
    base: &str,
) -> String {
    format!(
        "{API_BASE}/repositories/{}/{}/merge-base/{}..{}",
        encode(&pull_request.owner),
        encode(&pull_request.repo),
        encode(head),
        encode(base),
    )
}

/// Whether `commit` names a commit as a BitBucket payload spells one: 7 to
/// 40 hexadecimal digits, abbreviated or not. A cached detail's commit goes
/// into a request's path only when it does, so a payload's odd `hash` can
/// never add a path segment or a query.
pub(crate) fn is_payload_commit(commit: &str) -> bool {
    (7..=40).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// One version of a file: `path` at `commit`, each of the path's segments
/// percent-encoded on its own, as a GitHub contents URL's are.
pub(crate) fn src_url(pull_request: &PullRequestReference, commit: &str, path: &str) -> String {
    let path: Vec<String> = path.split('/').map(encode).collect();
    format!(
        "{API_BASE}/repositories/{}/{}/src/{}/{}",
        encode(&pull_request.owner),
        encode(&pull_request.repo),
        encode(commit),
        path.join("/"),
    )
}

/// One image read of an image file of `pull_request`, spelt as its matched
/// row spells it, over an injected transport (`pull-request-viewer`:
/// *Pull-Request Image Reads*; `bitbucket-pull-requests`: *Privacy and
/// Safety*): the `merge-base` GET when `fetch` carries no merge base yet,
/// then a `src` GET of each version the file has, its old path at the merge
/// base and its new path at the head. Every URL is built from the row and the
/// cached detail, never from a payload, and a row whose paths are not
/// `FetchPaths::addressable`, or whose head or base is not
/// [`is_payload_commit`], is unavailable before anything is sent. `clear` is
/// asked before every request and ends the read when it may not be sent.
/// Returns each version's bytes and the merge base they were read by.
pub(crate) fn read_images_with(
    pull_request: &PullRequestReference,
    fetch: &ImageFetch,
    mut get: impl FnMut(&str, Body) -> Result<Reply, TransportFailure>,
    clear: impl Fn() -> Result<(), ReadEnd>,
    limits: &BitbucketLimits,
    now: impl Fn() -> u64,
) -> Result<Versions, ReadEnd> {
    let commits = is_payload_commit(&fetch.head) && is_payload_commit(&fetch.base);
    if !fetch.paths.addressable() || !commits {
        return Err(ReadEnd::Unavailable);
    }
    let mut fetch_one = |url: &str, body: Body| {
        clear()?;
        image_verdict(get(url, body), limits, now())
    };
    let merge_base = match &fetch.merge_base {
        Some(merge_base) => merge_base.clone(),
        None => {
            let url = merge_base_url(pull_request, &fetch.head, &fetch.base);
            merge_base_in(&fetch_one(&url, Body::Json)?)?
        }
    };
    let mut version = |path: Option<&String>, commit: &str| -> Result<Option<Vec<u8>>, ReadEnd> {
        let Some(path) = path else {
            return Ok(None);
        };
        fetch_one(&src_url(pull_request, commit, path), Body::Raw).map(Some)
    };
    let old = version(fetch.paths.old.as_ref(), &merge_base)?;
    let new = version(fetch.paths.new.as_ref(), &fetch.head)?;
    Ok(Versions {
        old,
        new,
        merge_base,
    })
}

/// One file text read of a changed file of `pull_request`
/// (`pull-request-viewer`: *Pull-Request File Text Reads*;
/// `bitbucket-pull-requests`: *Privacy and Safety*), spelt as its matched row
/// spells it, over an injected transport: exactly one `src` GET of the file's
/// new path at the cached head commit, built from the row and the cached
/// detail, read and classified as an image read's version is, so a redirect
/// is redirected and never followed, and no merge base. A file whose paths
/// are not `FetchPaths::addressable`, or whose head is not
/// [`is_payload_commit`], is unavailable before anything is sent.
/// `clear` is asked before the request and ends the read when it may not be
/// sent. Returns the version's bytes, up to one past the per-file ceiling.
pub(crate) fn read_text_with(
    pull_request: &PullRequestReference,
    fetch: &TextFetch,
    mut get: impl FnMut(&str, Body) -> Result<Reply, TransportFailure>,
    clear: impl Fn() -> Result<(), ReadEnd>,
    limits: &BitbucketLimits,
    now: impl Fn() -> u64,
) -> Result<Vec<u8>, ReadEnd> {
    if !fetch.paths.addressable() || !is_payload_commit(&fetch.head) {
        return Err(ReadEnd::Unavailable);
    }
    clear()?;
    let url = src_url(pull_request, &fetch.head, &fetch.new_path);
    image_verdict(get(&url, Body::Raw), limits, now())
}

/// The commits link a payload named, asking for one page of
/// [`COMMITS_PAGE_LEN`]: `pagelen` joins the link's own query, and a fragment,
/// which no request carries, is dropped.
fn commits_url(link: &str) -> String {
    let link = link.split('#').next().unwrap_or_default();
    let (path, query) = link.split_once('?').unwrap_or((link, ""));
    let mut pairs: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.is_empty() && pair.split('=').next() != Some("pagelen"))
        .collect();
    let pagelen = format!("pagelen={COMMITS_PAGE_LEN}");
    pairs.push(&pagelen);
    format!("{path}?{}", pairs.join("&"))
}

/// Whether `link`, a payload's `links.commits`, is the commits listing of
/// `pull_request` itself: its path is `/2.0/repositories/{workspace}/{repo}/
/// pullrequests/{id}/commits` as the matched row spells them, the workspace
/// and repository compared case-insensitively. Any other listing, however
/// [`followable`], is not this pull request's commits.
fn lists_commits_of(link: &str, pull_request: &PullRequestReference) -> bool {
    let path = link.split(['?', '#']).next().unwrap_or_default();
    path.eq_ignore_ascii_case(&format!("{}/commits", pull_request_url(pull_request)))
}

/// One commits read of a pull request (`pull-request-viewer`: *Pull-Request
/// Commit Reads*; `bitbucket-pull-requests`: *Privacy and Safety*), over an
/// injected transport: exactly one GET of the `links.commits` its cached
/// detail's payload named, for one page of [`COMMITS_PAGE_LEN`], following no
/// `next` link, classified as a detail read's requests are, so a redirect is
/// unavailable and never followed. A detail that named no such link, one
/// [`followable`] refuses, or one that is not `pull_request`'s own commits
/// listing ([`lists_commits_of`]) is unavailable before anything is sent. `clear` is
/// asked before the request and ends the read when it may not be sent.
pub(crate) fn read_commits_with(
    pull_request: &PullRequestReference,
    fetch: &CommitsFetch,
    mut get: impl FnMut(&str, Body) -> Result<Reply, TransportFailure>,
    clear: impl Fn() -> Result<(), ReadEnd>,
    limits: &BitbucketLimits,
    now: impl Fn() -> u64,
) -> Result<ReadCommits, ReadEnd> {
    let Some(link) = fetch
        .link
        .as_deref()
        .filter(|link| followable(link) && lists_commits_of(link, pull_request))
    else {
        return Err(ReadEnd::Unavailable);
    };
    clear()?;
    let body = verdict(get(&commits_url(link), Body::Json), limits, now())?;
    commits_in(&json(&body)?)
}

/// A commits page: its commits, newest first as BitBucket lists them, at most
/// [`COMMITS_PAGE_LEN`], and the total: the page's `size` when it gives one,
/// none when it names a `next` page without one, and otherwise the commits it
/// lists. A page without a `values` list is transient.
fn commits_in(page: &Value) -> Result<ReadCommits, ReadEnd> {
    let values = page
        .get("values")
        .and_then(Value::as_array)
        .ok_or(ReadEnd::Transient)?;
    let total = match page.get("size").and_then(Value::as_u64) {
        Some(size) => Some(saturating_u32(size)),
        None if page.get("next").and_then(Value::as_str).is_some() => None,
        None => Some(saturating_u32(values.len() as u64)),
    };
    Ok(ReadCommits {
        commits: values
            .iter()
            .take(COMMITS_PAGE_LEN)
            .filter_map(listed_commit)
            .collect(),
        total,
    })
}

/// One commit of a commits page: its `hash`, the first line of its
/// `message`, its author's account name or, failing that, the name its
/// `author.raw` carries before any address, its `date`, and its
/// `links.html.href` while that is on BitBucket's own site. An entry with no
/// hash is skipped.
fn listed_commit(value: &Value) -> Option<PullRequestCommit> {
    let id = value
        .get("hash")
        .and_then(Value::as_str)
        .filter(|hash| !hash.is_empty())?;
    let message = text(value, "/message");
    let account = value
        .pointer("/author/user/display_name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty());
    let raw = value
        .pointer("/author/raw")
        .and_then(Value::as_str)
        .and_then(|raw| raw.split('<').next())
        .map(str::trim)
        .filter(|name| !name.is_empty());
    Some(PullRequestCommit {
        id: id.to_string(),
        headline: message.lines().next().unwrap_or_default().to_string(),
        author: account.or(raw).map(str::to_string),
        committed_at_unix: value
            .get("date")
            .and_then(Value::as_str)
            .and_then(parse_rfc3339_to_unix)
            .unwrap_or(0),
        url: value
            .pointer("/links/html/href")
            .and_then(Value::as_str)
            .filter(|url| url.starts_with(WEB_URL_PREFIX))
            .map(str::to_string),
    })
}

/// One attributes read of `pull_request` (`pull-request-viewer`: *Generated
/// Files Are Skipped*; `bitbucket-pull-requests`: *Privacy and Safety*),
/// spelt as its matched row spells it, over an injected transport: exactly
/// one `src` GET of the fixed root path `.gitattributes` at the cached base
/// commit, never the head the author controls, built from the row and the
/// cached detail, read and classified as a file text read's is, so a
/// redirect is redirected and never followed, save that a 404 is the answer
/// that the base has no such file: `Ok(None)`. A base that is not
/// [`is_payload_commit`] is unavailable before anything is sent. `clear` is asked before the request and ends the
/// read when it may not be sent. Returns the file's bytes, up to one past
/// the per-file ceiling.
pub(crate) fn read_attributes_with(
    pull_request: &PullRequestReference,
    fetch: &AttributesFetch,
    mut get: impl FnMut(&str, Body) -> Result<Reply, TransportFailure>,
    clear: impl Fn() -> Result<(), ReadEnd>,
    limits: &BitbucketLimits,
    now: impl Fn() -> u64,
) -> Result<Option<Vec<u8>>, ReadEnd> {
    if !is_payload_commit(&fetch.base) {
        return Err(ReadEnd::Unavailable);
    }
    clear()?;
    let reply = get(
        &src_url(pull_request, &fetch.base, ATTRIBUTES_PATH),
        Body::Raw,
    );
    if reply.as_ref().is_ok_and(|reply| reply.status == 404) {
        return Ok(None);
    }
    image_verdict(reply, limits, now()).map(Some)
}

// ---- replies ----

/// An image read's reply: as a detail read's (see [`verdict`]), except that a
/// redirect is redirected, never followed, so the view can say so and link to
/// the file's diff on BitBucket.
fn image_verdict(
    reply: Result<Reply, TransportFailure>,
    limits: &BitbucketLimits,
    now: u64,
) -> Result<Vec<u8>, ReadEnd> {
    match reply {
        Ok(reply) if (300..=399).contains(&reply.status) => Err(ReadEnd::Redirected),
        reply => verdict(reply, limits, now),
    }
}

/// A `merge-base` reply's commit: a JSON object whose `hash` is a
/// 40-character hexadecimal commit. Anything else is transient.
fn merge_base_in(body: &[u8]) -> Result<String, ReadEnd> {
    json(body)?
        .get("hash")
        .and_then(Value::as_str)
        .filter(|hash| is_commit(hash))
        .map(str::to_string)
        .ok_or(ReadEnd::Transient)
}

/// A reply's body, or how the read ends. A 401, or a 403 on any detail GET,
/// is a credential problem, since a 403 means the token lacks a scope the
/// read needs; a 429 sets the shared deadline by the poller's rule; unlike
/// the poller, a redirect or a 404 is unavailable for the pull request; a
/// transport error or any other status is transient (`pull-request-viewer`:
/// *BitBucket Detail Reads*).
fn verdict(
    reply: Result<Reply, TransportFailure>,
    limits: &BitbucketLimits,
    now: u64,
) -> Result<Vec<u8>, ReadEnd> {
    let reply = reply.map_err(|_| ReadEnd::Transient)?;
    match usage_http::classify(reply.status, reply.retry_after.as_deref()) {
        Verdict::Read => Ok(reply.body),
        Verdict::Unauthenticated | Verdict::Forbidden => Err(ReadEnd::Unauthenticated),
        Verdict::RateLimited { retry_after } => {
            limits.rate_limited(retry_after, now);
            Err(ReadEnd::Deferred {
                until: limits.deadlines().held_until(),
            })
        }
        Verdict::NotFound => Err(ReadEnd::Unavailable),
        Verdict::Transient if (300..=399).contains(&reply.status) => Err(ReadEnd::Unavailable),
        Verdict::Transient => Err(ReadEnd::Transient),
    }
}

/// A 2xx page's JSON object. "A successful reply whose body cannot be read
/// as the JSON its request expects SHALL be transient, as on GitHub": a page
/// that does not parse says nothing about the pull request itself, so a
/// later read may succeed. The poller calls such a body unavailable; the
/// detail read does not.
fn json(body: &[u8]) -> Result<Value, ReadEnd> {
    serde_json::from_slice::<Value>(body)
        .ok()
        .filter(Value::is_object)
        .ok_or(ReadEnd::Transient)
}

/// Up to [`DETAIL_MAX_PAGES`] pages of a listing from `first`, following each
/// page's `next` while it may be followed: their `values` in order, and the
/// listing's `size` when a page gives it. A page without a `values` list is
/// transient, as a page that is not JSON is. Every page is named by the
/// listing's `template`.
fn pages(
    fetch: &mut impl FnMut(&str, Body, &'static str) -> Result<Vec<u8>, ReadEnd>,
    first: String,
    template: &'static str,
) -> Result<(Vec<Value>, Option<u64>), ReadEnd> {
    let mut values = Vec::new();
    let mut size = None;
    let mut next = Some(first);
    // A counted `for`, as the poller's workspace listing is: the bound is a
    // property of the loop, and no arithmetic can stretch it.
    for _ in 0..DETAIL_MAX_PAGES {
        let Some(url) = next.take() else {
            break;
        };
        let page = json(&fetch(&url, Body::Json, template)?)?;
        let listed = page
            .get("values")
            .and_then(Value::as_array)
            .ok_or(ReadEnd::Transient)?;
        values.extend(listed.iter().cloned());
        size = size.or_else(|| page.get("size").and_then(Value::as_u64));
        next = followable_link(&page, "/next");
    }
    Ok((values, size))
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

// ---- the files ----

/// One diffstat entry: the counts of a file of the diff text, and the whole
/// of a file the diff did not reach.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Diffstat {
    status: FileStatus,
    old_path: Option<String>,
    new_path: Option<String>,
    added: u32,
    removed: u32,
}

impl Diffstat {
    fn read(value: &Value) -> Option<Self> {
        let path = |side: &str| {
            value
                .get(side)
                .and_then(|entry| entry.get("path"))
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        let (old_path, new_path) = (path("old"), path("new"));
        if old_path.is_none() && new_path.is_none() {
            return None;
        }
        let count = |field: &str| {
            value
                .get(field)
                .and_then(Value::as_u64)
                .map_or(0, saturating_u32)
        };
        Some(Self {
            status: diffstat_status(
                value
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            old_path,
            new_path,
            added: count("lines_added"),
            removed: count("lines_removed"),
        })
    }

    fn path(&self) -> Option<&str> {
        self.new_path.as_deref().or(self.old_path.as_deref())
    }

    /// The file it describes, too large to preview: its diff text lies past
    /// the ceiling, or was never reached.
    fn too_large(self) -> ReadFile {
        ReadFile {
            file: DiffFile {
                old_path: self.old_path,
                new_path: self.new_path,
                old_mode: None,
                new_mode: None,
                status: self.status,
                additions: Some(self.added),
                deletions: Some(self.removed),
                content: DiffContent::TooLarge,
            },
            patch: None,
            hunks: None,
            blob_sha: None,
            fetch: None,
        }
    }
}

/// A diffstat entry's status: `added`, `removed` and `renamed` as named, with
/// no similarity, and `modified`, the conflict states a pull request's
/// diffstat may report, and any status this version does not know, modified.
/// The diffstat names no mode-only change and no type change.
fn diffstat_status(status: &str) -> FileStatus {
    match status {
        "added" => FileStatus::Added,
        "removed" => FileStatus::Deleted,
        "renamed" => FileStatus::Renamed { similarity: None },
        _ => FileStatus::Modified,
    }
}

/// Whether a diff was read to its ceiling, in which case its last section
/// may have been cut short.
fn reached_ceiling(diff: &[u8]) -> bool {
    diff.len() >= DIFF_LIMIT
}

/// Takes every diffstat entry for `path`, summing their counts; `None` when
/// none is. A type change the diffstat lists as a removal and an addition of
/// one path is one file of the diff text.
fn take_counts(diffstat: &mut [Option<Diffstat>], path: &str) -> Option<(u32, u32)> {
    let mut counts: Option<(u32, u32)> = None;
    for slot in diffstat.iter_mut() {
        if let Some(entry) = slot.take_if(|entry| entry.path() == Some(path)) {
            let (added, removed) = counts.unwrap_or((0, 0));
            counts = Some((
                added.saturating_add(entry.added),
                removed.saturating_add(entry.removed),
            ));
        }
    }
    counts
}

/// A file of the diff text, keeping the status, paths and modes its text
/// gives, with the diffstat's counts for its path when it has any. A binary
/// file keeps no counts. A file with text is digested now from its patch
/// text as received, the bytes of `diff` within its spans, for the byte
/// limits and its review key, and each of its hunks from the bytes of its
/// body, for its hunks' review keys, so the diff itself need not outlive the
/// read.
fn text_file(spanned: SpannedFile, counts: Option<(u32, u32)>, diff: &[u8]) -> ReadFile {
    let SpannedFile {
        mut file,
        spans,
        hunk_bodies,
    } = spanned;
    let has_text = matches!(file.content, DiffContent::Hunks { .. });
    if has_text {
        if let Some((added, removed)) = counts {
            file.additions = Some(added);
            file.deletions = Some(removed);
        }
    }
    ReadFile {
        file,
        patch: has_text.then(|| PatchDigest::of(spans.iter().map(|span| &diff[span.clone()]))),
        hunks: has_text.then(|| hunk_digests(hunk_bodies.iter().map(|body| &diff[body.clone()]))),
        blob_sha: None,
        fetch: None,
    }
}

/// The pull request's files: each file of the diff text, joined by path to
/// the diffstat's counts, then every file the diffstat lists that the diff
/// did not reach, too large to preview. A diff read to its ceiling may cut
/// its last section short, so that file is read from the diffstat too, in
/// its place in the diffstat's order. A file of the text with no path at all
/// cannot be keyed, and is left to its diffstat entry.
fn files(diffstat: &[Value], size: Option<u64>, diff: &[u8]) -> (Vec<ReadFile>, u32) {
    let mut entries: Vec<Option<Diffstat>> = diffstat.iter().map(Diffstat::read).collect();
    let mut parsed = parse_diff_with_spans(diff);
    if reached_ceiling(diff) {
        parsed.pop();
    }
    let mut files: Vec<ReadFile> = parsed
        .into_iter()
        .filter_map(|spanned| {
            let path = file_path(&spanned.file)?.to_string();
            let counts = take_counts(&mut entries, &path);
            Some(text_file(spanned, counts, diff))
        })
        .collect();
    files.extend(entries.into_iter().flatten().map(Diffstat::too_large));
    let unlisted = size.unwrap_or(0).saturating_sub(files.len() as u64);
    (files, saturating_u32(unlisted))
}

// ---- comments ----

/// One comment as read, before it is placed in the conversation or a thread.
struct Posted {
    id: u64,
    parent: Option<u64>,
    /// Its inline anchor, when it has one on a path.
    inline: Option<Value>,
    resolved: bool,
    comment: PullRequestComment,
}

impl Posted {
    fn read(value: &Value) -> Option<Self> {
        let id = value.get("id")?.as_u64()?;
        let inline = value
            .get("inline")
            .filter(|inline| {
                inline
                    .get("path")
                    .and_then(Value::as_str)
                    .is_some_and(|path| !path.is_empty())
            })
            .cloned();
        Some(Self {
            id,
            parent: value.pointer("/parent/id").and_then(Value::as_u64),
            inline,
            resolved: value
                .get("resolution")
                .is_some_and(|resolution| !resolution.is_null()),
            comment: PullRequestComment {
                id: id.to_string(),
                author: value
                    .pointer("/user/display_name")
                    .and_then(Value::as_str)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string),
                body: text(value, "/content/raw"),
                posted_at_unix: value
                    .get("created_on")
                    .and_then(Value::as_str)
                    .and_then(parse_rfc3339_to_unix)
                    .unwrap_or(0),
                url: value
                    .pointer("/links/html/href")
                    .and_then(Value::as_str)
                    .filter(|url| url.starts_with(WEB_URL_PREFIX))
                    .map(str::to_string),
                minimized_reason: None,
                deleted: value.get("deleted").and_then(Value::as_bool) == Some(true),
                // BitBucket states no permission: the service stamps both
                // flags from these when it answers the detail.
                viewer_can_edit: false,
                viewer_can_delete: false,
                author_ids: ["/user/uuid", "/user/account_id"]
                    .iter()
                    .filter_map(|field| value.pointer(field).and_then(Value::as_str))
                    .filter(|id| !id.is_empty())
                    .map(str::to_string)
                    .collect(),
            },
        })
    }
}

/// A side and line from a pair of anchor fields: the new side's line when
/// there is one, else the old side's.
fn anchor(inline: &Value, new: &str, old: &str) -> Option<(DiffSide, u32)> {
    let line = |field: &str| {
        inline
            .get(field)
            .and_then(Value::as_u64)
            .and_then(|line| u32::try_from(line).ok())
    };
    match (line(new), line(old)) {
        (Some(line), _) => Some((DiffSide::New, line)),
        (None, Some(line)) => Some((DiffSide::Old, line)),
        (None, None) => None,
    }
}

/// The review thread an inline comment starts: `inline.to` names the new
/// side, `inline.from` the old, and `start_to` or `start_from` the first line
/// of a range. A comment on the whole file has no line, and is on the new
/// side. BitBucket reports no original lines and no outdated flag. Its
/// replies name the root comment as their parent, so it is the thread's
/// reply target, and a deleted one accepts no reply.
fn thread(root: &Posted, inline: &Value) -> ReviewThread {
    let at = anchor(inline, "to", "from");
    let start = anchor(inline, "start_to", "start_from");
    ReviewThread {
        id: root.id.to_string(),
        path: text(inline, "/path"),
        side: at.map_or(DiffSide::New, |(side, _)| side),
        line: at.map(|(_, line)| line),
        start_side: start.map(|(side, _)| side),
        start_line: start.map(|(_, line)| line),
        original_line: None,
        original_start_line: None,
        resolved: root.resolved,
        outdated: false,
        replyable: !root.comment.deleted,
        comments: Vec::new(),
    }
}

/// The comments as the conversation and the review threads. Each comment
/// belongs where its root does, the comment its chain of parents leads to: a
/// root with an inline anchor starts a review thread holding every comment
/// rooted in it, its replies included, and every other comment is the
/// conversation's, a top-level one with its resolution. Both are in
/// submission order, a tie broken by id.
fn conversation_and_threads(comments: &[Value]) -> (Vec<ConversationEntry>, Vec<ReviewThread>) {
    let mut posted: Vec<Posted> = comments.iter().filter_map(Posted::read).collect();
    posted.sort_by_key(|posted| (posted.comment.posted_at_unix, posted.id));
    let index: HashMap<u64, usize> = posted
        .iter()
        .enumerate()
        .map(|(at, posted)| (posted.id, at))
        .collect();
    let root = |mut at: usize| {
        // Bounded by the number of comments, so a cycle of parents ends.
        for _ in 0..posted.len() {
            match posted[at].parent.and_then(|parent| index.get(&parent)) {
                Some(&parent) => at = parent,
                None => break,
            }
        }
        at
    };
    let mut conversation = Vec::new();
    let mut threads: Vec<ReviewThread> = Vec::new();
    let mut thread_of: HashMap<usize, usize> = HashMap::new();
    for (at, comment) in posted.iter().enumerate() {
        let root_at = root(at);
        let root = &posted[root_at];
        match &root.inline {
            Some(inline) => {
                let held = *thread_of.entry(root_at).or_insert_with(|| {
                    threads.push(thread(root, inline));
                    threads.len() - 1
                });
                threads[held].comments.push(comment.comment.clone());
            }
            // BitBucket resolves a top-level comment, never a reply.
            None => conversation.push(ConversationEntry {
                review: None,
                comment: comment.comment.clone(),
                resolved: (root_at == at).then_some(comment.resolved),
            }),
        }
    }
    (conversation, threads)
}

/// BitBucket states no permission on a comment, so the reader may edit and
/// delete exactly the conversation comments that name one of `actor_ids` as
/// their author and are not deleted (`pull-request-actions`: *Conversation
/// Comment Actions*). Every other comment, and every review thread's, reads
/// `false`; with no actor id nothing is the reader's.
pub(crate) fn stamp_ownership(conversation: &mut [ConversationEntry], actor_ids: &[String]) {
    for entry in conversation {
        let comment = &mut entry.comment;
        let own = !comment.deleted && comment.author_ids.iter().any(|id| actor_ids.contains(id));
        comment.viewer_can_edit = own;
        comment.viewer_can_delete = own;
    }
}

// ---- checks ----

/// A build status's state.
fn status_state(state: Option<&str>) -> PullRequestCheckState {
    match state {
        Some("SUCCESSFUL") => PullRequestCheckState::Passing,
        Some("FAILED") => PullRequestCheckState::Failing,
        Some("INPROGRESS") => PullRequestCheckState::Pending,
        Some("STOPPED") => PullRequestCheckState::Cancelled,
        _ => PullRequestCheckState::Unknown,
    }
}

/// artifex's `sameCommit`: two hashes name one commit when the shorter is a
/// prefix of the longer, since a list carries a short hash and a status the
/// full one.
fn same_commit(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// The build statuses of the source head commit, as artifex's
/// `summarizeBuilds` keeps them: one whose commit prefix-matches `head`, or
/// that names no commit. `…/statuses` covers every commit of the pull
/// request, and a build of an earlier one says nothing of the head. With the
/// head unknown, every status is kept, as an empty hash prefixes any.
fn checks(statuses: &Value, head: &str) -> Vec<PullRequestCheck> {
    let field = |status: &Value, name: &str| {
        status
            .get(name)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    statuses
        .get("values")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|status| {
            status
                .pointer("/commit/hash")
                .and_then(Value::as_str)
                .is_none_or(|hash| same_commit(hash, head))
        })
        .map(|status| PullRequestCheck {
            name: field(status, "name")
                .or_else(|| field(status, "key"))
                .unwrap_or_default(),
            state: status_state(status.get("state").and_then(Value::as_str)),
            url: field(status, "url"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitbucket::BitbucketDeadline;
    use crate::events::PullRequestProvider;
    use crate::usage_http::test_response;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::cell::RefCell;

    const NOW: u64 = 1_800_000_000;
    const BASE: &str = "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7";
    const DIFFSTAT: &str = "https://api.bitbucket.org/2.0/repositories/acme/api/diffstat/acme/api:abc123def456%0D0123456789ab?from_pullrequest_id=7&topic=true";
    const DIFF: &str = "https://api.bitbucket.org/2.0/repositories/acme/api/diff/acme/api:abc123def456%0D0123456789ab?from_pullrequest_id=7&topic=true";

    fn acme() -> PullRequestReference {
        PullRequestReference {
            provider: PullRequestProvider::Bitbucket,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number: 7,
        }
    }

    fn ok(body: impl Into<Vec<u8>>) -> Result<Reply, TransportFailure> {
        Ok(Reply {
            status: 200,
            retry_after: None,
            body: body.into(),
        })
    }

    fn status(code: u16) -> Result<Reply, TransportFailure> {
        Ok(Reply {
            status: code,
            retry_after: None,
            body: Vec::new(),
        })
    }

    /// A request that timed out, producing no reply.
    fn timed_out() -> TransportFailure {
        TransportFailure {
            reason: UnavailableReason::Timeout,
            message: Some("timeout: global".to_string()),
        }
    }

    fn payload() -> Value {
        json!({
            "id": 7,
            "title": "Add rate limits",
            "description": "Adds **rate limits**.",
            "author": { "display_name": "Ada Lovelace", "uuid": "{ada}" },
            "source": {
                "branch": { "name": "feature/limits" },
                "commit": { "hash": "abc123def456" },
                "repository": { "full_name": "acme/api" }
            },
            "destination": {
                "branch": { "name": "main" },
                "commit": { "hash": "0123456789ab" },
                "repository": { "full_name": "acme/api" }
            },
            "links": {
                "diff": { "href": DIFF },
                "diffstat": { "href": DIFFSTAT },
                "html": { "href": "https://bitbucket.org/acme/api/pull-requests/7" }
            }
        })
    }

    fn diffstat_entry(
        status: &str,
        old: Option<&str>,
        new: Option<&str>,
        added: u64,
        removed: u64,
    ) -> Value {
        let side = |path: Option<&str>| path.map_or(Value::Null, |path| json!({ "path": path }));
        json!({
            "type": "diffstat", "status": status,
            "lines_added": added, "lines_removed": removed,
            "old": side(old), "new": side(new),
        })
    }

    /// A scripted BitBucket: the pull request, its diffstat and comment
    /// pages, its diff and its statuses, each overridable by URL prefix;
    /// every request recorded with the body it asked for, and every failure
    /// a read reports.
    struct Api {
        payload: Value,
        diffstat: Vec<Vec<Value>>,
        diff: Vec<u8>,
        comments: Vec<Vec<Value>>,
        statuses: Vec<Value>,
        replies: Vec<(String, Result<Reply, TransportFailure>)>,
        requested: RefCell<Vec<(String, Body)>>,
        reported: RefCell<Vec<RequestFailure>>,
    }

    impl Api {
        fn new() -> Self {
            Self {
                payload: payload(),
                diffstat: vec![vec![diffstat_entry("modified", Some("README.md"), Some("README.md"), 1, 1)]],
                diff: b"diff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -1 +1 @@\n-old\n+new\n".to_vec(),
                comments: vec![Vec::new()],
                statuses: Vec::new(),
                replies: Vec::new(),
                requested: RefCell::new(Vec::new()),
                reported: RefCell::new(Vec::new()),
            }
        }

        /// Answers every URL starting with `prefix` with `reply`.
        fn reply(mut self, prefix: &str, reply: Result<Reply, TransportFailure>) -> Self {
            self.replies.push((prefix.to_string(), reply));
            self
        }

        /// Page `page` of a listing of `pages`, with a `next` link to the
        /// following one.
        fn page(
            pages: &[Vec<Value>],
            page: usize,
            next: impl Fn(usize) -> String,
        ) -> Result<Reply, TransportFailure> {
            let values = pages.get(page - 1).cloned().unwrap_or_default();
            let mut body = json!({ "values": values, "pagelen": 100, "page": page });
            if page < pages.len() {
                body["next"] = json!(next(page + 1));
            }
            ok(body.to_string())
        }

        fn get(&self, url: &str, body: Body) -> Result<Reply, TransportFailure> {
            self.requested.borrow_mut().push((url.to_string(), body));
            if let Some((_, reply)) = self
                .replies
                .iter()
                .find(|(prefix, _)| url.starts_with(prefix.as_str()))
            {
                return reply.clone();
            }
            let page = url
                .split_once("page=")
                .and_then(|(_, rest)| rest.split('&').next()?.parse().ok())
                .unwrap_or(1);
            if url == BASE {
                ok(self.payload.to_string())
            } else if url.starts_with(DIFFSTAT) {
                Self::page(&self.diffstat, page, |next| {
                    format!("{DIFFSTAT}&page={next}")
                })
            } else if url == DIFF {
                // The transport reads a diff to its ceiling, and no further.
                ok(self.diff[..self.diff.len().min(Body::Diff.limit())].to_vec())
            } else if url.starts_with(&format!("{BASE}/comments")) {
                Self::page(&self.comments, page, |next| {
                    format!("{BASE}/comments?pagelen=100&page={next}")
                })
            } else if url.starts_with(&format!("{BASE}/statuses")) {
                ok(json!({ "values": self.statuses }).to_string())
            } else {
                panic!("unscripted request: {url}")
            }
        }

        fn read(&self) -> Result<ReadParts, ReadEnd> {
            self.read_under(&BitbucketLimits::new(), || Ok(()))
        }

        fn read_under(
            &self,
            limits: &BitbucketLimits,
            clear: impl Fn() -> Result<(), ReadEnd>,
        ) -> Result<ReadParts, ReadEnd> {
            self.read_reusing(limits, clear, |_, _, _| None)
        }

        /// A read asking `reuse` for the cached files.
        fn read_reusing(
            &self,
            limits: &BitbucketLimits,
            clear: impl Fn() -> Result<(), ReadEnd>,
            reuse: impl FnOnce(&str, &str, &ReadLinks) -> Option<ReusedFiles>,
        ) -> Result<ReadParts, ReadEnd> {
            read_with(
                &acme(),
                |url, body| self.get(url, body),
                reuse,
                clear,
                limits,
                || NOW,
                |failure| self.reported.borrow_mut().push(failure.clone()),
            )
        }

        /// Every failure the reads so far reported, as their lines.
        fn lines(&self) -> Vec<String> {
            self.reported
                .borrow()
                .iter()
                .map(|failure| failure.line("bitbucket"))
                .collect()
        }

        fn urls(&self) -> Vec<String> {
            self.requested
                .borrow()
                .iter()
                .map(|(url, _)| url.clone())
                .collect()
        }
    }

    fn parts_of(api: &Api) -> ReadParts {
        api.read().expect("the read succeeds")
    }

    // ------------------------------------------------------------ requests

    /// `pull-request-viewer`: *A read sends its five GETs*.
    #[test]
    fn a_read_whose_listings_fit_one_page_sends_five_gets_to_the_api() {
        let api = Api::new();
        parts_of(&api);
        assert_eq!(
            *api.requested.borrow(),
            [
                (BASE.to_string(), Body::Json),
                (DIFFSTAT.to_string(), Body::Json),
                (DIFF.to_string(), Body::Diff),
                (format!("{BASE}/comments?pagelen=100"), Body::Json),
                (format!("{BASE}/statuses?pagelen=100"), Body::Json),
            ]
        );
        for url in api.urls() {
            assert!(url.starts_with("https://api.bitbucket.org/2.0/"), "{url}");
            assert!(
                !url.starts_with(&format!("{BASE}/diff")),
                "the pull-request-scoped diff: {url}"
            );
        }
    }

    // ------------------------------------------------------------ reuse

    /// What a cached detail would give a re-read: no files, three unlisted,
    /// and a merge base.
    fn snapshot() -> ReusedFiles {
        ReusedFiles {
            files: Vec::new(),
            cached: Vec::new(),
            unlisted_files: 3,
            merge_base: Some("c".repeat(40)),
        }
    }

    fn payload_links() -> ReadLinks {
        ReadLinks {
            diff: DIFF.to_string(),
            diffstat: DIFFSTAT.to_string(),
            commits: None,
        }
    }

    /// `pull-request-viewer`: *A re-read of the same commits sends three
    /// GETs*; `bitbucket-pull-requests`: *A reusing read sends nothing to the
    /// diff links*. `reuse` is asked with the payload's commits and links as
    /// they came, and the read carries the cached files and their count.
    #[test]
    fn a_reuse_hit_sends_the_pull_request_its_comments_and_its_statuses() {
        let api = Api::new();
        let asked = RefCell::new(Vec::new());
        let parts = api
            .read_reusing(
                &BitbucketLimits::new(),
                || Ok(()),
                |head, base, links| {
                    asked
                        .borrow_mut()
                        .push((head.to_string(), base.to_string(), links.clone()));
                    Some(snapshot())
                },
            )
            .expect("the read succeeds");
        assert_eq!(
            asked.into_inner(),
            [(
                "abc123def456".to_string(),
                "0123456789ab".to_string(),
                payload_links()
            )]
        );
        assert_eq!(
            api.urls(),
            [
                BASE.to_string(),
                format!("{BASE}/comments?pagelen=100"),
                format!("{BASE}/statuses?pagelen=100"),
            ]
        );
        assert_eq!(parts.files, ReadFiles::Reused(snapshot()));
        assert_eq!(parts.files.unlisted(), 3);
        assert_eq!(parts.links, Some(payload_links()));
        assert_eq!(parts.description, "Adds **rate limits**.");
        assert_eq!(parts.head_commit, "abc123def456");
        assert_eq!(parts.base_commit, "0123456789ab");
    }

    /// A miss sends all five GETs, and still names the links it read by.
    #[test]
    fn a_reuse_miss_sends_five_gets() {
        let api = Api::new();
        let asked = RefCell::new(0);
        let parts = api
            .read_reusing(
                &BitbucketLimits::new(),
                || Ok(()),
                |_, _, _| {
                    *asked.borrow_mut() += 1;
                    None
                },
            )
            .expect("the read succeeds");
        assert_eq!(asked.into_inner(), 1);
        assert_eq!(api.urls().len(), 5);
        assert!(matches!(parts.files, ReadFiles::Listed { ref files, .. } if files.len() == 1));
        assert_eq!(parts.links, Some(payload_links()));
    }

    /// A payload whose links may not be followed is unavailable, and never
    /// asks for reuse, whatever the cache holds.
    #[test]
    fn an_unfollowable_link_never_asks_for_reuse() {
        for field in ["diff", "diffstat"] {
            let mut api = Api::new();
            api.payload["links"][field]["href"] = json!("https://bitbucket.org/acme/api/diff/x");
            let read = api.read_reusing(
                &BitbucketLimits::new(),
                || Ok(()),
                |_, _, _| panic!("no reuse of an unfollowable link"),
            );
            assert_eq!(read, Err(ReadEnd::Unavailable), "{field}");
            assert_eq!(api.urls(), [BASE], "{field}");
        }
    }

    /// Reuse is asked only while both links name the payload's own commits:
    /// a link of another spec, or a payload whose commits it does not name,
    /// reads the files in full.
    #[test]
    fn a_link_that_does_not_name_the_payloads_commits_never_asks_for_reuse() {
        let elsewhere = "https://api.bitbucket.org/2.0/repositories/acme/api/diff/acme/api:feature%0Dmain?topic=true";
        for (field, link, source, destination) in [
            ("diff", elsewhere, "abc123def456", "0123456789ab"),
            ("diffstat", elsewhere, "abc123def456", "0123456789ab"),
            ("diff", DIFF, "fedcba987654", "0123456789ab"),
            ("diff", DIFF, "abc123def456", "ba9876543210"),
        ] {
            let mut api = Api::new();
            api.payload["links"][field]["href"] = json!(link);
            api.payload["source"]["commit"]["hash"] = json!(source);
            api.payload["destination"]["commit"]["hash"] = json!(destination);
            let api = api.reply(elsewhere, ok(json!({ "values": [] }).to_string()));
            let read = api.read_reusing(
                &BitbucketLimits::new(),
                || Ok(()),
                |_, _, _| panic!("no reuse of a link that names other commits"),
            );
            assert!(read.is_ok(), "{field} {source} {destination}");
            assert_eq!(api.urls().len(), 5, "{field} {source} {destination}");
        }
    }

    /// The diff spec is read off the path alone, in either case of its
    /// encoded separator, and must end it.
    #[test]
    fn a_link_names_its_commits_at_the_end_of_its_path() {
        assert!(names_commits(DIFF, "abc123def456", "0123456789ab"));
        assert!(names_commits(
            "https://api.bitbucket.org/2.0/repositories/a/b/diff/a/b:ABC%0d012#x",
            "abc",
            "012"
        ));
        assert!(!names_commits(DIFF, "abc123def456", "0123456789"));
        assert!(!names_commits(DIFF, "bc123def456", "0123456789ab"));
        assert!(!names_commits(
            "https://api.bitbucket.org/2.0/repositories/a/b/diff/a/b:abc%0D012/x",
            "abc",
            "012"
        ));
        assert!(!names_commits(
            "https://api.bitbucket.org/2.0/repositories/a/b/diff/a/b?spec=:abc%0D012",
            "abc",
            "012"
        ));
    }

    /// A 429 on the comments GET of a reusing read sets the shared deadline
    /// and sends nothing more.
    #[test]
    fn a_rate_limited_comments_page_of_a_reusing_read_sets_the_deadline() {
        let limits = BitbucketLimits::new();
        let api = Api::new().reply(&format!("{BASE}/comments"), status(429));
        let read = api.read_reusing(&limits, || Ok(()), |_, _, _| Some(snapshot()));
        assert_eq!(read, Err(ReadEnd::Deferred { until: NOW + 300 }));
        assert_eq!(limits.deadlines(), BitbucketDeadline { until: NOW + 300 });
        assert_eq!(
            api.urls(),
            [BASE.to_string(), format!("{BASE}/comments?pagelen=100")]
        );
    }

    #[test]
    fn the_pull_requests_segments_are_encoded() {
        let pull_request = PullRequestReference {
            owner: "my ws".to_string(),
            repo: "a/b".to_string(),
            ..acme()
        };
        assert_eq!(
            pull_request_url(&pull_request),
            "https://api.bitbucket.org/2.0/repositories/my%20ws/a%2Fb/pullrequests/7"
        );
    }

    /// `bitbucket-pull-requests`: *A payload link off the API is not
    /// followed*: a foreign `links.diff` or `links.diffstat` is never
    /// requested, and the read is unavailable.
    #[test]
    fn a_foreign_payload_link_is_never_requested() {
        for link in [
            "https://bitbucket.org/acme/api/diff/x",
            "http://api.bitbucket.org/2.0/repositories/acme/api/diff/x",
            "https://user@api.bitbucket.org/2.0/repositories/acme/api/diff/x",
            "https://user:pass@api.bitbucket.org/2.0/repositories/acme/api/diff/x",
            "https://api.bitbucket.org:443/2.0/repositories/acme/api/diff/x",
            "https://api.bitbucket.org/1.0/repositories/acme/api/diff/x",
            "https://api.bitbucket.org/internal/diff/x",
            "https://api.bitbucket.org.evil.example/2.0/diff/x",
            "https://api.bitbucket.org/2.0/../internal/diff/x",
            "https://api.bitbucket.org/2.0/repositories/../../internal",
            "https://api.bitbucket.org/2.0/%2e%2e/internal",
            "https://api.bitbucket.org/2.0/.%2E/internal",
            "https://api.bitbucket.org/2.0/%2E./internal",
            "https://api.bitbucket.org/2.0/./x",
            "https://api.bitbucket.org/2.0/x\\..\\..\\internal",
        ] {
            for field in ["diff", "diffstat"] {
                let mut api = Api::new();
                api.payload["links"][field]["href"] = json!(link);
                assert_eq!(api.read(), Err(ReadEnd::Unavailable), "{field}: {link}");
                assert_eq!(api.urls(), [BASE], "{field}: {link}");
            }
        }
        // A payload with no link at all is no better.
        let mut api = Api::new();
        api.payload["links"] = json!({});
        assert_eq!(api.read(), Err(ReadEnd::Unavailable));
    }

    /// "A payload that lacks its `links.diff` or `links.diffstat`, or names
    /// one this read would not follow, SHALL be unavailable": either link
    /// missing on its own, or not a string, ends the read after the pull
    /// request's own GET.
    #[test]
    fn a_payload_lacking_either_link_is_unavailable() {
        for field in ["diff", "diffstat"] {
            for lacking in [json!(null), json!({}), json!({ "href": 7 })] {
                let mut api = Api::new();
                api.payload["links"][field] = lacking.clone();
                assert_eq!(api.read(), Err(ReadEnd::Unavailable), "{field}: {lacking}");
                assert_eq!(api.urls(), [BASE], "{field}: {lacking}");
            }
        }
    }

    /// The links BitBucket itself writes are followed: a revision range
    /// joined by an encoded carriage return, a query, and a dot-dot in the
    /// query rather than the path.
    #[test]
    fn the_api_s_own_links_are_followed() {
        for link in [
            DIFF,
            DIFFSTAT,
            "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7/comments?page=2",
            "https://api.bitbucket.org/2.0/x?next=../..#..",
            "https://api.bitbucket.org/2.0/a.b/..c/c../.%2e2",
        ] {
            assert!(followable(link), "{link}");
        }
        assert!(is_dot_segment(".") && is_dot_segment("..") && is_dot_segment("%2E%2e"));
        assert!(!is_dot_segment("...") && !is_dot_segment("a..") && !is_dot_segment(""));
    }

    /// A page's `next` off the API is not followed either: the listing ends
    /// there.
    #[test]
    fn a_foreign_next_link_ends_the_listing() {
        let api = Api::new().reply(
            &format!("{BASE}/comments"),
            ok(
                json!({ "values": [], "next": "https://evil.example/2.0/comments?page=2" })
                    .to_string(),
            ),
        );
        parts_of(&api);
        assert_eq!(api.urls().len(), 5);
        assert!(api.urls().iter().all(|url| !url.contains("evil.example")));
    }

    /// `pull-request-viewer`: *Pagination is capped*: fourteen comment pages
    /// stop at ten, as do eleven diffstat pages.
    #[test]
    fn fourteen_comment_pages_stop_at_ten() {
        let mut api = Api::new();
        api.comments = (0..14).map(|_| Vec::new()).collect();
        api.diffstat = (0..11).map(|_| Vec::new()).collect();
        parts_of(&api);
        let count = |part: &str| api.urls().iter().filter(|url| url.contains(part)).count();
        assert_eq!(count("/comments"), 10);
        assert_eq!(count("/diffstat/"), 10);
        assert_eq!(DETAIL_MAX_PAGES, 10);
    }

    // ------------------------------------------------------------ the diff

    /// A new file's section of `lines` added lines, a kibibyte each.
    fn section(name: &str, lines: usize) -> Vec<u8> {
        let mut text = format!(
            "diff --git a/{name} b/{name}\nnew file mode 100644\n--- /dev/null\n+++ b/{name}\n@@ -0,0 +1,{lines} @@\n"
        )
        .into_bytes();
        for _ in 0..lines {
            text.push(b'+');
            text.extend(std::iter::repeat_n(b'x', 1_022));
            text.push(b'\n');
        }
        text
    }

    /// `pull-request-viewer`: *A huge diff stops at its ceiling*. A 9 MiB
    /// diff is read to 8 MiB: the files it holds whole keep their hunks, and
    /// the one the ceiling cuts and every one past it are too large, with
    /// their diffstat's status, paths and counts, a rename's included.
    #[test]
    fn a_nine_mebibyte_diff_stops_at_eight_and_its_later_files_are_too_large() {
        let mut api = Api::new();
        api.diff = (1..=9)
            .flat_map(|n| section(&format!("f{n}.txt"), 1_024))
            .collect();
        assert!(api.diff.len() > 9 * 1024 * 1024);
        let mut entries: Vec<Value> = (1..=8)
            .map(|n| diffstat_entry("added", None, Some(&format!("f{n}.txt")), 1_024, 0))
            .collect();
        entries.push(diffstat_entry(
            "renamed",
            Some("old/f9.txt"),
            Some("f9.txt"),
            1_024,
            0,
        ));
        api.diffstat = vec![entries];
        let files = parts_of(&api).files.listed();
        assert_eq!(files.len(), 9);
        for (n, read) in files.iter().enumerate() {
            let file = &read.file;
            let name = format!("f{}.txt", n + 1);
            assert_eq!(file.new_path.as_deref(), Some(name.as_str()));
            assert_eq!(
                (file.additions, file.deletions),
                (Some(1_024), Some(0)),
                "{name}"
            );
            if n < 7 {
                assert!(
                    matches!(&file.content, DiffContent::Hunks { hunks } if hunks.len() == 1),
                    "{name}"
                );
                assert_eq!(
                    (file.status, file.new_mode.as_deref()),
                    (FileStatus::Added, Some("100644"))
                );
            } else {
                assert_eq!(file.content, DiffContent::TooLarge, "{name}");
                assert_eq!(read.patch, None);
            }
        }
        // The cut file and the rename past the ceiling, from the diffstat.
        assert_eq!(files[7].file.status, FileStatus::Added);
        let renamed = &files[8].file;
        assert_eq!(renamed.status, FileStatus::Renamed { similarity: None });
        assert_eq!(renamed.old_path.as_deref(), Some("old/f9.txt"));
    }

    /// Exactly the ceiling may hide a cut; a byte under it is the whole diff.
    #[test]
    fn a_diff_read_to_exactly_its_ceiling_is_taken_as_cut() {
        assert!(reached_ceiling(&vec![b'x'; DIFF_LIMIT]));
        assert!(!reached_ceiling(&vec![b'x'; DIFF_LIMIT - 1]));
        assert_eq!(DIFF_LIMIT, 8 * 1024 * 1024);
    }

    /// A mode-only change keeps the status and modes its text gives, which
    /// the diffstat cannot, and takes its counts from the diffstat.
    #[test]
    fn a_mode_only_change_stays_mode_changed_with_both_modes() {
        let mut api = Api::new();
        api.diff = b"diff --git a/run.sh b/run.sh\nold mode 100644\nnew mode 100755\n".to_vec();
        api.diffstat = vec![vec![diffstat_entry(
            "modified",
            Some("run.sh"),
            Some("run.sh"),
            0,
            0,
        )]];
        let read = parts_of(&api).files.listed().remove(0);
        assert_eq!(read.file.status, FileStatus::ModeChanged);
        assert_eq!(read.file.old_mode.as_deref(), Some("100644"));
        assert_eq!(read.file.new_mode.as_deref(), Some("100755"));
        assert_eq!(
            (read.file.additions, read.file.deletions),
            (Some(0), Some(0))
        );
        assert_eq!(read.file.content, DiffContent::Hunks { hunks: Vec::new() });
    }

    /// A file of the text takes the diffstat's counts for its path, and is
    /// digested from the bytes of its own section; a binary file keeps no
    /// counts and no digest.
    #[test]
    fn a_text_file_takes_its_counts_and_its_sections_digest_and_a_binary_file_neither() {
        let mut api = Api::new();
        let readme = "diff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -1 +1 @@\n-old\n+new\n";
        let image = "diff --git a/logo.png b/logo.png\nindex 1111111..2222222 100644\nBinary files a/logo.png and b/logo.png differ\n";
        api.diff = format!("{readme}{image}").into_bytes();
        api.diffstat = vec![vec![
            diffstat_entry("modified", Some("README.md"), Some("README.md"), 7, 3),
            diffstat_entry("modified", Some("logo.png"), Some("logo.png"), 0, 0),
        ]];
        let files = parts_of(&api).files.listed();
        assert_eq!(
            (files[0].file.additions, files[0].file.deletions),
            (Some(7), Some(3))
        );
        assert_eq!(files[0].patch, Some(PatchDigest::of([readme.as_bytes()])));
        assert_eq!(files[1].file.content, DiffContent::Binary);
        assert_eq!(
            (files[1].file.additions, files[1].file.deletions),
            (None, None)
        );
        assert_eq!(files[1].patch, None);
        assert_eq!(files.len(), 2, "each diffstat entry joined, none left over");
    }

    /// A file of the text the diffstat does not list keeps its own counts.
    #[test]
    fn a_text_file_without_a_diffstat_entry_keeps_its_own_counts() {
        let mut api = Api::new();
        api.diffstat = vec![Vec::new()];
        let file = parts_of(&api).files.listed().remove(0).file;
        assert_eq!((file.additions, file.deletions), (Some(1), Some(1)));
    }

    /// A type change the diffstat lists as two entries of one path is one
    /// file, with both entries' counts.
    #[test]
    fn a_type_change_listed_twice_is_one_file_with_both_counts() {
        let mut api = Api::new();
        api.diff = b"diff --git a/link b/link\ndeleted file mode 100644\n--- a/link\n+++ /dev/null\n@@ -1 +0,0 @@\n-text\ndiff --git a/link b/link\nnew file mode 120000\n--- /dev/null\n+++ b/link\n@@ -0,0 +1 @@\n+target\n".to_vec();
        api.diffstat = vec![vec![
            diffstat_entry("removed", Some("link"), None, 0, 1),
            diffstat_entry("added", None, Some("link"), 1, 0),
        ]];
        let files = parts_of(&api).files.listed();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file.status, FileStatus::TypeChanged);
        assert_eq!(
            (files[0].file.additions, files[0].file.deletions),
            (Some(1), Some(1))
        );
        assert_eq!(
            files[0].patch,
            Some(PatchDigest::of([api.diff.as_slice()])),
            "both sections, in order, are its patch text"
        );
    }

    /// The digest is taken from the bytes as received, never from text
    /// decoded from them: `é` (0xE9) and `è` (0xE8) in Latin-1 are each
    /// invalid UTF-8 and parse to the same line, yet digest apart.
    #[test]
    fn one_latin1_byte_parses_alike_and_digests_apart() {
        let latin1 = |byte: u8| {
            let mut diff =
                b"diff --git a/menu.txt b/menu.txt\n--- a/menu.txt\n+++ b/menu.txt\n@@ -1 +1 @@\n-cafe\n+caf"
                    .to_vec();
            diff.extend([byte, b'\n']);
            diff
        };
        let read = |byte: u8| {
            let mut api = Api::new();
            api.diff = latin1(byte);
            api.diffstat = vec![Vec::new()];
            parts_of(&api).files.listed().remove(0)
        };
        let (acute, grave) = (read(0xe9), read(0xe8));
        assert_eq!(acute.file, grave.file, "one line, decoded alike");
        assert_eq!(
            acute.patch,
            Some(PatchDigest::of([latin1(0xe9).as_slice()]))
        );
        assert_ne!(acute.patch, grave.patch);
        // Its one hunk too, from its body's bytes as received
        // (`pull-request-viewer`: *A hunk is keyed by the bytes the provider
        // sent*).
        let body: &[u8] = b"-cafe\n+caf\xe9\n";
        assert_eq!(acute.hunks, Some(vec![Sha256::digest(body).into()]));
        assert_ne!(acute.hunks, grave.hunks);
    }

    /// A file the diff never reached takes its status and rename from the
    /// diffstat, as does a deleted one its one path; the diffstat's other
    /// statuses map as named.
    #[test]
    fn a_file_the_diff_never_reached_takes_its_status_and_rename_from_the_diffstat() {
        let mut api = Api::new();
        api.diffstat = vec![vec![
            diffstat_entry("modified", Some("README.md"), Some("README.md"), 1, 1),
            diffstat_entry("renamed", Some("src/old.rs"), Some("src/new.rs"), 4, 2),
            diffstat_entry("removed", Some("gone.rs"), None, 0, 9),
            diffstat_entry("merge conflict", Some("x.rs"), Some("x.rs"), 1, 1),
        ]];
        let files = parts_of(&api).files.listed();
        let renamed = &files[1].file;
        assert_eq!(renamed.status, FileStatus::Renamed { similarity: None });
        assert_eq!(renamed.old_path.as_deref(), Some("src/old.rs"));
        assert_eq!(renamed.new_path.as_deref(), Some("src/new.rs"));
        assert_eq!((renamed.additions, renamed.deletions), (Some(4), Some(2)));
        assert_eq!(renamed.content, DiffContent::TooLarge);
        assert_eq!(
            (files[2].file.status, files[2].file.new_path.as_deref()),
            (FileStatus::Deleted, None)
        );
        assert_eq!(files[3].file.status, FileStatus::Modified);
        assert_eq!(diffstat_status("added"), FileStatus::Added);
        // An entry with no path at all is no file.
        assert_eq!(
            Diffstat::read(&json!({ "status": "added", "old": null, "new": null })),
            None
        );
        let added = Diffstat::read(&diffstat_entry("added", None, Some("a.rs"), 1, 0)).unwrap();
        assert_eq!(added.path(), Some("a.rs"));
    }

    /// The diffstat's `size` counts the files the read could not list.
    #[test]
    fn files_the_diffstat_counts_but_no_page_lists_are_unlisted() {
        let entries = vec![diffstat_entry(
            "modified",
            Some("README.md"),
            Some("README.md"),
            1,
            1,
        )];
        let page = ok(json!({ "values": entries, "size": 5_001 }).to_string());
        let api = Api::new().reply(DIFFSTAT, page);
        assert_eq!(parts_of(&api).files.unlisted(), 5_000);
        assert_eq!(
            parts_of(&Api::new()).files.unlisted(),
            0,
            "no size, none counted"
        );
    }

    // ------------------------------------------------------------ the pull request

    #[test]
    fn the_pull_requests_own_fields_are_read() {
        let parts = parts_of(&Api::new());
        assert_eq!(parts.head_branch, "feature/limits");
        assert_eq!(parts.base_branch, "main");
        assert_eq!(parts.head_commit, "abc123def456");
        assert_eq!(parts.base_commit, "0123456789ab");
        assert_eq!(parts.author.as_deref(), Some("Ada Lovelace"));
        assert_eq!(parts.description, "Adds **rate limits**.");

        let mut api = Api::new();
        api.payload.as_object_mut().unwrap().remove("description");
        api.payload["summary"] = json!({ "raw": "From the summary." });
        api.payload["author"] = json!({ "display_name": "" });
        let parts = parts_of(&api);
        assert_eq!(parts.description, "From the summary.");
        assert_eq!(parts.author, None);
    }

    /// `pull-request-viewer`: *Pull-Request State and Reviewers*: `OPEN`
    /// and `MERGED` as themselves, declined and superseded as closed, and
    /// open for anything else, or none.
    #[test]
    fn every_pull_request_state_maps_and_the_rest_read_open() {
        for (state, expected) in [
            ("OPEN", PullRequestState::Open),
            ("MERGED", PullRequestState::Merged),
            ("DECLINED", PullRequestState::Closed),
            ("SUPERSEDED", PullRequestState::Closed),
            ("SOMETHING_NEW", PullRequestState::Open),
            ("", PullRequestState::Open),
        ] {
            assert_eq!(pull_request_state(state), expected, "{state}");
        }
        let mut api = Api::new();
        api.payload["state"] = json!("DECLINED");
        assert_eq!(parts_of(&api).state, PullRequestState::Closed);
        assert_eq!(
            parts_of(&Api::new()).state,
            PullRequestState::Open,
            "no state"
        );
    }

    fn user(name: &str, id: &str) -> Value {
        json!({ "display_name": name, "nickname": format!("{id}-nick"), "account_id": id })
    }

    fn participant(user: Value, approved: bool, state: Option<&str>) -> Value {
        json!({ "user": user, "role": "PARTICIPANT", "approved": approved, "state": state })
    }

    /// `pull-request-viewer`: *BitBucket names its reviewers*: the
    /// participants other than the author who approved or requested changes,
    /// with where they stand, and the reviewers who did neither as awaited;
    /// a reviewer who approved is not awaited, a participant who only
    /// commented names nobody, and a user with no display name goes by
    /// their nickname.
    #[test]
    fn reviewers_are_the_participants_who_responded_and_awaited_the_rest() {
        let mut api = Api::new();
        api.payload["author"] = user("Ada Lovelace", "ada");
        api.payload["participants"] = json!([
            participant(user("Ada Lovelace", "ada"), true, Some("approved")),
            participant(user("Grace Hopper", "grace"), true, Some("approved")),
            participant(
                json!({ "nickname": "linus", "account_id": "linus" }),
                false,
                Some("changes_requested")
            ),
            participant(user("Sam Okoro", "sam"), false, None),
            participant(json!({ "account_id": "nameless" }), true, None),
        ]);
        api.payload["reviewers"] = json!([
            user("Grace Hopper", "grace"),
            user("Sam Okoro", "sam"),
            user("", "priya"),
            json!({ "account_id": "nobody" }),
        ]);
        let parts = parts_of(&api);
        let reviewers: Vec<(&str, ReviewState)> = parts
            .reviewers
            .iter()
            .map(|reviewer| (reviewer.name.as_str(), reviewer.stance))
            .collect();
        assert_eq!(
            reviewers,
            [
                ("Grace Hopper", ReviewState::Approved),
                ("linus", ReviewState::ChangesRequested),
            ]
        );
        assert_eq!(parts.awaited_reviewers, ["Sam Okoro", "priya-nick"]);
        assert_eq!(parts.awaited_teams, 0, "BitBucket's reviewers are people");
        let bare = parts_of(&Api::new());
        assert!(bare.reviewers.is_empty() && bare.awaited_reviewers.is_empty());
    }

    /// A participant who both approved and requested changes stands as
    /// approved, as the latest of BitBucket's two marks shows.
    #[test]
    fn an_approval_outranks_a_request_for_changes() {
        let mut api = Api::new();
        api.payload["participants"] = json!([participant(
            user("Grace Hopper", "grace"),
            true,
            Some("changes_requested")
        ),]);
        assert_eq!(parts_of(&api).reviewers[0].stance, ReviewState::Approved);
    }

    /// `pull-request-viewer`: *BitBucket counts what its page cap left*: the
    /// listing's `size` less the comments read, and nothing without a size.
    #[test]
    fn the_comments_the_page_cap_left_are_counted_from_the_listings_size() {
        let mut api = Api::new();
        api.comments = vec![(1..=3)
            .map(|id| comment(id, "2026-09-01T10:00:00Z", None, None))
            .collect()];
        assert_eq!(parts_of(&api).omitted_comments, 0, "no size");
        let page = json!({
            "values": (1..=3).map(|id| comment(id, "2026-09-01T10:00:00Z", None, None)).collect::<Vec<_>>(),
            "size": 1200,
        });
        let api = Api::new().reply(&format!("{BASE}/comments"), ok(page.to_string()));
        let parts = parts_of(&api);
        assert_eq!(parts.omitted_comments, 1197);
        assert_eq!(parts.omitted_threads, 0);
        assert!(
            parts.provider_viewed.is_empty(),
            "BitBucket keeps no viewed state"
        );
        let within = json!({ "values": [], "size": 0 });
        let api = Api::new().reply(&format!("{BASE}/comments"), ok(within.to_string()));
        assert_eq!(parts_of(&api).omitted_comments, 0);
    }

    // ------------------------------------------------------------ comments

    fn comment(id: u64, at: &str, parent: Option<u64>, inline: Option<Value>) -> Value {
        let mut comment = json!({
            "id": id,
            "content": { "raw": format!("comment {id}") },
            "user": { "display_name": "Grace" },
            "created_on": at,
            "deleted": false,
            "links": { "html": { "href": format!("https://bitbucket.org/acme/api/pull-requests/7/_/diff#comment-{id}") } },
        });
        if let Some(parent) = parent {
            comment["parent"] = json!({ "id": parent });
        }
        if let Some(inline) = inline {
            comment["inline"] = inline;
        }
        comment
    }

    fn placed_of(comments: Vec<Value>) -> ReadParts {
        let mut api = Api::new();
        api.comments = vec![comments];
        parts_of(&api)
    }

    fn ids(comments: &[PullRequestComment]) -> Vec<&str> {
        comments.iter().map(|comment| comment.id.as_str()).collect()
    }

    /// `pull-request-actions`: *BitBucket General Comments Resolve* — a
    /// top-level general comment carries its resolution, resolved or not; a
    /// reply carries none, whichever its root's state.
    #[test]
    fn a_top_level_general_comment_carries_its_resolution() {
        let mut resolved = comment(1, "2026-09-01T10:00:00Z", None, None);
        resolved["resolution"] = json!({ "type": "comment_resolution" });
        let open = comment(2, "2026-09-01T10:01:00Z", None, None);
        let mut cleared = comment(3, "2026-09-01T10:02:00Z", None, None);
        cleared["resolution"] = Value::Null;
        let mut reply = comment(4, "2026-09-01T10:03:00Z", Some(1), None);
        reply["resolution"] = json!({ "type": "comment_resolution" });
        let (conversation, _) = conversation_and_threads(&[resolved, open, cleared, reply]);
        let states: Vec<Option<bool>> = conversation.iter().map(|entry| entry.resolved).collect();
        assert_eq!(states, [Some(true), Some(false), Some(false), None]);
    }

    /// General comments, their replies included, are the conversation in
    /// submission order, a tie broken by id.
    /// `pull-request-actions`: *Conversation Comment Actions* — a comment
    /// keeps whichever stable ids its author is named by, never its display
    /// name, and states no permission until the service stamps one.
    #[test]
    fn a_comment_keeps_its_authors_stable_ids() {
        let mut both = comment(1, "2026-09-01T10:00:00Z", None, None);
        both["user"] = json!({ "display_name": "Ada", "uuid": "{ada}", "account_id": "557:ada" });
        let mut empty = comment(2, "2026-09-01T10:01:00Z", None, None);
        empty["user"] = json!({ "display_name": "Grace", "uuid": "", "account_id": "557:grace" });
        let nameless = comment(3, "2026-09-01T10:02:00Z", None, None);
        let (conversation, _) = conversation_and_threads(&[both, empty, nameless]);
        let ids: Vec<Vec<String>> = conversation
            .iter()
            .map(|entry| entry.comment.author_ids.clone())
            .collect();
        assert_eq!(
            ids,
            [
                vec!["{ada}".to_string(), "557:ada".to_string()],
                vec!["557:grace".to_string()],
                Vec::new(),
            ]
        );
        assert!(conversation
            .iter()
            .all(|entry| !entry.comment.viewer_can_edit && !entry.comment.viewer_can_delete));
    }

    #[test]
    fn the_readers_own_live_comments_are_stamped_theirs() {
        let entry = |ids: &[&str], deleted: bool| ConversationEntry {
            review: None,
            comment: PullRequestComment {
                id: "1".to_string(),
                author: None,
                body: "b".to_string(),
                posted_at_unix: 0,
                url: None,
                minimized_reason: None,
                deleted,
                viewer_can_edit: true,
                viewer_can_delete: true,
                author_ids: ids.iter().map(|id| id.to_string()).collect(),
            },
            resolved: None,
        };
        let mut conversation = vec![
            entry(&["{ada}"], false),
            entry(&["{grace}", "557:ada"], false),
            entry(&["{grace}"], false),
            entry(&["{ada}"], true),
            entry(&[], false),
        ];
        let actor = ["{ada}".to_string(), "557:ada".to_string()];
        stamp_ownership(&mut conversation, &actor);
        let flags: Vec<(bool, bool)> = conversation
            .iter()
            .map(|entry| {
                (
                    entry.comment.viewer_can_edit,
                    entry.comment.viewer_can_delete,
                )
            })
            .collect();
        assert_eq!(
            flags,
            [
                (true, true),
                (true, true),
                (false, false),
                (false, false),
                (false, false)
            ]
        );
        // With no actor id, nothing is the reader's.
        stamp_ownership(&mut conversation, &[]);
        assert!(conversation
            .iter()
            .all(|entry| !entry.comment.viewer_can_edit && !entry.comment.viewer_can_delete));
    }

    #[test]
    fn general_comments_are_the_conversation_in_submission_order() {
        let parts = placed_of(vec![
            comment(3, "2026-09-01T10:10:00+00:00", None, None),
            comment(2, "2026-09-01T10:00:00+00:00", Some(1), None),
            comment(1, "2026-09-01T10:00:00+00:00", None, None),
        ]);
        let conversation: Vec<PullRequestComment> = parts
            .conversation
            .iter()
            .map(|entry| entry.comment.clone())
            .collect();
        assert_eq!(ids(&conversation), ["1", "2", "3"]);
        assert!(parts
            .conversation
            .iter()
            .all(|entry| entry.review.is_none()));
        assert_eq!(
            conversation[0],
            PullRequestComment {
                id: "1".to_string(),
                author: Some("Grace".to_string()),
                body: "comment 1".to_string(),
                posted_at_unix: 1_788_256_800,
                url: Some(
                    "https://bitbucket.org/acme/api/pull-requests/7/_/diff#comment-1".to_string()
                ),
                minimized_reason: None,
                deleted: false,
                viewer_can_edit: false,
                viewer_can_delete: false,
                author_ids: Vec::new(),
            }
        );
        assert!(parts.threads.is_empty());
    }

    /// `pull-request-viewer`: *A BitBucket inline comment takes its side from
    /// its anchor*, with its replies, its resolution and its deleted flag.
    #[test]
    fn an_inline_comment_and_its_replies_are_one_thread() {
        let mut root = comment(
            10,
            "2026-09-01T10:00:00+00:00",
            None,
            Some(json!({ "path": "README.md", "to": 7, "from": null })),
        );
        root["resolution"] =
            json!({ "type": "comment_resolution", "user": { "display_name": "Ada" } });
        let mut reply = comment(
            11,
            "2026-09-01T10:05:00+00:00",
            Some(10),
            Some(json!({ "path": "README.md", "to": 7 })),
        );
        reply["deleted"] = json!(true);
        let nested = comment(12, "2026-09-01T10:06:00+00:00", Some(11), None);
        let parts = placed_of(vec![nested, reply, root]);
        assert!(parts.conversation.is_empty());
        assert_eq!(parts.threads.len(), 1);
        let thread = &parts.threads[0];
        assert_eq!(
            (
                thread.id.as_str(),
                thread.path.as_str(),
                thread.side,
                thread.line
            ),
            ("10", "README.md", DiffSide::New, Some(7))
        );
        assert_eq!((thread.start_side, thread.start_line), (None, None));
        assert!(thread.resolved);
        assert!(!thread.outdated);
        // A deleted reply does not close its thread: the root comment, not
        // deleted, remains its reply target.
        assert!(thread.replyable);
        assert_eq!(ids(&thread.comments), ["10", "11", "12"]);
        assert_eq!(
            thread
                .comments
                .iter()
                .map(|comment| comment.deleted)
                .collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    /// `pull-request-actions`: *Draft Items and Decisions Are Explicit and
    /// Valid* — replies name the root comment as their parent, so a thread
    /// whose root comment is reported deleted reports itself not replyable,
    /// though its surviving replies still render.
    #[test]
    fn a_thread_whose_root_comment_is_deleted_accepts_no_reply() {
        let mut root = comment(
            10,
            "2026-09-01T10:00:00+00:00",
            None,
            Some(json!({ "path": "README.md", "to": 7 })),
        );
        root["deleted"] = json!(true);
        let reply = comment(11, "2026-09-01T10:05:00+00:00", Some(10), None);
        let parts = placed_of(vec![reply, root]);
        assert!(parts.conversation.is_empty());
        assert_eq!(parts.threads.len(), 1);
        let thread = &parts.threads[0];
        assert!(!thread.replyable, "no reply lands on a deleted root");
        assert_eq!(
            thread.id, "10",
            "the target is still known, past replies only"
        );
        assert!(
            thread.comments.iter().any(|comment| !comment.deleted),
            "surviving replies keep their thread"
        );
    }

    /// `pull-request-viewer`: *Inline comments carry their side*: `from`
    /// alone names the old side, a range its first line by `start_to` or
    /// `start_from`, and a comment on the whole file no line.
    #[test]
    fn an_inline_anchor_names_its_side_line_and_range() {
        let at = "2026-09-01T10:00:00+00:00";
        let parts = placed_of(vec![
            comment(1, at, None, Some(json!({ "path": "a.rs", "from": 30 }))),
            comment(
                2,
                at,
                None,
                Some(json!({ "path": "b.rs", "to": 12, "start_to": 9 })),
            ),
            comment(
                3,
                at,
                None,
                Some(json!({ "path": "c.rs", "from": 5, "start_from": 2 })),
            ),
            comment(4, at, None, Some(json!({ "path": "d.rs" }))),
            comment(5, at, None, Some(json!({ "path": "", "to": 1 }))),
        ]);
        let anchors: Vec<_> = parts
            .threads
            .iter()
            .map(|thread| {
                (
                    thread.path.as_str(),
                    thread.side,
                    thread.line,
                    thread.start_side,
                    thread.start_line,
                )
            })
            .collect();
        assert_eq!(
            anchors,
            [
                ("a.rs", DiffSide::Old, Some(30), None, None),
                (
                    "b.rs",
                    DiffSide::New,
                    Some(12),
                    Some(DiffSide::New),
                    Some(9)
                ),
                ("c.rs", DiffSide::Old, Some(5), Some(DiffSide::Old), Some(2)),
                ("d.rs", DiffSide::New, None, None, None),
            ]
        );
        assert_eq!(parts.conversation[0].comment.id, "5", "no path, no thread");
        assert!(parts.threads.iter().all(|thread| !thread.resolved));
    }

    /// A reply whose parent was not read, past the last page, stands on its
    /// own; a cycle of parents ends.
    #[test]
    fn an_orphan_reply_stands_alone_and_a_cycle_of_parents_ends() {
        let at = "2026-09-01T10:00:00+00:00";
        let parts = placed_of(vec![
            comment(5, at, Some(999), Some(json!({ "path": "a.rs", "to": 1 }))),
            comment(6, at, Some(7), None),
            comment(7, at, Some(6), None),
        ]);
        assert_eq!(parts.threads.len(), 1);
        assert_eq!(ids(&parts.threads[0].comments), ["5"]);
        assert_eq!(parts.conversation.len(), 2);
    }

    #[test]
    fn a_comment_without_an_id_is_skipped_and_a_foreign_link_dropped() {
        let mut foreign = comment(1, "not a time", None, None);
        foreign["links"]["html"]["href"] = json!("https://evil.example/x");
        foreign["user"] = Value::Null;
        let parts = placed_of(vec![foreign, json!({ "content": { "raw": "no id" } })]);
        assert_eq!(parts.conversation.len(), 1);
        let read = &parts.conversation[0].comment;
        assert_eq!(
            (
                read.url.as_deref(),
                read.author.as_deref(),
                read.posted_at_unix
            ),
            (None, None, 0)
        );
    }

    // ------------------------------------------------------------ checks

    fn build(state: &str, hash: Option<&str>, name: &str) -> Value {
        let mut status = json!({ "key": format!("key-{name}"), "name": name, "state": state, "url": format!("https://ci.example/{name}") });
        if let Some(hash) = hash {
            status["commit"] = json!({ "hash": hash });
        }
        status
    }

    /// A failed build on an earlier commit and a passing one on the head list
    /// only the passing one; a status that names no commit is kept.
    #[test]
    fn only_the_head_commits_builds_are_checks() {
        let mut api = Api::new();
        api.statuses = vec![
            build(
                "FAILED",
                Some("9999999999999999999999999999999999999999"),
                "old",
            ),
            build(
                "SUCCESSFUL",
                Some("abc123def4567890abc123def4567890abc12345"),
                "head",
            ),
            build("INPROGRESS", None, "unanchored"),
        ];
        let checks = parts_of(&api).checks;
        assert_eq!(
            checks,
            [
                PullRequestCheck {
                    name: "head".to_string(),
                    state: PullRequestCheckState::Passing,
                    url: Some("https://ci.example/head".to_string()),
                },
                PullRequestCheck {
                    name: "unanchored".to_string(),
                    state: PullRequestCheckState::Pending,
                    url: Some("https://ci.example/unanchored".to_string()),
                },
            ]
        );
    }

    #[test]
    fn a_status_is_named_by_its_name_else_its_key() {
        let mut nameless = build("STOPPED", None, "");
        nameless["key"] = json!("deploy");
        nameless.as_object_mut().unwrap().remove("url");
        let checks = checks(&json!({ "values": [nameless] }), "abc");
        assert_eq!(checks[0].name, "deploy");
        assert_eq!(checks[0].url, None);
        assert_eq!(checks[0].state, PullRequestCheckState::Cancelled);
    }

    #[test]
    fn every_build_state_maps_explicitly() {
        use PullRequestCheckState::*;
        for (state, expected) in [
            ("SUCCESSFUL", Passing),
            ("FAILED", Failing),
            ("INPROGRESS", Pending),
            ("STOPPED", Cancelled),
            ("SOMETHING_NEW", Unknown),
        ] {
            assert_eq!(status_state(Some(state)), expected, "{state}");
        }
        assert_eq!(status_state(None), Unknown);
    }

    /// A short hash names the commit its full hash does, in either order; an
    /// empty head keeps every status.
    #[test]
    fn hashes_name_one_commit_when_one_prefixes_the_other() {
        assert!(same_commit("abc123", "abc123def456"));
        assert!(same_commit("abc123def456", "abc123"));
        assert!(!same_commit("abc124", "abc123def456"));
        assert!(same_commit("abc123", ""));
    }

    // ------------------------------------------------------------ replies

    /// `pull-request-viewer`: *A token without a needed scope is a credential
    /// problem*: a 401 or a 403 on any GET.
    #[test]
    fn a_diffstat_403_is_a_credential_problem() {
        let (comments, statuses) = (format!("{BASE}/comments"), format!("{BASE}/statuses"));
        for code in [401, 403] {
            for prefix in [BASE, DIFFSTAT, DIFF, comments.as_str(), statuses.as_str()] {
                let api = Api::new().reply(prefix, status(code));
                assert_eq!(
                    api.read(),
                    Err(ReadEnd::Unauthenticated),
                    "{code} on {prefix}"
                );
            }
        }
    }

    /// `pull-request-viewer`: *A redirect is reported rather than followed*:
    /// a redirect on any GET is unavailable, and its target is never asked
    /// for; so is a 404.
    #[test]
    fn a_redirect_on_any_get_is_unavailable_and_never_followed() {
        let (comments, statuses) = (format!("{BASE}/comments"), format!("{BASE}/statuses"));
        for prefix in [BASE, DIFFSTAT, DIFF, comments.as_str(), statuses.as_str()] {
            for code in [301, 302, 307, 308, 404] {
                let api = Api::new().reply(
                    prefix,
                    Ok(Reply {
                        status: code,
                        retry_after: None,
                        body: b"https://elsewhere.example/".to_vec(),
                    }),
                );
                assert_eq!(api.read(), Err(ReadEnd::Unavailable), "{code} on {prefix}");
                let urls = api.urls();
                assert!(urls.iter().all(|url| !url.contains("elsewhere")));
                assert!(
                    urls.last().is_some_and(|url| url.starts_with(prefix)),
                    "{urls:?}"
                );
            }
        }
    }

    /// `pull-request-viewer`: *A rate limit sets the shared deadline*: a bare
    /// 429 sets it 300 s ahead, and the read waits it out.
    #[test]
    fn a_bare_429_sets_the_deadline_five_minutes_ahead() {
        let limits = BitbucketLimits::new();
        let api = Api::new().reply(DIFF, status(429));
        assert_eq!(
            api.read_under(&limits, || Ok(())),
            Err(ReadEnd::Deferred { until: NOW + 300 })
        );
        assert_eq!(limits.deadlines(), BitbucketDeadline { until: NOW + 300 });
        let limits = BitbucketLimits::new();
        let hinted = Api::new().reply(
            DIFFSTAT,
            Ok(Reply {
                status: 429,
                retry_after: Some("900".to_string()),
                body: Vec::new(),
            }),
        );
        assert_eq!(
            hinted.read_under(&limits, || Ok(())),
            Err(ReadEnd::Deferred { until: NOW + 900 })
        );
    }

    /// "A transport error or any other status SHALL be transient", and "A
    /// successful reply whose body cannot be read as the JSON its request
    /// expects SHALL be transient, as on GitHub": a 2xx page that is not a
    /// JSON object, or a listing page without its `values` list, on any JSON
    /// GET. Nothing in it says the pull request is gone, and the read sends
    /// nothing more.
    #[test]
    fn a_transport_error_another_status_or_a_bad_body_is_transient() {
        assert_eq!(
            Api::new().reply(DIFF, Err(timed_out())).read(),
            Err(ReadEnd::Transient)
        );
        assert_eq!(
            Api::new().reply(BASE, status(500)).read(),
            Err(ReadEnd::Transient)
        );
        let (comments, statuses) = (format!("{BASE}/comments"), format!("{BASE}/statuses"));
        for prefix in [BASE, DIFFSTAT, comments.as_str(), statuses.as_str()] {
            for body in ["<html>", "[]", "null", ""] {
                let api = Api::new().reply(prefix, ok(body));
                assert_eq!(api.read(), Err(ReadEnd::Transient), "{body:?} on {prefix}");
                assert!(
                    api.urls().last().is_some_and(|url| url.starts_with(prefix)),
                    "nothing after it"
                );
            }
        }
        for prefix in [DIFFSTAT, comments.as_str()] {
            for page in [r#"{"values": {}}"#, r#"{"size": 3}"#] {
                let api = Api::new().reply(prefix, ok(page));
                assert_eq!(api.read(), Err(ReadEnd::Transient), "{page} on {prefix}");
            }
        }
    }

    /// `bitbucket-pull-requests`: *Disabling stops a detail read between
    /// requests*, as saving a credential does: once `clear` says no, nothing
    /// more is sent.
    #[test]
    fn a_read_stopped_between_requests_sends_nothing_more() {
        let api = Api::new();
        let outcome = api.read_under(&BitbucketLimits::new(), || {
            if api.requested.borrow().is_empty() {
                Ok(())
            } else {
                Err(ReadEnd::Abandoned)
            }
        });
        assert_eq!(outcome, Err(ReadEnd::Abandoned));
        assert_eq!(api.urls(), [BASE]);
    }

    /// `bitbucket-pull-requests`: *Token never logged*. Every failed reply
    /// echoes the credential; none of it reaches an outcome.
    #[test]
    fn no_outcome_carries_the_credential() {
        let token = "ATBB-super-secret";
        for code in [401, 403, 404, 302, 429, 500] {
            let api = Api::new().reply(
                DIFF,
                Ok(Reply {
                    status: code,
                    retry_after: Some(token.to_string()),
                    body: format!("bad credential {token}").into_bytes(),
                }),
            );
            let debug = format!("{:?}", api.read());
            assert!(!debug.contains(token), "{code}: {debug}");
            let lines = api.lines();
            assert!(lines.iter().all(|line| !line.contains(token)), "{lines:?}");
        }
    }

    // ------------------------------------------------- reported failures

    /// `bitbucket-pull-requests`: *A failed detail read is reported* — one
    /// line naming the pull request's template and why, and nothing of the
    /// workspace, the repository, the number or the URL.
    #[test]
    fn a_failed_detail_read_is_reported() {
        let api = Api::new().reply(BASE, Err(timed_out()));
        assert_eq!(api.read(), Err(ReadEnd::Transient));
        let lines = api.lines();
        assert_eq!(
            lines,
            [
                "specforge: bitbucket: GET /2.0/repositories/{workspace}/{repo}/pullrequests/{id} \
              failed: timeout (timeout: global)"
            ]
        );
        for value in ["acme", "api", "7", "https", "?"] {
            assert!(!lines[0].contains(value), "{value} in {}", lines[0]);
        }
    }

    /// Each request a read fails on is named by its own template, with the
    /// reason it failed for; a read reports one line, whichever it was.
    #[test]
    fn each_failed_request_is_named_by_its_template() {
        let (comments, statuses) = (format!("{BASE}/comments"), format!("{BASE}/statuses"));
        let pull_request = "/2.0/repositories/{workspace}/{repo}/pullrequests/{id}";
        let cases = [
            (BASE, status(500), pull_request.to_string(), "HTTP 500"),
            (BASE, status(401), pull_request.to_string(), "HTTP 401"),
            (BASE, status(302), pull_request.to_string(), "HTTP 302"),
            (
                DIFFSTAT,
                status(503),
                "/2.0/repositories/{workspace}/{repo}/diffstat/{spec}".to_string(),
                "HTTP 503",
            ),
            (
                DIFFSTAT,
                status(429),
                "/2.0/repositories/{workspace}/{repo}/diffstat/{spec}".to_string(),
                "rate limited",
            ),
            (
                DIFF,
                Err(timed_out()),
                "/2.0/repositories/{workspace}/{repo}/diff/{spec}".to_string(),
                "timeout (timeout: global)",
            ),
            (
                comments.as_str(),
                status(404),
                format!("{pull_request}/comments"),
                "HTTP 404",
            ),
            (
                statuses.as_str(),
                ok("<html>"),
                format!("{pull_request}/statuses"),
                "unexpected response",
            ),
        ];
        for (prefix, reply, template, reason) in cases {
            let api = Api::new().reply(prefix, reply);
            assert!(api.read().is_err(), "{prefix}");
            assert_eq!(
                api.lines(),
                [format!(
                    "specforge: bitbucket: GET {template} failed: {reason}"
                )],
                "{prefix}"
            );
        }
    }

    /// A payload the read cannot follow fails on the pull request's own
    /// request, and a later page of a listing on the listing's template.
    #[test]
    fn a_reply_the_read_cannot_use_names_the_request_it_came_from() {
        let mut api = Api::new();
        api.payload = json!({ "id": 7, "links": {} });
        assert_eq!(api.read(), Err(ReadEnd::Unavailable));
        assert_eq!(
            api.lines(),
            [
                "specforge: bitbucket: GET /2.0/repositories/{workspace}/{repo}/pullrequests/{id} \
              failed: unexpected response"
            ]
        );

        let mut api = Api::new().reply(&format!("{DIFFSTAT}&page=2"), status(500));
        api.diffstat = vec![Vec::new(), Vec::new()];
        assert_eq!(api.read(), Err(ReadEnd::Transient));
        assert_eq!(
            api.lines(),
            [
                "specforge: bitbucket: GET /2.0/repositories/{workspace}/{repo}/diffstat/{spec} \
              failed: HTTP 500"
            ]
        );
    }

    /// A read that succeeds, or that ends without failing on a request — it
    /// was stopped between requests, held back by the budget before one, or
    /// sent none — reports nothing.
    #[test]
    fn a_read_that_did_not_fail_on_a_request_reports_nothing() {
        let api = Api::new();
        parts_of(&api);
        assert!(api.lines().is_empty());

        for end in [ReadEnd::Abandoned, ReadEnd::Deferred { until: NOW + 60 }] {
            let api = Api::new();
            let outcome = api.read_under(&BitbucketLimits::new(), || {
                if api.requested.borrow().is_empty() {
                    Ok(())
                } else {
                    Err(end)
                }
            });
            assert_eq!(outcome, Err(end));
            assert!(api.lines().is_empty(), "{end:?}: {:?}", api.lines());

            let api = Api::new();
            assert_eq!(
                api.read_under(&BitbucketLimits::new(), || Err(end)),
                Err(end)
            );
            assert!(api.urls().is_empty() && api.lines().is_empty());
        }
    }

    /// A 2xx body the transport cuts short is a transport failure, with the
    /// I/O error's reason and words.
    #[test]
    fn a_body_that_cannot_be_read_is_a_transport_failure() {
        struct Stalled;
        impl std::io::Read for Stalled {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::from(std::io::ErrorKind::TimedOut))
            }
        }
        let response = ureq::http::Response::builder()
            .status(200)
            .body(ureq::Body::builder().reader(Stalled))
            .unwrap();
        assert_eq!(
            Reply::read(response, Body::Json),
            Err(TransportFailure {
                reason: UnavailableReason::Timeout,
                message: Some("timed out".to_string()),
            })
        );
    }

    // ------------------------------------------------------------ the transport

    /// A reply's body is read only for a 2xx, and only to its limit: a 9 MiB
    /// diff stops at 8 MiB.
    #[test]
    fn a_reply_reads_a_body_only_for_a_2xx_and_only_to_its_limit() {
        let huge = vec![b'+'; 9 * 1024 * 1024];
        let reply = Reply::read(test_response(200, &[], huge.clone()), Body::Diff).unwrap();
        assert_eq!(reply.body.len(), DIFF_LIMIT);
        let reply = Reply::read(test_response(200, &[], huge), Body::Json).unwrap();
        assert_eq!(
            reply.body.len(),
            9 * 1024 * 1024,
            "a JSON page reads to its own limit"
        );
        let reply = Reply::read(
            test_response(429, &[("Retry-After", "120")], "slow down"),
            Body::Json,
        )
        .unwrap();
        assert_eq!(
            reply,
            Reply {
                status: 429,
                retry_after: Some("120".to_string()),
                body: Vec::new(),
            }
        );
        for code in [302, 404] {
            assert_eq!(
                Reply::read(test_response(code, &[], "x"), Body::Diff)
                    .unwrap()
                    .body,
                b""
            );
        }
        assert_eq!(Body::Json.limit(), 10 * 1024 * 1024);
        assert_eq!(Body::Json.accept(), "application/json");
        assert_eq!(Body::Diff.accept(), "text/plain, */*");
        assert_eq!(Body::Raw.accept(), "*/*");
        assert_eq!(Body::Raw.limit(), 8 * 1024 * 1024 + 1);
    }

    // ------------------------------------------------------------ image reads

    const MERGE: &str = "4444444444444444444444444444444444444444";

    fn image_fetch(merge_base: Option<&str>) -> ImageFetch {
        ImageFetch {
            paths: crate::pull_request_detail::FetchPaths {
                old: Some("img/a b+c.png".to_string()),
                new: Some("img/a b+c.png".to_string()),
            },
            head: "abc123def456".to_string(),
            base: "0123456789ab".to_string(),
            merge_base: merge_base.map(str::to_string),
            credential_fingerprint: crate::credential_store::test_fingerprint("fixture"),
        }
    }

    /// `bitbucket-pull-requests`: *An image read stays on the API host*: each
    /// URL from the row and the cached detail, each path segment encoded on
    /// its own.
    #[test]
    fn image_urls_are_built_from_the_row_and_the_cached_detail() {
        let odd = PullRequestReference {
            owner: "acme co".to_string(),
            repo: "web/app".to_string(),
            ..acme()
        };
        assert_eq!(
            merge_base_url(&odd, "abc123def456", "0123456789ab"),
            "https://api.bitbucket.org/2.0/repositories/acme%20co/web%2Fapp/merge-base/abc123def456..0123456789ab"
        );
        assert_eq!(
            src_url(&acme(), MERGE, "img/a b+c.png"),
            format!(
                "https://api.bitbucket.org/2.0/repositories/acme/api/src/{MERGE}/img/a%20b%2Bc.png"
            )
        );
    }

    /// The merge base, then both versions; with the merge base known, only
    /// the versions; and none for a side the file does not have.
    #[test]
    fn an_image_read_sends_the_merge_base_once_and_each_version_it_has() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(Vec::new());
        let get = |url: &str, body: Body| {
            sent.borrow_mut().push((url.to_string(), body));
            if url.contains("/merge-base/") {
                ok(json!({ "type": "commit", "hash": MERGE }).to_string())
            } else {
                ok(format!("bytes of {url}"))
            }
        };
        let read =
            read_images_with(&acme(), &image_fetch(None), get, || Ok(()), &limits, || NOW).unwrap();
        let api = "https://api.bitbucket.org/2.0/repositories/acme/api";
        let old = format!("{api}/src/{MERGE}/img/a%20b%2Bc.png");
        let new = format!("{api}/src/abc123def456/img/a%20b%2Bc.png");
        assert_eq!(
            sent.take(),
            [
                (
                    format!("{api}/merge-base/abc123def456..0123456789ab"),
                    Body::Json
                ),
                (old.clone(), Body::Raw),
                (new.clone(), Body::Raw),
            ]
        );
        assert_eq!(
            read,
            Versions {
                old: Some(format!("bytes of {old}").into_bytes()),
                new: Some(format!("bytes of {new}").into_bytes()),
                merge_base: MERGE.to_string(),
            }
        );

        let added = ImageFetch {
            paths: crate::pull_request_detail::FetchPaths {
                old: None,
                ..image_fetch(None).paths
            },
            ..image_fetch(Some(MERGE))
        };
        let read = read_images_with(&acme(), &added, get, || Ok(()), &limits, || NOW).unwrap();
        assert_eq!(sent.take(), [(new, Body::Raw)]);
        assert_eq!(read.old, None);
    }

    /// Every request is cleared first, and a read that may not send sends
    /// nothing more.
    #[test]
    fn an_image_read_asks_before_each_request() {
        let limits = BitbucketLimits::new();
        let asked = RefCell::new(0);
        let clear = || {
            *asked.borrow_mut() += 1;
            if *asked.borrow() > 1 {
                Err(ReadEnd::Abandoned)
            } else {
                Ok(())
            }
        };
        let sent = RefCell::new(0);
        let get = |_: &str, _: Body| {
            *sent.borrow_mut() += 1;
            ok(json!({ "hash": MERGE }).to_string())
        };
        assert_eq!(
            read_images_with(&acme(), &image_fetch(None), get, clear, &limits, || NOW),
            Err(ReadEnd::Abandoned)
        );
        assert_eq!((asked.take(), sent.take()), (2, 1));
    }

    /// `bitbucket-pull-requests`: *A path that would leave its commit is not
    /// read*: an image read whose path has a dot segment on either side is
    /// unavailable, and nothing is sent.
    #[test]
    fn an_image_read_of_a_path_with_a_dot_segment_sends_nothing() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(0);
        let get = |_: &str, _: Body| {
            *sent.borrow_mut() += 1;
            ok(json!({ "hash": MERGE }).to_string())
        };
        let walks = |old: &str, new: &str| ImageFetch {
            paths: crate::pull_request_detail::FetchPaths {
                old: Some(old.to_string()),
                new: Some(new.to_string()),
            },
            ..image_fetch(Some(MERGE))
        };
        for fetch in [
            walks("../../../../user", "img/a.png"),
            walks("img/a.png", "img/../../pullrequests/7"),
        ] {
            assert_eq!(
                read_images_with(&acme(), &fetch, get, || Ok(()), &limits, || NOW),
                Err(ReadEnd::Unavailable),
                "{fetch:?}"
            );
        }
        assert_eq!(sent.take(), 0);
    }

    fn text_fetch(old: Option<&str>, new: &str) -> TextFetch {
        TextFetch {
            path: new.to_string(),
            paths: crate::pull_request_detail::FetchPaths {
                old: old.map(str::to_string),
                new: Some(new.to_string()),
            },
            new_path: new.to_string(),
            head: "abc123def456".to_string(),
            base: "0123456789ab".to_string(),
            credential_fingerprint: crate::credential_store::test_fingerprint("fixture"),
        }
    }

    /// `bitbucket-pull-requests`: *A file text read sends one src GET*: of
    /// the new path at the cached head commit, read raw, and no merge base.
    #[test]
    fn a_text_read_sends_one_src_get_of_the_new_path_at_the_head() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(Vec::new());
        let cleared = RefCell::new(0);
        let read = read_text_with(
            &acme(),
            &text_fetch(Some("web/old.ts"), "web/app.ts"),
            |url: &str, body: Body| {
                sent.borrow_mut().push((url.to_string(), body));
                ok("a\nb\n")
            },
            || {
                *cleared.borrow_mut() += 1;
                Ok(())
            },
            &limits,
            || NOW,
        );
        assert_eq!(read, Ok(b"a\nb\n".to_vec()));
        assert_eq!(
            sent.take(),
            [(
                "https://api.bitbucket.org/2.0/repositories/acme/api/src/abc123def456/web/app.ts"
                    .to_string(),
                Body::Raw
            )]
        );
        assert_eq!(cleared.take(), 1);
    }

    /// A text read's reply is classified as an image read's is, a redirect
    /// redirected and never followed, and a read that may not send sends
    /// nothing.
    #[test]
    fn a_text_read_ends_as_its_reply_or_its_clearance_says() {
        let limits = BitbucketLimits::new();
        let fetch = text_fetch(None, "web/app.ts");
        let read = |code: u16| {
            read_text_with(
                &acme(),
                &fetch,
                |_: &str, _: Body| status(code),
                || Ok(()),
                &limits,
                || NOW,
            )
        };
        assert_eq!(read(302), Err(ReadEnd::Redirected));
        assert_eq!(read(404), Err(ReadEnd::Unavailable));
        assert_eq!(read(401), Err(ReadEnd::Unauthenticated));
        assert_eq!(read(500), Err(ReadEnd::Transient));

        let sent = RefCell::new(0);
        let held = read_text_with(
            &acme(),
            &fetch,
            |_: &str, _: Body| {
                *sent.borrow_mut() += 1;
                ok("")
            },
            || Err(ReadEnd::Abandoned),
            &limits,
            || NOW,
        );
        assert_eq!(held, Err(ReadEnd::Abandoned));
        assert_eq!(sent.take(), 0);
    }

    /// `bitbucket-pull-requests`: *A path that would leave its commit is not
    /// read*, for a text read: a dot segment on either path sends nothing.
    #[test]
    fn a_text_read_of_a_path_with_a_dot_segment_sends_nothing() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(0);
        for (old, new) in [
            (Some("../../../../user"), "web/app.ts"),
            (None, "web/../../pullrequests/7"),
        ] {
            let read = read_text_with(
                &acme(),
                &text_fetch(old, new),
                |_: &str, _: Body| {
                    *sent.borrow_mut() += 1;
                    ok("")
                },
                || Ok(()),
                &limits,
                || NOW,
            );
            assert_eq!(read, Err(ReadEnd::Unavailable), "{old:?} {new:?}");
        }
        assert_eq!(sent.take(), 0);
    }

    fn attributes_fetch(base: &str) -> AttributesFetch {
        AttributesFetch {
            head: "fedcba987654".to_string(),
            base: base.to_string(),
            credential_fingerprint: crate::credential_store::test_fingerprint("fixture"),
        }
    }

    /// `bitbucket-pull-requests`: *Privacy and Safety*, for an attributes
    /// read: one `src` GET of the fixed root `.gitattributes` at the cached
    /// base commit, never the head, read raw, cleared first.
    #[test]
    fn an_attributes_read_sends_one_src_get_of_the_root_file_at_the_base() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(Vec::new());
        let cleared = RefCell::new(0);
        let read = read_attributes_with(
            &acme(),
            &attributes_fetch("abc123def456"),
            |url: &str, body: Body| {
                sent.borrow_mut().push((url.to_string(), body));
                ok("*.lock linguist-generated\n")
            },
            || {
                *cleared.borrow_mut() += 1;
                Ok(())
            },
            &limits,
            || NOW,
        );
        assert_eq!(read, Ok(Some(b"*.lock linguist-generated\n".to_vec())));
        assert_eq!(
            sent.take(),
            [(
                "https://api.bitbucket.org/2.0/repositories/acme/api/src/abc123def456/.gitattributes"
                    .to_string(),
                Body::Raw
            )]
        );
        assert_eq!(cleared.take(), 1);
    }

    /// `pull-request-viewer`: *No .gitattributes*: a 404 is no file, never a
    /// failure; a redirect is redirected and never followed; the rest is
    /// classified as a text read's; and a read that may not send, or whose
    /// base is not a commit and so could add a path segment, sends nothing.
    #[test]
    fn an_attributes_read_answers_none_on_a_404_and_classifies_the_rest() {
        let limits = BitbucketLimits::new();
        let read = |reply: Result<Reply, TransportFailure>| {
            read_attributes_with(
                &acme(),
                &attributes_fetch("abc123def456"),
                |_: &str, _: Body| reply.clone(),
                || Ok(()),
                &limits,
                || NOW,
            )
        };
        assert_eq!(read(status(404)), Ok(None));
        assert_eq!(read(status(302)), Err(ReadEnd::Redirected));
        assert_eq!(read(status(401)), Err(ReadEnd::Unauthenticated));
        assert_eq!(read(status(500)), Err(ReadEnd::Transient));
        assert_eq!(read(Err(timed_out())), Err(ReadEnd::Transient));

        let sent = RefCell::new(0);
        for (base, clear) in [
            ("abc123def456", Err(ReadEnd::Abandoned)),
            ("../../pullrequests/7", Ok(())),
            ("abc123def456/..", Ok(())),
            ("main", Ok(())),
        ] {
            let held = read_attributes_with(
                &acme(),
                &attributes_fetch(base),
                |_: &str, _: Body| {
                    *sent.borrow_mut() += 1;
                    ok("")
                },
                || clear,
                &limits,
                || NOW,
            );
            assert!(held.is_err(), "{base}");
        }
        assert_eq!(sent.take(), 0);
    }

    /// A commit goes into a URL only as 7 to 40 hexadecimal digits.
    #[test]
    fn only_a_payload_commit_goes_into_a_url() {
        for commit in ["abc1234", "abc123def456", "ABCDEF0", MERGE] {
            assert!(is_payload_commit(commit), "{commit}");
        }
        for commit in [
            "",
            "abc123",
            &format!("{MERGE}0"),
            "abc123g",
            "abc1234/../x",
            "abc1234?at=x",
            "abc 1234",
        ] {
            assert!(!is_payload_commit(commit), "{commit}");
        }
    }

    /// Neither read sends anything for a cached commit that is not a payload
    /// commit: the text read's head, the image read's head or base.
    #[test]
    fn a_read_of_an_odd_commit_sends_nothing() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(0);
        let get = |_: &str, _: Body| {
            *sent.borrow_mut() += 1;
            ok(json!({ "hash": MERGE }).to_string())
        };
        let odd = "abc123def456/../../x".to_string();
        let text = TextFetch {
            head: odd.clone(),
            ..text_fetch(None, "web/app.ts")
        };
        assert_eq!(
            read_text_with(&acme(), &text, get, || Ok(()), &limits, || NOW),
            Err(ReadEnd::Unavailable)
        );
        for fetch in [
            ImageFetch {
                head: odd.clone(),
                ..image_fetch(None)
            },
            ImageFetch {
                base: odd.clone(),
                ..image_fetch(None)
            },
        ] {
            assert_eq!(
                read_images_with(&acme(), &fetch, get, || Ok(()), &limits, || NOW),
                Err(ReadEnd::Unavailable),
                "{fetch:?}"
            );
        }
        assert_eq!(sent.take(), 0);
    }

    /// `pull-request-viewer`: *Pull-Request Image Reads*: BitBucket's
    /// replies, classified. A redirect is redirected, never unavailable.
    #[test]
    fn an_image_reads_replies_are_classified() {
        let limits = BitbucketLimits::new();
        let verdict = |reply| image_verdict(reply, &limits, NOW);
        assert_eq!(verdict(ok("bytes")), Ok(b"bytes".to_vec()));
        for code in [301, 302, 307, 308] {
            assert_eq!(verdict(status(code)), Err(ReadEnd::Redirected), "{code}");
        }
        assert_eq!(verdict(status(401)), Err(ReadEnd::Unauthenticated));
        assert_eq!(verdict(status(403)), Err(ReadEnd::Unauthenticated));
        assert_eq!(verdict(status(404)), Err(ReadEnd::Unavailable));
        assert_eq!(verdict(status(500)), Err(ReadEnd::Transient));
        assert_eq!(verdict(Err(timed_out())), Err(ReadEnd::Transient));
        assert_eq!(
            verdict(status(429)),
            Err(ReadEnd::Deferred {
                until: limits.deadlines().held_until()
            })
        );
        assert!(
            limits.deadlines().held_until() > NOW,
            "a 429 sets the shared deadline"
        );
    }

    #[test]
    fn a_merge_base_reply_names_a_full_commit() {
        assert_eq!(
            merge_base_in(
                json!({ "type": "commit", "hash": MERGE })
                    .to_string()
                    .as_bytes()
            ),
            Ok(MERGE.to_string())
        );
        for body in [
            json!({ "hash": "abc123def456" }).to_string(),
            json!({ "hash": format!("{}g", &MERGE[..39]) }).to_string(),
            json!({ "hash": 7 }).to_string(),
            json!({ "commit": MERGE }).to_string(),
            json!([MERGE]).to_string(),
            "not json".to_string(),
        ] {
            assert_eq!(
                merge_base_in(body.as_bytes()),
                Err(ReadEnd::Transient),
                "{body}"
            );
        }
    }

    // ------------------------------------------------------------ commits

    const COMMITS: &str =
        "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7/commits";

    fn commits_fetch(link: Option<&str>) -> CommitsFetch {
        CommitsFetch {
            head: "abc123def456".to_string(),
            base: "0123456789ab".to_string(),
            link: link.map(str::to_string),
            credential_fingerprint: crate::credential_store::test_fingerprint("fixture"),
        }
    }

    /// `pull-request-viewer`: *Detail reads are unchanged*: the payload's
    /// `links.commits` is kept when it may be followed and dropped when it
    /// may not, and the read sends its five GETs either way, none of them to
    /// it.
    #[test]
    fn a_detail_read_keeps_a_followable_commits_link_and_never_requests_it() {
        for (link, kept) in [
            (COMMITS, Some(COMMITS)),
            (
                "https://bitbucket.org/acme/api/pull-requests/7/commits",
                None,
            ),
            (
                "https://api.bitbucket.org:443/2.0/repositories/acme/api/pullrequests/7/commits",
                None,
            ),
        ] {
            let mut api = Api::new();
            api.payload["links"]["commits"] = json!({ "href": link });
            let parts = parts_of(&api);
            assert_eq!(
                parts.links.and_then(|links| links.commits).as_deref(),
                kept,
                "{link}"
            );
            assert_eq!(api.urls().len(), 5, "{link}");
            assert!(
                api.urls().iter().all(|url| !url.contains("/commits")),
                "{link}"
            );
        }
        assert_eq!(
            parts_of(&Api::new()).links.and_then(|links| links.commits),
            None
        );
    }

    /// `bitbucket-pull-requests`: *Privacy and Safety*, for a commits read:
    /// exactly one GET, of the payload's link with `pagelen=50` joined to its
    /// query, read as JSON, and no `next` page followed however one is named.
    #[test]
    fn a_commits_read_sends_one_get_of_the_payload_link() {
        let limits = BitbucketLimits::new();
        for (link, asked) in [
            (COMMITS.to_string(), format!("{COMMITS}?pagelen=50")),
            (
                format!("{COMMITS}?topic=true"),
                format!("{COMMITS}?topic=true&pagelen=50"),
            ),
            (format!("{COMMITS}#top"), format!("{COMMITS}?pagelen=50")),
        ] {
            let sent = RefCell::new(Vec::new());
            let cleared = RefCell::new(0);
            let page = json!({
                "values": [{ "hash": "a".repeat(40), "message": "Newest" }],
                "next": format!("{COMMITS}?page=2"),
            });
            let read = read_commits_with(
                &acme(),
                &commits_fetch(Some(&link)),
                |url: &str, body: Body| {
                    sent.borrow_mut().push((url.to_string(), body));
                    ok(page.to_string())
                },
                || {
                    *cleared.borrow_mut() += 1;
                    Ok(())
                },
                &limits,
                || NOW,
            )
            .expect("the read succeeds");
            assert_eq!(sent.take(), [(asked, Body::Json)], "{link}");
            assert_eq!(cleared.take(), 1);
            assert_eq!(read.commits.len(), 1);
            assert_eq!(read.total, None, "a next page with no size counts nothing");
        }
    }

    /// `bitbucket-pull-requests`: *A commits read follows only a checked
    /// payload link*: none, or one off the API, sends nothing.
    #[test]
    fn a_commits_read_without_a_followable_link_sends_nothing() {
        let limits = BitbucketLimits::new();
        let sent = RefCell::new(0);
        for link in [
            None,
            Some("https://bitbucket.org/acme/api/pull-requests/7/commits"),
            Some("https://evil.example/2.0/repositories/acme/api/pullrequests/7/commits"),
            Some(
                "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/7/../../../user",
            ),
        ] {
            let read = read_commits_with(
                &acme(),
                &commits_fetch(link),
                |_: &str, _: Body| {
                    *sent.borrow_mut() += 1;
                    ok("{}")
                },
                || Ok(()),
                &limits,
                || NOW,
            );
            assert_eq!(read, Err(ReadEnd::Unavailable), "{link:?}");
        }
        assert_eq!(sent.take(), 0);
    }

    /// A commits read's reply is classified as a detail read's: a redirect
    /// is unavailable and never followed, and a read that may not send sends
    /// nothing; a page with no `values` list is transient.
    #[test]
    fn a_commits_read_ends_as_its_reply_or_its_clearance_says() {
        let limits = BitbucketLimits::new();
        let fetch = commits_fetch(Some(COMMITS));
        let read = |reply: Result<Reply, TransportFailure>| {
            read_commits_with(
                &acme(),
                &fetch,
                |_: &str, _: Body| reply.clone(),
                || Ok(()),
                &limits,
                || NOW,
            )
        };
        assert_eq!(read(status(302)), Err(ReadEnd::Unavailable));
        assert_eq!(read(status(404)), Err(ReadEnd::Unavailable));
        assert_eq!(read(status(401)), Err(ReadEnd::Unauthenticated));
        assert_eq!(read(status(500)), Err(ReadEnd::Transient));
        assert_eq!(read(ok("{}")), Err(ReadEnd::Transient));
        assert_eq!(read(ok("not json")), Err(ReadEnd::Transient));

        let sent = RefCell::new(0);
        let held = read_commits_with(
            &acme(),
            &fetch,
            |_: &str, _: Body| {
                *sent.borrow_mut() += 1;
                ok("")
            },
            || Err(ReadEnd::Abandoned),
            &limits,
            || NOW,
        );
        assert_eq!(held, Err(ReadEnd::Abandoned));
        assert_eq!(sent.take(), 0);
    }

    /// `pull-request-viewer`: *Pull-Request Commit Reads*: each commit's
    /// hash, the first line of its message, its account's name or else the
    /// name its raw author carries, its date, and its page only on
    /// BitBucket's site; an entry with no hash is skipped, and the page's
    /// `size`, else its count when no page follows, is the total. At most 50
    /// are kept.
    #[test]
    fn a_commits_page_reads_each_commit_and_its_total() {
        let page = json!({
            "size": 75,
            "values": [
                {
                    "hash": "a".repeat(40),
                    "message": "Persist the queue\r\n\nWith a body.",
                    "date": "2026-12-01T10:00:00+00:00",
                    "author": { "raw": "Ada Lovelace <ada@example.com>", "user": { "display_name": "Ada" } },
                    "links": { "html": { "href": "https://bitbucket.org/acme/api/commits/aaa" } },
                },
                {
                    "hash": "b".repeat(40),
                    "message": "",
                    "author": { "raw": "Grace Hopper <grace@example.com>", "user": { "display_name": "" } },
                    "links": { "html": { "href": "https://evil.example/acme/api/commits/bbb" } },
                },
                { "hash": "c".repeat(40), "author": { "raw": "<nobody@example.com>" } },
                { "hash": "", "message": "No hash" },
                { "message": "No hash at all" },
            ],
        });
        let read = commits_in(&page).unwrap();
        assert_eq!(read.total, Some(75));
        assert_eq!(
            read.commits,
            [
                PullRequestCommit {
                    id: "a".repeat(40),
                    headline: "Persist the queue".to_string(),
                    author: Some("Ada".to_string()),
                    committed_at_unix: parse_rfc3339_to_unix("2026-12-01T10:00:00+00:00").unwrap(),
                    url: Some("https://bitbucket.org/acme/api/commits/aaa".to_string()),
                },
                PullRequestCommit {
                    id: "b".repeat(40),
                    headline: String::new(),
                    author: Some("Grace Hopper".to_string()),
                    committed_at_unix: 0,
                    url: None,
                },
                PullRequestCommit {
                    id: "c".repeat(40),
                    headline: String::new(),
                    author: None,
                    committed_at_unix: 0,
                    url: None,
                },
            ]
        );

        let counted = |values: usize, next: bool| {
            let entries: Vec<Value> = (0..values)
                .map(|n| json!({ "hash": format!("{n:040}") }))
                .collect();
            let mut page = json!({ "values": entries });
            if next {
                page["next"] = json!(format!("{COMMITS}?page=2"));
            }
            commits_in(&page).unwrap()
        };
        let three = counted(3, false);
        assert_eq!((three.commits.len(), three.total), (3, Some(3)));
        let more = counted(60, false);
        assert_eq!(
            (more.commits.len(), more.total),
            (COMMITS_PAGE_LEN, Some(60))
        );
        let next = counted(50, true);
        assert_eq!((next.commits.len(), next.total), (50, None));
        let mut null_next = json!({ "values": [], "next": null });
        assert_eq!(commits_in(&null_next).unwrap().total, Some(0));
        null_next["size"] = json!(u64::MAX);
        assert_eq!(commits_in(&null_next).unwrap().total, Some(u32::MAX));
    }

    /// The page length is the read's own: one the link already names is
    /// replaced, never doubled, and the link's other parameters stay.
    #[test]
    fn a_commits_url_asks_for_its_own_page_length() {
        for (link, asked) in [
            (COMMITS.to_string(), format!("{COMMITS}?pagelen=50")),
            (
                format!("{COMMITS}?pagelen=10"),
                format!("{COMMITS}?pagelen=50"),
            ),
            (
                format!("{COMMITS}?pagelen"),
                format!("{COMMITS}?pagelen=50"),
            ),
            (
                format!("{COMMITS}?a=1&pagelen=100&b=2"),
                format!("{COMMITS}?a=1&b=2&pagelen=50"),
            ),
            (
                format!("{COMMITS}?pagelength=3"),
                format!("{COMMITS}?pagelength=3&pagelen=50"),
            ),
            (format!("{COMMITS}?&&"), format!("{COMMITS}?pagelen=50")),
            (
                format!("{COMMITS}?pagelen=10#x"),
                format!("{COMMITS}?pagelen=50"),
            ),
        ] {
            assert_eq!(commits_url(&link), asked, "{link}");
        }
    }

    /// `bitbucket-pull-requests`: *A commits read follows only a checked
    /// payload link*: the link must be the listed pull request's own commits
    /// listing, its workspace and repository in any case; another pull
    /// request's, another repository's, or another listing of this one sends
    /// nothing.
    #[test]
    fn a_commits_read_follows_only_the_pull_requests_own_listing() {
        let limits = BitbucketLimits::new();
        let api = "https://api.bitbucket.org/2.0/repositories";
        let sent = RefCell::new(0);
        let read = |link: &str| {
            read_commits_with(
                &acme(),
                &commits_fetch(Some(link)),
                |_: &str, _: Body| {
                    *sent.borrow_mut() += 1;
                    ok(json!({ "values": [] }).to_string())
                },
                || Ok(()),
                &limits,
                || NOW,
            )
        };
        for link in [
            format!("{api}/acme/api/pullrequests/8/commits"),
            format!("{api}/other/api/pullrequests/7/commits"),
            format!("{api}/acme/web/pullrequests/7/commits"),
            format!("{api}/acme/api/pullrequests/7/statuses"),
            format!("{api}/acme/api/pullrequests/7/commits/extra"),
            format!("{api}/acme/api/pullrequests/7"),
            format!("{api}/acme/api/commits"),
        ] {
            assert_eq!(read(&link), Err(ReadEnd::Unavailable), "{link}");
        }
        assert_eq!(sent.take(), 0);
        for link in [
            format!("{api}/ACME/Api/pullrequests/7/commits"),
            format!("{api}/acme/api/pullrequests/7/commits?ctx=1"),
        ] {
            assert!(read(&link).is_ok(), "{link}");
        }
        assert_eq!(sent.take(), 2);
    }
}
