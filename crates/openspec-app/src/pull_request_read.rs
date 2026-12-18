//! A detail read end to end (`pull-request-viewer`: *Detail Reads Are Scoped
//! to the Snapshot*, *Shared Backoff and Detail Budget*; design D5, D8): the
//! I/O it goes through, and the read itself, which runs on the blocking pool.
//!
//! Everything a read touches outside the service — the clock, the process
//! environment a credential may come from, and the network — goes through
//! [`DetailIo`]. `AppService::pull_request_detail` passes [`LiveIo`]; tests
//! pass their own, so every decision is made over an injected transport and
//! clock.
//!
//! A read resolves its credential as its provider's poller does, then is
//! admitted by its provider's limits (`crate::pull_request_limits`), waiting
//! for a slot while two reads are in flight. Before each request it checks
//! that the provider is still enabled under the credential generation it
//! started with, and asks its permit, which holds it back while a deadline
//! holds and counts the request against the hourly budget. A read that finds
//! the provider disabled or its credential saved sends nothing more, and its
//! result is neither cached nor returned: the cache stores a result only
//! under the same check.
//!
//! A read that is not a manual refresh asks the cache, once its first reply
//! names the commits, whether it may reuse the cached detail's files
//! (`pull-request-viewer`: *Detail Re-reads Reuse Unchanged Files*). The
//! cache answers under the read's own generation; a manual refresh never
//! asks, so it always reads the files in full.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::bitbucket::{self, BitbucketLimits};
use crate::bitbucket_detail::{self, Body};
use crate::credential_store::{BitbucketCredential, CredentialFingerprint, GithubCredential};
use crate::events::PullRequestProvider;
use crate::gitattributes::GitAttributes;
use crate::github::{self, GithubLimits};
use crate::github_detail;
use crate::pull_request_cache::{
    AttributesFetch, CommitsFetch, FileFetch, ImageFetch, PullRequestDetails, ReadDetail,
    RowSignature, TextFetch,
};
use crate::pull_request_detail::{
    assemble, Assembled, Fetched, FileLines, FileReadFailure, ImageSide, PullRequestCommitsOutcome,
    PullRequestDetailOutcome, PullRequestFileOutcome, PullRequestFileTextOutcome,
    PullRequestImageOutcome, PullRequestReference, ReadCommits, ReadEnd, ReadFiles, ReadLinks,
    ReadParts, ReusedFiles, Versions,
};
use crate::pull_request_limits::{Admission, Deadlines, DetailPermit};
use crate::pull_requests::PullRequestSummary;
use crate::settings::SettingsStore;
use crate::usage_http::TransportFailure;
use openspec_core::diff::version_text;
use openspec_core::DiffFile;

/// Everything a detail read touches outside the service.
pub(crate) trait DetailIo: Send + Sync {
    /// The clock, as Unix epoch seconds.
    fn now(&self) -> u64;
    /// The token a GitHub read authenticates with, resolved as the GitHub
    /// poller resolves it.
    fn github_credential(&self, settings: &SettingsStore) -> Option<GithubCredential>;
    /// The credential pair a BitBucket read authenticates with, resolved as
    /// the BitBucket poller resolves it.
    fn bitbucket_credential(&self, settings: &SettingsStore) -> Option<BitbucketCredential>;
    /// One POST of GitHub's detail query or its commits query.
    fn github_post(&self, token: &str, url: &str, body: String) -> Option<github::Reply>;
    /// One GET of a page of GitHub's changed files, or of a file read's
    /// compare.
    fn github_get(&self, token: &str, url: &str) -> Option<github::Reply>;
    /// One GET of a file read's version, as raw bytes.
    fn github_get_raw(&self, token: &str, url: &str) -> Option<github_detail::RawReply>;
    /// One BitBucket GET, its body read as `body` says.
    fn bitbucket_get(
        &self,
        username: &str,
        token: &str,
        url: &str,
        body: Body,
    ) -> Result<bitbucket_detail::Reply, TransportFailure>;
    /// Writes one line to standard error: a failed BitBucket detail read's
    /// (`bitbucket-pull-requests`: *Failures Are Reported on Standard
    /// Error*).
    fn report(&self, line: &str);
}

/// The real I/O: the wall clock, the process environment, and HTTPS.
pub(crate) struct LiveIo;

// coverage:off — the real I/O behind the seam every detail read goes
// through, with no decision of its own: the wall clock (`now_unix`), the
// process environment a credential may come from (read by each provider's
// `resolve_credential`, tested over an injected environment), the
// real HTTPS sends (`github::send` and the two modules' `send_get`s, whose
// replies are read by code tested on built responses), and standard error.
// Every read is tested over `fake::FakeIo` through the same seam.
impl DetailIo for LiveIo {
    fn now(&self) -> u64 {
        now_unix()
    }

    fn github_credential(&self, settings: &SettingsStore) -> Option<GithubCredential> {
        github::resolve_credential(
            |name| std::env::var(name).ok(),
            || settings.github_stored_credential(),
        )
    }

    fn bitbucket_credential(&self, settings: &SettingsStore) -> Option<BitbucketCredential> {
        bitbucket::resolve_credential(
            |name| std::env::var(name).ok(),
            || settings.bitbucket_stored_credential(),
        )
    }

    fn github_post(&self, token: &str, url: &str, body: String) -> Option<github::Reply> {
        github::send(url, body, token)
    }

    fn github_get(&self, token: &str, url: &str) -> Option<github::Reply> {
        github_detail::send_get(url, token)
    }

    fn github_get_raw(&self, token: &str, url: &str) -> Option<github_detail::RawReply> {
        github_detail::send_get_raw(url, token)
    }

    fn bitbucket_get(
        &self,
        username: &str,
        token: &str,
        url: &str,
        body: Body,
    ) -> Result<bitbucket_detail::Reply, TransportFailure> {
        bitbucket_detail::send_get(url, username, token, body)
    }

    fn report(&self, line: &str) {
        eprintln!("{line}");
    }
}
// coverage:on

/// The wall clock, as Unix epoch seconds.
pub(crate) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether `provider` is enabled, as its setting says now.
pub(crate) fn provider_enabled(settings: &SettingsStore, provider: PullRequestProvider) -> bool {
    match provider {
        PullRequestProvider::Github => settings.github_enabled(),
        PullRequestProvider::Bitbucket => settings.bitbucket_enabled(),
    }
}

/// What a read needs of the service: cheap clones of its handles.
#[derive(Clone)]
pub(crate) struct ReadContext {
    pub(crate) settings: Arc<SettingsStore>,
    pub(crate) github_limits: GithubLimits,
    pub(crate) bitbucket_limits: BitbucketLimits,
    pub(crate) details: PullRequestDetails,
}

impl ReadContext {
    fn enabled(&self, provider: PullRequestProvider) -> bool {
        provider_enabled(&self.settings, provider)
    }

    /// Whether a read that began under `generation` may still send: its
    /// provider is enabled and no credential change advanced the generation
    /// since. Every read clears each request by it.
    fn still_current(&self, reference: &PullRequestReference, generation: u64) -> bool {
        self.enabled(reference.provider)
            && self.details.generation(reference.provider) == generation
            && !self
                .settings
                .repository_hidden(&crate::review_groups::repository_key(reference))
    }
}

/// The admitted read's permit, or how the read ends without one: deferred
/// while a deadline or the budget holds, and abandoned when its provider
/// was disabled while it waited for a slot.
fn admitted<D: Deadlines>(admission: Admission<D>) -> Result<DetailPermit<D>, ReadEnd> {
    match admission {
        Admission::Admitted(permit) => Ok(permit),
        Admission::Deferred { until } => Err(ReadEnd::Deferred { until }),
        Admission::Refused => Err(ReadEnd::Abandoned),
    }
}

/// Asked before each of a read's requests: the provider still enabled under
/// the credential generation the read started with, as `current` says, and
/// then the permit, which holds the request back while a deadline holds and
/// otherwise counts it against the hourly budget.
fn clear_to_send<D: Deadlines>(
    current: &dyn Fn() -> bool,
    permit: &DetailPermit<D>,
    now: u64,
) -> Result<(), ReadEnd> {
    if !current() {
        return Err(ReadEnd::Abandoned);
    }
    permit
        .request(now)
        .map_err(|until| ReadEnd::Deferred { until })
}

/// What a read started under `generation` may reuse of the cached detail of
/// `pull_request`, for the commits and links its first reply named: nothing
/// for a manual refresh, which always reads the files in full (design D4).
fn reusable(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    generation: u64,
    credential_fingerprint: CredentialFingerprint,
    manual: bool,
    commits: (&str, &str),
    links: Option<&ReadLinks>,
) -> Option<ReusedFiles> {
    if manual {
        return None;
    }
    let (head, base) = commits;
    context.details.reusable(
        &pull_request.key(),
        generation,
        credential_fingerprint,
        head,
        base,
        links,
    )
}

/// One GitHub read, and when it was admitted.
fn read_github(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    current: &dyn Fn() -> bool,
    (generation, manual): (u64, bool),
    io: &dyn DetailIo,
) -> Result<(ReadParts, u64, CredentialFingerprint), ReadEnd> {
    let credential = io
        .github_credential(&context.settings)
        .ok_or(ReadEnd::Unauthenticated)?;
    let credential_fingerprint = credential.context().fingerprint();
    let limits = &context.github_limits;
    let enabled = || context.enabled(PullRequestProvider::Github);
    let permit = admitted(limits.admit(enabled, || io.now()))?;
    let read_at = io.now();
    let parts = github_detail::read_with(
        pull_request,
        |url, body| io.github_post(credential.token(), url, body),
        |url| io.github_get(credential.token(), url),
        |head, base| {
            reusable(
                context,
                pull_request,
                generation,
                credential_fingerprint,
                manual,
                (head, base),
                None,
            )
        },
        || clear_to_send(current, &permit, io.now()),
        limits,
        || io.now(),
    )?;
    Ok((parts, read_at, credential_fingerprint))
}

/// One BitBucket read, and when it was admitted.
fn read_bitbucket(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    current: &dyn Fn() -> bool,
    (generation, manual): (u64, bool),
    io: &dyn DetailIo,
) -> Result<(ReadParts, u64, CredentialFingerprint), ReadEnd> {
    let credential = io
        .bitbucket_credential(&context.settings)
        .ok_or(ReadEnd::Unauthenticated)?;
    let credential_fingerprint = credential.context().fingerprint();
    let limits = &context.bitbucket_limits;
    let enabled = || context.enabled(PullRequestProvider::Bitbucket);
    let permit = admitted(limits.admit(enabled, || io.now()))?;
    let read_at = io.now();
    let parts = bitbucket_detail::read_with(
        pull_request,
        |url, body| io.bitbucket_get(credential.username(), credential.api_token(), url, body),
        |head, base, links| {
            reusable(
                context,
                pull_request,
                generation,
                credential_fingerprint,
                manual,
                (head, base),
                Some(links),
            )
        },
        || clear_to_send(current, &permit, io.now()),
        limits,
        || io.now(),
        |failure| io.report(&failure.line("bitbucket")),
    )?;
    Ok((parts, read_at, credential_fingerprint))
}

/// The blocking read of the pull request `row` lists in `provider`'s
/// snapshot, through the row's own values. A manual refresh dates the cache's
/// manual bound once its read is stored. Its detail is cached and returned
/// only when the provider is still enabled, under the generation the read
/// started with, as it ends; otherwise a disabled provider refuses and a
/// saved credential leaves the read transient. A deferred read carries any
/// cached detail.
pub(crate) fn read_pull_request(
    context: &ReadContext,
    provider: PullRequestProvider,
    row: PullRequestSummary,
    manual: bool,
    io: &dyn DetailIo,
) -> PullRequestDetailOutcome {
    let Some(reference) = PullRequestReference::of_row(provider, &row) else {
        return PullRequestDetailOutcome::Unavailable;
    };
    let key = reference.key();
    let generation = context.details.generation(provider);
    let current = || context.still_current(&reference, generation);
    let read = match provider {
        PullRequestProvider::Github => {
            read_github(context, &reference, &current, (generation, manual), io)
        }
        PullRequestProvider::Bitbucket => {
            read_bitbucket(context, &reference, &current, (generation, manual), io)
        }
    };
    let end = match read {
        Ok((parts, read_at, credential_fingerprint)) => {
            let signature = RowSignature::of(&row);
            let reused = matches!(parts.files, ReadFiles::Reused(_));
            let links = parts.links.clone();
            let Assembled {
                detail,
                files,
                merge_base,
            } = assemble(reference, row, parts, read_at);
            let read = ReadDetail {
                key: key.clone(),
                detail: detail.clone(),
                files,
                signature,
                generation,
                credential_fingerprint,
                manual_at: manual.then_some(read_at),
                reused,
                merge_base,
                links,
            };
            if context.details.store(read, || context.enabled(provider)) {
                return PullRequestDetailOutcome::Detail {
                    detail: Box::new(detail),
                };
            }
            ReadEnd::Abandoned
        }
        Err(end) => end,
    };
    match end {
        ReadEnd::Abandoned if !context.enabled(provider) => PullRequestDetailOutcome::Refused,
        ReadEnd::Abandoned | ReadEnd::Transient => PullRequestDetailOutcome::Transient,
        ReadEnd::Unauthenticated => PullRequestDetailOutcome::Unauthenticated,
        // A detail read calls every redirect unavailable; only an image read
        // ends redirected.
        ReadEnd::Unavailable | ReadEnd::Redirected => PullRequestDetailOutcome::Unavailable,
        ReadEnd::Deferred { until } => PullRequestDetailOutcome::Deferred {
            until_unix: until,
            detail: context.details.cached(&key, false).map(Box::new),
        },
    }
}

/// The blocking file read of a file GitHub sent without its patch
/// (`pull-request-viewer`: *Detail Reads Are Scoped to the Snapshot*, *GitHub
/// Detail Reads*), of `pull_request` as its matched row spells it, by what
/// the cache said it needs. Governed as a detail read is: the credential
/// resolved as the poller resolves it, admitted by GitHub's limits, and every
/// request cleared by the provider's flag, its credential generation and the
/// permit. What it found is kept, and returned, only under the same check.
pub(crate) fn read_pull_request_file(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    fetch: FileFetch,
    io: &dyn DetailIo,
) -> PullRequestFileOutcome {
    let provider = PullRequestProvider::Github;
    let generation = context.details.generation(provider);
    let current = || context.still_current(pull_request, generation);
    let read = || -> Result<(Fetched, String), ReadEnd> {
        let credential = io
            .github_credential(&context.settings)
            .ok_or(ReadEnd::Unauthenticated)?;
        let limits = &context.github_limits;
        let enabled = || context.enabled(provider);
        let permit = admitted(limits.admit(enabled, || io.now()))?;
        github_detail::read_file_with(
            pull_request,
            &fetch,
            |url| io.github_get(credential.token(), url),
            |url| io.github_get_raw(credential.token(), url),
            || clear_to_send(&current, &permit, io.now()),
            limits,
            || io.now(),
        )
    };
    let end = match read() {
        Ok((fetched, merge_base)) => {
            let content = fetched.content.clone();
            let kept = context.details.keep_fetched(
                &pull_request.key(),
                &fetch,
                &merge_base,
                fetched,
                generation,
                || context.enabled(provider),
            );
            if kept {
                return PullRequestFileOutcome::File {
                    file: DiffFile {
                        content,
                        ..fetch.file
                    },
                };
            }
            ReadEnd::Abandoned
        }
        Err(end) => end,
    };
    file_failure(end, context.enabled(provider))
}

/// The blocking image read of an image file (`pull-request-viewer`:
/// *Pull-Request Image Reads*), of `pull_request` as its matched row spells
/// it, by what the cache said it needs. Governed as a file read is: the
/// credential resolved as the poller resolves it, admitted by the provider's
/// limits, and every request cleared by the provider's flag, its credential
/// generation and the permit. The merge base it read by is kept, and the
/// versions returned, only under the same check; no version's bytes are kept.
/// Each version is checked by its bytes alone.
pub(crate) fn read_pull_request_image(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    fetch: ImageFetch,
    io: &dyn DetailIo,
) -> PullRequestImageOutcome {
    let provider = pull_request.provider;
    let generation = context.details.generation(provider);
    let current = || context.still_current(pull_request, generation);
    let enabled = || context.enabled(provider);
    let read = || -> Result<Versions, ReadEnd> {
        match provider {
            PullRequestProvider::Github => {
                let credential = io
                    .github_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.github_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                github_detail::read_images_with(
                    pull_request,
                    &fetch,
                    |url| io.github_get(credential.token(), url),
                    |url| io.github_get_raw(credential.token(), url),
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
            PullRequestProvider::Bitbucket => {
                let credential = io
                    .bitbucket_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.bitbucket_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                bitbucket_detail::read_images_with(
                    pull_request,
                    &fetch,
                    |url, body| {
                        io.bitbucket_get(credential.username(), credential.api_token(), url, body)
                    },
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
        }
    };
    let end = match read() {
        Ok(versions) => {
            let kept = context.details.keep_merge_base(
                &pull_request.key(),
                &fetch,
                &versions.merge_base,
                generation,
                enabled,
            );
            if kept {
                let side = |version: Option<Vec<u8>>| match version {
                    Some(bytes) => ImageSide::of(&bytes),
                    None => ImageSide::Absent,
                };
                return PullRequestImageOutcome::Images {
                    old: side(versions.old),
                    new: side(versions.new),
                };
            }
            ReadEnd::Abandoned
        }
        Err(end) => end,
    };
    image_failure(end, context.enabled(provider))
}

/// The blocking file text read of a changed file (`pull-request-viewer`:
/// *Pull-Request File Text Reads*), of `pull_request` as its matched row
/// spells it, by what the cache said it needs: one request, governed as an
/// image read is — the credential resolved as the poller resolves it,
/// admitted by the provider's limits, and the request cleared by the
/// provider's flag, its credential generation and the permit. The version's
/// lines are kept, and returned, only under the same check; a version that is
/// not text, or is past the per-file ceiling, is refused and kept nowhere.
pub(crate) fn read_pull_request_text(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    fetch: TextFetch,
    io: &dyn DetailIo,
) -> PullRequestFileTextOutcome {
    let provider = pull_request.provider;
    let generation = context.details.generation(provider);
    let current = || context.still_current(pull_request, generation);
    let enabled = || context.enabled(provider);
    let read = || -> Result<Vec<u8>, ReadEnd> {
        match provider {
            PullRequestProvider::Github => {
                let credential = io
                    .github_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.github_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                github_detail::read_text_with(
                    pull_request,
                    &fetch,
                    |url| io.github_get_raw(credential.token(), url),
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
            PullRequestProvider::Bitbucket => {
                let credential = io
                    .bitbucket_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.bitbucket_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                bitbucket_detail::read_text_with(
                    pull_request,
                    &fetch,
                    |url, body| {
                        io.bitbucket_get(credential.username(), credential.api_token(), url, body)
                    },
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
        }
    };
    let end = match read().map(|bytes| version_text(&bytes).map(Arc::<str>::from)) {
        Ok(None) => return text_refused(),
        Ok(Some(text)) => {
            let kept = context.details.keep_text(
                &pull_request.key(),
                &fetch,
                text.clone(),
                generation,
                enabled,
            );
            if kept {
                return PullRequestFileTextOutcome::Text {
                    lines: FileLines::new(text),
                };
            }
            ReadEnd::Abandoned
        }
        Err(end) => end,
    };
    text_failure(end, context.enabled(provider))
}

/// The blocking commits read of a pull request (`pull-request-viewer`:
/// *Pull-Request Commit Reads*), of `pull_request` as its matched row spells
/// it, by what the cache said it needs: one request, governed as a detail
/// read's are — the credential resolved as the poller resolves it, admitted by
/// the provider's limits, and the request cleared by the provider's flag, its
/// credential generation and the permit, which counts it against the detail
/// budget. On GitHub it sends the constant commits query; on BitBucket the
/// GET of the payload's own `links.commits`. Commits that do not list the
/// head the view rendered answer `Changed` and are kept nowhere; the others
/// are kept, and returned, only under the same check.
pub(crate) fn read_pull_request_commits(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    fetch: CommitsFetch,
    io: &dyn DetailIo,
) -> PullRequestCommitsOutcome {
    let provider = pull_request.provider;
    let generation = context.details.generation(provider);
    let current = || context.still_current(pull_request, generation);
    let enabled = || context.enabled(provider);
    let read = || -> Result<ReadCommits, ReadEnd> {
        match provider {
            PullRequestProvider::Github => {
                let credential = io
                    .github_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.github_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                github_detail::read_commits_with(
                    pull_request,
                    |url, body| io.github_post(credential.token(), url, body),
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
            PullRequestProvider::Bitbucket => {
                let credential = io
                    .bitbucket_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.bitbucket_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                bitbucket_detail::read_commits_with(
                    pull_request,
                    &fetch,
                    |url, body| {
                        io.bitbucket_get(credential.username(), credential.api_token(), url, body)
                    },
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
        }
    };
    let end = match read() {
        // Read after a push the view has not read: the commits are not the
        // rendered head's, so they are neither kept nor shown.
        Ok(commits) if !commits.lists(&fetch.head) => return PullRequestCommitsOutcome::Changed,
        Ok(commits) => {
            let kept = context.details.keep_commits(
                &pull_request.key(),
                &fetch,
                commits.clone(),
                generation,
                enabled,
            );
            if kept {
                return PullRequestCommitsOutcome::of(commits);
            }
            ReadEnd::Abandoned
        }
        Err(end) => end,
    };
    commits_failure(end, context.enabled(provider))
}

/// The blocking attributes read of a pull request (`pull-request-viewer`:
/// *Generated Files Are Collapsed*), of `pull_request` as its matched row
/// spells it, by what the cache said it needs: one request of the base
/// commit's root `.gitattributes`, governed as a file text read's is — the
/// credential resolved as the poller resolves it, admitted by the provider's
/// limits, and the request cleared by the provider's flag, its credential
/// generation and the permit, which counts it against the detail budget.
/// Nothing is sent when the cached detail has learnt its attributes since
/// `fetch` was taken, as when another read has landed.
///
/// A 404 is learnt as no attributes. A version that is not text, or is past
/// the per-file ceiling, and a read that ends without a reply, are kept as a
/// failure, so nothing is generated and nothing is read again before the
/// next detail read. Either is kept only under the same check as the
/// text read's lines. Returns whether attributes that could mark a file
/// generated were kept: when the reader's progress may have changed.
pub(crate) fn read_pull_request_attributes(
    context: &ReadContext,
    pull_request: &PullRequestReference,
    fetch: &AttributesFetch,
    io: &dyn DetailIo,
) -> bool {
    let key = pull_request.key();
    if !context.details.attributes_unread(&key, fetch) {
        return false;
    }
    let provider = pull_request.provider;
    let generation = context.details.generation(provider);
    let current = || context.still_current(pull_request, generation);
    let enabled = || context.enabled(provider);
    let read = || -> Result<Option<Vec<u8>>, ReadEnd> {
        match provider {
            PullRequestProvider::Github => {
                let credential = io
                    .github_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.github_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                github_detail::read_attributes_with(
                    pull_request,
                    fetch,
                    |url| io.github_get_raw(credential.token(), url),
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
            PullRequestProvider::Bitbucket => {
                let credential = io
                    .bitbucket_credential(&context.settings)
                    .ok_or(ReadEnd::Unauthenticated)?;
                let limits = &context.bitbucket_limits;
                let permit = admitted(limits.admit(enabled, || io.now()))?;
                bitbucket_detail::read_attributes_with(
                    pull_request,
                    fetch,
                    |url, body| {
                        io.bitbucket_get(credential.username(), credential.api_token(), url, body)
                    },
                    || clear_to_send(&current, &permit, io.now()),
                    limits,
                    || io.now(),
                )
            }
        }
    };
    let attributes = match read() {
        Ok(None) => Some(GitAttributes::default()),
        Ok(Some(bytes)) => GitAttributes::from_bytes(&bytes),
        Err(_) => None,
    };
    context
        .details
        .keep_attributes(&key, fetch, attributes, generation, enabled)
}

/// How a commits read that ended without its commits is answered, as
/// [`file_failure`] answers a file read.
pub(crate) fn commits_failure(end: ReadEnd, enabled: bool) -> PullRequestCommitsOutcome {
    let (reason, until_unix) = failure(end, enabled);
    PullRequestCommitsOutcome::Failed { reason, until_unix }
}

/// A file text read refused for what the file is: deleted, or its new
/// version past the per-file ceiling, holding a NUL byte or not valid UTF-8.
pub(crate) fn text_refused() -> PullRequestFileTextOutcome {
    PullRequestFileTextOutcome::Failed {
        reason: FileReadFailure::Refused,
        until_unix: None,
    }
}

/// How a file text read that ended without its lines is answered, as
/// [`file_failure`] answers a file read.
pub(crate) fn text_failure(end: ReadEnd, enabled: bool) -> PullRequestFileTextOutcome {
    let (reason, until_unix) = failure(end, enabled);
    PullRequestFileTextOutcome::Failed { reason, until_unix }
}

/// How an image read that ended without its versions is answered, as
/// [`file_failure`] answers a file read.
pub(crate) fn image_failure(end: ReadEnd, enabled: bool) -> PullRequestImageOutcome {
    let (reason, until_unix) = failure(end, enabled);
    PullRequestImageOutcome::Failed { reason, until_unix }
}

/// How a file read that ended without a file is answered: a provider
/// disabled meanwhile refuses, and a credential saved meanwhile, or a detail
/// that changed under it, leaves it transient, so a later load asks again.
pub(crate) fn file_failure(end: ReadEnd, enabled: bool) -> PullRequestFileOutcome {
    let (reason, until_unix) = failure(end, enabled);
    PullRequestFileOutcome::Failed { reason, until_unix }
}

/// Why a file read or an image read that ended without a result failed, and
/// when a deferred one becomes possible.
fn failure(end: ReadEnd, enabled: bool) -> (FileReadFailure, Option<u64>) {
    match end {
        ReadEnd::Abandoned if !enabled => (FileReadFailure::Refused, None),
        ReadEnd::Abandoned | ReadEnd::Transient => (FileReadFailure::Transient, None),
        ReadEnd::Unauthenticated => (FileReadFailure::Unauthenticated, None),
        ReadEnd::Unavailable => (FileReadFailure::Unavailable, None),
        ReadEnd::Redirected => (FileReadFailure::Redirected, None),
        ReadEnd::Deferred { until } => (FileReadFailure::Deferred, Some(until)),
    }
}

/// A scripted provider behind the I/O seam, for the service's tests: a clock
/// the test sets, a credential it can withhold, and a pull request every
/// request reads, each request recorded. A hook may run before any request is
/// answered, which is how a test changes the world between two requests, and
/// a test may push: move the head and change the files later reads see.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;
    use crate::credential_store::CredentialSource;
    use crate::github::RateHeaders;
    use serde_json::{json, Value};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Mutex;

    /// The head and base commits every scripted pull request is read at
    /// until a test pushes.
    pub(crate) const HEAD: &str = "1111111111111111111111111111111111111111";
    pub(crate) const BASE: &str = "2222222222222222222222222222222222222222";

    type Hook = Box<dyn FnMut(usize) + Send>;

    /// What every scripted pull request is read as, and what a push changes.
    #[derive(Debug, Clone)]
    pub(crate) struct Pushed {
        /// Its head commit: GitHub's `headRefOid`, BitBucket's source commit.
        pub(crate) head: String,
        /// Its base commit: GitHub's `baseRefOid`, BitBucket's destination
        /// commit. A test that changes it retargets the pull request.
        pub(crate) base: String,
        /// GitHub's one page of changed files.
        pub(crate) github_files: Value,
        /// BitBucket's diff text, whose files the diffstat does not list
        /// unless they are `README.md`.
        pub(crate) bitbucket_diff: Vec<u8>,
        /// The merge base a compare answers.
        pub(crate) merge_base: String,
        /// Each version a contents GET can read: its path, its commit and
        /// its bytes. Any other is a 404.
        pub(crate) versions: Vec<(String, String, Vec<u8>)>,
        /// The status every contents GET answers; 200 serves the versions.
        pub(crate) contents_status: u16,
        /// The pull request's commits, oldest first, each as its id and
        /// headline: what a commits read lists.
        pub(crate) commits: Vec<(String, String)>,
        /// The `links.commits` BitBucket's payload names, if any.
        pub(crate) bitbucket_commits_link: Option<String>,
        /// The status every BitBucket commits GET answers; 200 serves the
        /// commits.
        pub(crate) commits_status: u16,
    }

    /// The commit every scripted pull request starts from, before its head.
    pub(crate) const FIRST_COMMIT: &str = "3333333333333333333333333333333333333333";
    /// The `links.commits` every scripted BitBucket payload names until a
    /// test changes it.
    pub(crate) const COMMITS_LINK: &str =
        "https://api.bitbucket.org/2.0/repositories/acme/api/pullrequests/42/commits";

    /// The merge base every scripted compare answers.
    pub(crate) const MERGE_BASE: &str = "4444444444444444444444444444444444444444";

    /// Adds to `pushed` a GitHub file at `path` sent without its patch, with
    /// `status` and one added and one removed line, and its versions: `old`
    /// at the merge base and `new` at the pushed head, each when given.
    pub(crate) fn patchless(
        pushed: &mut Pushed,
        path: &str,
        status: &str,
        old: Option<&[u8]>,
        new: Option<&[u8]>,
    ) {
        if let Some(files) = pushed.github_files.as_array_mut() {
            files.push(json!({ "filename": path, "status": status, "additions": 1,
                               "deletions": 1, "sha": format!("sha-{path}") }));
        }
        let merge_base = pushed.merge_base.clone();
        let head = pushed.head.clone();
        for (commit, bytes) in [(merge_base, old), (head, new)] {
            if let Some(bytes) = bytes {
                pushed
                    .versions
                    .push((path.to_string(), commit, bytes.to_vec()));
            }
        }
    }

    /// Adds to `pushed` an image file at `path` with `status` on both
    /// providers, as each sends one: on GitHub with no patch and no counted
    /// lines, and on BitBucket as a binary section of the diff. Its versions
    /// are `old` at the merge base and `new` at the pushed head, each when
    /// given.
    pub(crate) fn image(
        pushed: &mut Pushed,
        path: &str,
        status: &str,
        old: Option<&[u8]>,
        new: Option<&[u8]>,
    ) {
        if let Some(files) = pushed.github_files.as_array_mut() {
            files.push(json!({ "filename": path, "status": status, "additions": 0,
                               "deletions": 0, "sha": format!("sha-{path}") }));
        }
        let (from, header) = match status {
            "added" => ("/dev/null".to_string(), "new file mode 100644\n"),
            _ => (format!("a/{path}"), ""),
        };
        let section = format!(
            "diff --git a/{path} b/{path}\n{header}Binary files {from} and b/{path} differ\n"
        );
        pushed.bitbucket_diff.extend_from_slice(section.as_bytes());
        let merge_base = pushed.merge_base.clone();
        let head = pushed.head.clone();
        for (commit, bytes) in [(merge_base, old), (head, new)] {
            if let Some(bytes) = bytes {
                pushed
                    .versions
                    .push((path.to_string(), commit, bytes.to_vec()));
            }
        }
    }

    impl Default for Pushed {
        /// On GitHub, `src/lib.rs`, small enough to arrive with its hunks,
        /// and `big.rs`, whose 600 lines the budgets withhold; on BitBucket,
        /// a one-line change to `README.md`.
        fn default() -> Self {
            Self {
                head: HEAD.to_string(),
                base: BASE.to_string(),
                github_files: json!([
                    { "filename": "src/lib.rs", "status": "modified", "additions": 1, "deletions": 0,
                      "sha": "sha-lib", "patch": added(1) },
                    { "filename": "big.rs", "status": "added", "additions": 600, "deletions": 0,
                      "sha": "sha-big", "patch": added(600) },
                ]),
                bitbucket_diff: b"diff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -1 +1,2 @@\n a\n+b\n".to_vec(),
                merge_base: MERGE_BASE.to_string(),
                versions: Vec::new(),
                contents_status: 200,
                commits: vec![
                    (FIRST_COMMIT.to_string(), "Start the queue".to_string()),
                    (HEAD.to_string(), "Persist the queue".to_string()),
                ],
                bitbucket_commits_link: Some(COMMITS_LINK.to_string()),
                commits_status: 200,
            }
        }
    }

    pub(crate) struct FakeIo {
        clock: AtomicU64,
        credentialed: AtomicBool,
        requests: Mutex<Vec<String>>,
        hook: Mutex<Option<Hook>>,
        pushed: Mutex<Pushed>,
        bitbucket_failure: Mutex<Option<TransportFailure>>,
        github_gone: AtomicBool,
        reported: Mutex<Vec<String>>,
    }

    impl FakeIo {
        pub(crate) fn new(now: u64) -> Arc<Self> {
            Arc::new(Self {
                clock: AtomicU64::new(now),
                credentialed: AtomicBool::new(true),
                requests: Mutex::new(Vec::new()),
                hook: Mutex::new(None),
                pushed: Mutex::new(Pushed::default()),
                bitbucket_failure: Mutex::new(None),
                github_gone: AtomicBool::new(false),
                reported: Mutex::new(Vec::new()),
            })
        }

        /// Every later BitBucket GET produces no reply, failing with
        /// `failure`.
        pub(crate) fn fail_bitbucket(&self, failure: TransportFailure) {
            *self.bitbucket_failure.lock().unwrap() = Some(failure);
        }

        /// GitHub resolves no pull request from now on, as when one was
        /// deleted or its repository moved: every later detail query is
        /// answered with a null `pullRequest`.
        pub(crate) fn delete_github_pull_request(&self) {
            self.github_gone.store(true, Ordering::SeqCst);
        }

        /// Every line written to standard error so far, in order.
        pub(crate) fn reported(&self) -> Vec<String> {
            self.reported.lock().unwrap().clone()
        }

        pub(crate) fn set_now(&self, now: u64) {
            self.clock.store(now, Ordering::SeqCst);
        }

        /// Changes what every later read sees, as a push would.
        pub(crate) fn push(&self, push: impl FnOnce(&mut Pushed)) {
            push(&mut self.pushed.lock().unwrap());
        }

        fn pushed(&self) -> Pushed {
            self.pushed.lock().unwrap().clone()
        }

        /// Resolves no credential from now on.
        pub(crate) fn withhold_credentials(&self) {
            self.credentialed.store(false, Ordering::SeqCst);
        }

        /// Every request sent so far, in order, each as its method and URL,
        /// and a POST's body.
        pub(crate) fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }

        /// Runs `hook` before each request is answered, with that request's
        /// number, counted from one.
        pub(crate) fn before_request(&self, hook: impl FnMut(usize) + Send + 'static) {
            *self.hook.lock().unwrap() = Some(Box::new(hook));
        }

        fn record(&self, request: String) {
            let number = {
                let mut requests = self.requests.lock().unwrap();
                requests.push(request);
                requests.len()
            };
            if let Some(hook) = self.hook.lock().unwrap().as_mut() {
                hook(number);
            }
        }
    }

    /// A patch adding `lines` lines.
    pub(crate) fn added(lines: usize) -> String {
        let mut patch = format!("@@ -0,0 +1,{lines} @@");
        for n in 0..lines {
            patch.push_str(&format!("\n+line {n}"));
        }
        patch
    }

    fn ok(body: Value) -> Option<github::Reply> {
        Some(github::Reply {
            status: 200,
            headers: RateHeaders::default(),
            body: Some(body.to_string()),
        })
    }

    fn bitbucket_ok(body: impl Into<Vec<u8>>) -> Result<bitbucket_detail::Reply, TransportFailure> {
        Ok(bitbucket_detail::Reply {
            status: 200,
            retry_after: None,
            body: body.into(),
        })
    }

    impl DetailIo for FakeIo {
        fn now(&self) -> u64 {
            self.clock.load(Ordering::SeqCst)
        }

        fn github_credential(&self, _: &SettingsStore) -> Option<GithubCredential> {
            self.credentialed.load(Ordering::SeqCst).then(|| {
                GithubCredential::new("ghp_scripted".to_string(), CredentialSource::Environment)
            })
        }

        fn bitbucket_credential(&self, _: &SettingsStore) -> Option<BitbucketCredential> {
            self.credentialed.load(Ordering::SeqCst).then(|| {
                BitbucketCredential::new(
                    "ada".to_string(),
                    "ATBB-scripted".to_string(),
                    CredentialSource::Legacy,
                )
            })
        }

        /// The detail query of any pull request, at the pushed head, or its
        /// commits query, listing the pushed commits oldest first as GitHub
        /// does.
        fn github_post(&self, _: &str, url: &str, body: String) -> Option<github::Reply> {
            self.record(format!("POST {url} {body}"));
            if self.github_gone.load(Ordering::SeqCst) {
                return ok(json!({ "data": { "repository": { "pullRequest": null } } }));
            }
            let pushed = self.pushed();
            if body.contains("SpecForgePullRequestCommits") {
                let nodes: Vec<Value> = pushed
                    .commits
                    .iter()
                    .map(|(oid, headline)| {
                        json!({ "commit": {
                            "oid": oid, "messageHeadline": headline,
                            "committedDate": "2026-12-01T10:00:00Z",
                            "url": format!("https://github.com/acme/api/commit/{oid}"),
                            "author": { "name": "Ada", "user": { "login": "ada" } },
                        } })
                    })
                    .collect();
                return ok(json!({ "data": { "repository": { "pullRequest": {
                    "commits": { "totalCount": nodes.len(), "nodes": nodes },
                } } } }));
            }
            let total = pushed.github_files.as_array().map_or(0, Vec::len);
            ok(json!({ "data": { "repository": { "pullRequest": {
                "body": "Adds rate limits.",
                "author": { "login": "ada" },
                "baseRefName": "main", "headRefName": "feature",
                "baseRefOid": pushed.base, "headRefOid": pushed.head,
                "files": { "totalCount": total },
            } } } }))
        }

        /// The pushed files, on one page; a compare, with the merge base.
        fn github_get(&self, _: &str, url: &str) -> Option<github::Reply> {
            self.record(format!("GET {url}"));
            let pushed = self.pushed();
            if url.contains("/compare/") {
                return ok(json!({ "merge_base_commit": { "sha": pushed.merge_base } }));
            }
            ok(pushed.github_files)
        }

        /// A version the push scripted, at the scripted status.
        fn github_get_raw(&self, _: &str, url: &str) -> Option<github_detail::RawReply> {
            self.record(format!("GET {url}"));
            let pushed = self.pushed();
            let version = pushed
                .versions
                .iter()
                .find(|(path, commit, _)| url.ends_with(&format!("/contents/{path}?ref={commit}")));
            let (status, body) = match (pushed.contents_status, version) {
                (200, Some((_, _, bytes))) => (200, Some(bytes.clone())),
                (200, None) => (404, None),
                (status @ (403 | 429), _) => (status, Some(Vec::new())),
                (status, _) => (status, None),
            };
            Some(github_detail::RawReply {
                status,
                headers: RateHeaders::default(),
                body,
            })
        }

        /// Any pull request, with the pushed diff, no comments and no
        /// statuses. Its links name its commits, as BitBucket's do. Every
        /// GET fails once a test has made BitBucket fail.
        fn bitbucket_get(
            &self,
            _: &str,
            _: &str,
            url: &str,
            _: Body,
        ) -> Result<bitbucket_detail::Reply, TransportFailure> {
            self.record(format!("GET {url}"));
            let failure = self.bitbucket_failure.lock().unwrap().clone();
            if let Some(failure) = failure {
                return Err(failure);
            }
            let api = "https://api.bitbucket.org/2.0/repositories";
            let pushed = self.pushed();
            if url.contains("/merge-base/") {
                return bitbucket_ok(
                    json!({ "type": "commit", "hash": pushed.merge_base }).to_string(),
                );
            }
            if url.contains("/src/") {
                let version = pushed
                    .versions
                    .iter()
                    .find(|(path, commit, _)| url.ends_with(&format!("/src/{commit}/{path}")));
                let (status, body) = match (pushed.contents_status, version) {
                    (200, Some((_, _, bytes))) => (200, bytes.clone()),
                    (200, None) => (404, Vec::new()),
                    (status, _) => (status, Vec::new()),
                };
                return Ok(bitbucket_detail::Reply {
                    status,
                    retry_after: None,
                    body,
                });
            }
            if url.contains("/commits") {
                let values: Vec<Value> = pushed
                    .commits
                    .iter()
                    .rev()
                    .map(|(hash, headline)| {
                        json!({
                            "hash": hash, "message": format!("{headline}\n\nThe body."),
                            "date": "2026-12-01T10:00:00+00:00",
                            "author": { "raw": "Ada <ada@example.com>", "user": { "display_name": "Ada" } },
                            "links": { "html": { "href": format!("https://bitbucket.org/acme/api/commits/{hash}") } },
                        })
                    })
                    .collect();
                return Ok(bitbucket_detail::Reply {
                    status: pushed.commits_status,
                    retry_after: None,
                    body: json!({ "pagelen": 50, "values": values })
                        .to_string()
                        .into_bytes(),
                });
            }
            if url.contains("/diffstat/") {
                bitbucket_ok(
                    json!({ "values": [{
                    "status": "modified", "lines_added": 1, "lines_removed": 0,
                    "old": { "path": "README.md" }, "new": { "path": "README.md" },
                }] })
                    .to_string(),
                )
            } else if url.contains("/diff/") {
                bitbucket_ok(pushed.bitbucket_diff)
            } else if url.contains("/comments") || url.contains("/statuses") {
                bitbucket_ok(json!({ "values": [] }).to_string())
            } else {
                let mut payload = json!({
                    "description": "Adds rate limits.",
                    "source": { "branch": { "name": "feature" }, "commit": { "hash": pushed.head } },
                    "destination": { "branch": { "name": "main" }, "commit": { "hash": pushed.base } },
                    "links": {
                        "diff": { "href": format!("{api}/acme/api/diff/acme/api:{}%0D{}?topic=true", pushed.head, pushed.base) },
                        "diffstat": { "href": format!("{api}/acme/api/diffstat/acme/api:{}%0D{}?topic=true", pushed.head, pushed.base) },
                    },
                });
                if let Some(link) = pushed.bitbucket_commits_link {
                    payload["links"]["commits"] = json!({ "href": link });
                }
                bitbucket_ok(payload.to_string())
            }
        }

        fn report(&self, line: &str) {
            self.reported.lock().unwrap().push(line.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{FakeIo, BASE, HEAD};
    use super::*;
    use crate::bitbucket::BitbucketDeadline;
    use crate::pull_request_cache::FileAnswer;
    use crate::pull_request_limits::admit_or_fail;

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn an_admission_becomes_a_permit_or_how_the_read_ends() {
        let deferred = Admission::<BitbucketDeadline>::Deferred { until: NOW };
        assert!(admitted(deferred).is_err_and(|end| end == ReadEnd::Deferred { until: NOW }));
        let refused = Admission::<BitbucketDeadline>::Refused;
        assert!(admitted(refused).is_err_and(|end| end == ReadEnd::Abandoned));
        let limits = BitbucketLimits::new();
        assert!(admitted(admit_or_fail(&limits, true, NOW)).is_ok());
    }

    /// A request is cleared only while the read is current, and then only
    /// outside a deadline, and each one cleared is counted.
    #[test]
    fn a_request_is_cleared_while_current_and_counted() {
        let limits = BitbucketLimits::new();
        let permit = match admit_or_fail(&limits, true, NOW) {
            Admission::Admitted(permit) => permit,
            other => panic!("admitted, got {other:?}"),
        };
        assert_eq!(
            clear_to_send(&|| false, &permit, NOW),
            Err(ReadEnd::Abandoned)
        );
        assert_eq!(limits.spent(NOW), 0, "an abandoned request is not counted");
        assert_eq!(clear_to_send(&|| true, &permit, NOW), Ok(()));
        assert_eq!(limits.spent(NOW), 1);
        limits.rate_limited(Some(60), NOW);
        assert_eq!(
            clear_to_send(&|| true, &permit, NOW + 59),
            Err(ReadEnd::Deferred { until: NOW + 60 })
        );
        assert_eq!(limits.spent(NOW + 59), 1, "nor is a deferred one");
    }

    #[test]
    fn a_provider_is_enabled_as_its_own_setting_says() {
        let cfg = tempfile::tempdir().unwrap();
        let settings = SettingsStore::load(cfg.path().join("settings.json"));
        settings.set_github_enabled(true).unwrap();
        assert!(provider_enabled(&settings, PullRequestProvider::Github));
        assert!(!provider_enabled(&settings, PullRequestProvider::Bitbucket));
        settings.set_bitbucket_enabled(true).unwrap();
        settings.set_github_enabled(false).unwrap();
        assert!(!provider_enabled(&settings, PullRequestProvider::Github));
        assert!(provider_enabled(&settings, PullRequestProvider::Bitbucket));
    }

    // ---- the reads, over the scripted I/O ----

    /// A read's world: a settings file with both providers enabled, fresh
    /// limits and an empty cache.
    fn enabled_context() -> (tempfile::TempDir, ReadContext) {
        let cfg = tempfile::tempdir().unwrap();
        let settings = SettingsStore::load(cfg.path().join("settings.json"));
        settings.set_github_enabled(true).unwrap();
        settings.set_bitbucket_enabled(true).unwrap();
        let context = ReadContext {
            settings: Arc::new(settings),
            github_limits: GithubLimits::new(),
            bitbucket_limits: BitbucketLimits::new(),
            details: PullRequestDetails::default(),
        };
        (cfg, context)
    }

    #[test]
    fn hiding_a_destination_stops_the_next_request_of_an_admitted_read() {
        let (_cfg, context) = enabled_context();
        let reference = PullRequestReference::of_row(PullRequestProvider::Github, &row()).unwrap();
        assert!(context.still_current(&reference, 0));
        context
            .settings
            .set_repository_visibility("github/acme/api", false)
            .unwrap();
        assert!(!context.still_current(&reference, 0));
        context
            .settings
            .set_repository_visibility("github/acme/api", true)
            .unwrap();
        assert!(context.still_current(&reference, 0));
    }

    /// The row of `acme/api#42`, as a snapshot lists it.
    fn row() -> PullRequestSummary {
        PullRequestSummary {
            id: 42,
            title: "Add rate limits".to_string(),
            repo_full_name: "acme/api".to_string(),
            source_branch: "feature".to_string(),
            destination_branch: "main".to_string(),
            url: "https://github.com/acme/api/pull/42".to_string(),
            draft: false,
            updated_at_unix: NOW - 60,
            review: None,
            open_tasks: 0,
            author: None,
            checks: None,
            conflicting: false,
            unresolved_threads: 0,
            source_repo_full_name: "acme/api".to_string(),
            head_commit: None,
            commits: None,
            comments: None,
        }
    }

    fn acme(provider: PullRequestProvider) -> PullRequestReference {
        PullRequestReference::of_row(provider, &row()).unwrap()
    }

    /// Makes the world move under a read as its `last` request is answered —
    /// after that request was cleared to send, before what the read found is
    /// stored — by running `then`.
    fn as_request_is_answered(io: &FakeIo, last: usize, then: impl Fn() + Send + 'static) {
        io.before_request(move |number| {
            if number == last {
                then();
            }
        });
    }

    #[test]
    fn a_row_without_an_owner_is_unavailable_and_sends_nothing() {
        let (_cfg, context) = enabled_context();
        let io = FakeIo::new(NOW);
        let ownerless = PullRequestSummary {
            repo_full_name: "api".to_string(),
            ..row()
        };
        for provider in [PullRequestProvider::Github, PullRequestProvider::Bitbucket] {
            assert_eq!(
                read_pull_request(&context, provider, ownerless.clone(), false, &*io),
                PullRequestDetailOutcome::Unavailable
            );
        }
        assert!(io.requests().is_empty());
    }

    /// `pull-request-viewer`: *Detail Reads Are Scoped to the Snapshot*. What
    /// a read found is cached and returned only while its provider is still
    /// enabled under the credential generation it started with, checked
    /// again as it is stored.
    #[test]
    fn a_detail_read_that_ends_under_another_credential_is_transient_and_not_cached() {
        for provider in [PullRequestProvider::Github, PullRequestProvider::Bitbucket] {
            // Undisturbed, the read is the detail, cached.
            let (_cfg, context) = enabled_context();
            let io = FakeIo::new(NOW);
            let read = read_pull_request(&context, provider, row(), false, &*io);
            assert!(
                matches!(read, PullRequestDetailOutcome::Detail { .. }),
                "{provider:?}: {read:?}"
            );
            let key = acme(provider).key();
            assert!(context.details.cached(&key, false).is_some());
            let requests = io.requests().len();

            // A credential saved as the last request is answered: the same
            // requests are sent, and nothing of them is kept.
            let (_cfg, context) = enabled_context();
            let io = FakeIo::new(NOW);
            let details = context.details.clone();
            as_request_is_answered(&io, requests, move || details.forget(provider));
            assert_eq!(
                read_pull_request(&context, provider, row(), false, &*io),
                PullRequestDetailOutcome::Transient,
                "{provider:?}"
            );
            assert_eq!(io.requests().len(), requests, "{provider:?}");
            assert!(context.details.cached(&key, false).is_none());

            // The provider disabled at that moment instead: refused.
            let (_cfg, context) = enabled_context();
            let io = FakeIo::new(NOW);
            let settings = context.settings.clone();
            as_request_is_answered(&io, requests, move || match provider {
                PullRequestProvider::Github => settings.set_github_enabled(false).unwrap(),
                PullRequestProvider::Bitbucket => settings.set_bitbucket_enabled(false).unwrap(),
            });
            assert_eq!(
                read_pull_request(&context, provider, row(), false, &*io),
                PullRequestDetailOutcome::Refused,
                "{provider:?}"
            );
            assert!(context.details.cached(&key, false).is_none());
        }
    }

    /// A pull request GitHub no longer resolves — deleted, or its repository
    /// moved — is unavailable after the one request that said so, and
    /// nothing is cached for it.
    #[test]
    fn a_pull_request_github_no_longer_resolves_is_unavailable() {
        let (_cfg, context) = enabled_context();
        let io = FakeIo::new(NOW);
        io.delete_github_pull_request();
        assert_eq!(
            read_pull_request(&context, PullRequestProvider::Github, row(), false, &*io),
            PullRequestDetailOutcome::Unavailable
        );
        assert_eq!(io.requests().len(), 1);
        let key = acme(PullRequestProvider::Github).key();
        assert!(context.details.cached(&key, false).is_none());
    }

    /// A context whose cache holds the detail of `acme/api#42` on GitHub with
    /// `page.tsx`, sent without its patch, and what a file read of it needs.
    fn with_a_patchless_page() -> (tempfile::TempDir, ReadContext, Arc<FakeIo>, FileFetch) {
        let (cfg, context) = enabled_context();
        let io = FakeIo::new(NOW);
        io.push(|pushed| {
            fake::patchless(
                pushed,
                "page.tsx",
                "modified",
                Some(b"a\nb\nc\n"),
                Some(b"a\nB\nc\n"),
            )
        });
        let read = read_pull_request(&context, PullRequestProvider::Github, row(), false, &*io);
        assert!(matches!(read, PullRequestDetailOutcome::Detail { .. }));
        let key = acme(PullRequestProvider::Github).key();
        let fetch = match context.details.file(&key, "page.tsx", HEAD, BASE) {
            Ok(FileAnswer::Fetch(fetch)) => fetch,
            other => panic!("a file to fetch, got {other:?}"),
        };
        (cfg, context, io, fetch)
    }

    /// A file read keeps and returns what it found on the same terms as a
    /// detail read: not under a credential saved, nor a provider disabled,
    /// as it ends.
    #[test]
    fn a_file_read_that_ends_under_another_credential_is_transient_and_not_kept() {
        let github = PullRequestProvider::Github;
        let reference = acme(github);
        let key = reference.key();

        // Undisturbed, the file is read and kept: the cache answers it next.
        let (_cfg, context, io, fetch) = with_a_patchless_page();
        let before = io.requests().len();
        let read = read_pull_request_file(&context, &reference, fetch, &*io);
        let PullRequestFileOutcome::File { file } = read else {
            panic!("the file, got {read:?}");
        };
        assert_eq!(file.new_path.as_deref(), Some("page.tsx"));
        let total = io.requests().len();
        assert!(total > before, "a file read sends requests");
        assert!(matches!(
            context.details.file(&key, "page.tsx", HEAD, BASE),
            Ok(FileAnswer::Ready(_))
        ));

        // A credential saved as its last request is answered.
        let (_cfg, context, io, fetch) = with_a_patchless_page();
        let details = context.details.clone();
        as_request_is_answered(&io, total, move || details.forget(github));
        assert_eq!(
            read_pull_request_file(&context, &reference, fetch, &*io),
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Transient,
                until_unix: None,
            }
        );
        assert_eq!(io.requests().len(), total);

        // The provider disabled at that moment instead.
        let (_cfg, context, io, fetch) = with_a_patchless_page();
        let settings = context.settings.clone();
        as_request_is_answered(&io, total, move || {
            settings.set_github_enabled(false).unwrap()
        });
        assert_eq!(
            read_pull_request_file(&context, &reference, fetch, &*io),
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Refused,
                until_unix: None,
            }
        );
        assert!(
            matches!(
                context.details.file(&key, "page.tsx", HEAD, BASE),
                Ok(FileAnswer::Fetch(_))
            ),
            "what the refused read found was not kept"
        );
    }

    const PNG: &[u8] = include_bytes!("../../openspec-core/tests/fixtures/images/three-by-two.png");

    /// A context whose cache holds the detail of `acme/api#42` on GitHub with
    /// the added image `icons/new.png`, and what an image read of it needs.
    fn with_an_added_image() -> (tempfile::TempDir, ReadContext, Arc<FakeIo>, ImageFetch) {
        let (cfg, context) = enabled_context();
        let io = FakeIo::new(NOW);
        io.push(|pushed| fake::image(pushed, "icons/new.png", "added", None, Some(PNG)));
        let read = read_pull_request(&context, PullRequestProvider::Github, row(), false, &*io);
        assert!(matches!(read, PullRequestDetailOutcome::Detail { .. }));
        let key = acme(PullRequestProvider::Github).key();
        let fetch = context
            .details
            .image_fetch(&key, "icons/new.png", HEAD, BASE)
            .expect("the image is one of the detail's files");
        (cfg, context, io, fetch)
    }

    /// An image read returns its versions, and keeps the merge base it read
    /// by, on the same terms.
    #[test]
    fn an_image_read_that_ends_under_another_credential_is_transient_and_keeps_nothing() {
        let github = PullRequestProvider::Github;
        let reference = acme(github);
        let key = reference.key();
        let kept_merge_base = |context: &ReadContext| {
            context
                .details
                .image_fetch(&key, "icons/new.png", HEAD, BASE)
                .expect("still cached")
                .merge_base
        };

        // Undisturbed: the versions, and the merge base kept for the next.
        let (_cfg, context, io, fetch) = with_an_added_image();
        assert_eq!(fetch.merge_base, None);
        let before = io.requests().len();
        assert_eq!(
            read_pull_request_image(&context, &reference, fetch, &*io),
            PullRequestImageOutcome::Images {
                old: ImageSide::Absent,
                new: ImageSide::of(PNG),
            }
        );
        let total = io.requests().len();
        assert!(total > before, "an image read sends requests");
        assert_eq!(kept_merge_base(&context).as_deref(), Some(fake::MERGE_BASE));

        // The provider disabled as its last request is answered: refused,
        // and the merge base it read by is not kept.
        let (_cfg, context, io, fetch) = with_an_added_image();
        let settings = context.settings.clone();
        as_request_is_answered(&io, total, move || {
            settings.set_github_enabled(false).unwrap()
        });
        assert_eq!(
            read_pull_request_image(&context, &reference, fetch, &*io),
            PullRequestImageOutcome::Failed {
                reason: FileReadFailure::Refused,
                until_unix: None,
            }
        );
        assert_eq!(io.requests().len(), total);
        assert_eq!(kept_merge_base(&context), None);

        // A credential saved at that moment instead: transient.
        let (_cfg, context, io, fetch) = with_an_added_image();
        let details = context.details.clone();
        as_request_is_answered(&io, total, move || details.forget(github));
        assert_eq!(
            read_pull_request_image(&context, &reference, fetch, &*io),
            PullRequestImageOutcome::Failed {
                reason: FileReadFailure::Transient,
                until_unix: None,
            }
        );
    }

    /// How a file read or an image read that ended without a result is
    /// answered, end by end: only an abandoned read asks whether the
    /// provider is still enabled, and only a deferred one says when.
    #[test]
    fn each_way_a_read_ends_is_its_own_failure() {
        use FileReadFailure as F;
        let ends = [
            (ReadEnd::Abandoned, true, F::Transient, None),
            (ReadEnd::Abandoned, false, F::Refused, None),
            (ReadEnd::Transient, true, F::Transient, None),
            (ReadEnd::Transient, false, F::Transient, None),
            (ReadEnd::Unauthenticated, true, F::Unauthenticated, None),
            (ReadEnd::Unauthenticated, false, F::Unauthenticated, None),
            (ReadEnd::Unavailable, true, F::Unavailable, None),
            (ReadEnd::Unavailable, false, F::Unavailable, None),
            (ReadEnd::Redirected, true, F::Redirected, None),
            (ReadEnd::Redirected, false, F::Redirected, None),
            (
                ReadEnd::Deferred { until: NOW + 60 },
                true,
                F::Deferred,
                Some(NOW + 60),
            ),
            (
                ReadEnd::Deferred { until: NOW + 60 },
                false,
                F::Deferred,
                Some(NOW + 60),
            ),
        ];
        for (end, enabled, reason, until_unix) in ends {
            assert_eq!(
                file_failure(end, enabled),
                PullRequestFileOutcome::Failed { reason, until_unix },
                "{end:?}, enabled: {enabled}"
            );
            assert_eq!(
                image_failure(end, enabled),
                PullRequestImageOutcome::Failed { reason, until_unix },
                "{end:?}, enabled: {enabled}"
            );
        }
    }

    /// A read with no credential to send ends unauthenticated before any
    /// request.
    #[test]
    fn a_file_read_without_a_credential_is_unauthenticated_and_sends_nothing() {
        let (_cfg, context, io, fetch) = with_a_patchless_page();
        let before = io.requests().len();
        io.withhold_credentials();
        assert_eq!(
            read_pull_request_file(&context, &acme(PullRequestProvider::Github), fetch, &*io),
            PullRequestFileOutcome::Failed {
                reason: FileReadFailure::Unauthenticated,
                until_unix: None,
            }
        );
        assert_eq!(io.requests().len(), before);
    }
}
