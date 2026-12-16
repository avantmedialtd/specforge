//! The pull-request viewer's detail cache (`pull-request-viewer`: *Detail
//! Reads Are Scoped to the Snapshot*; design D5).
//!
//! The last detail of each pull request is kept in memory only, keyed by its
//! canonical reference, holding at most [`CAPACITY`] and dropping the least
//! recently used. It serves four uses: a reopened view paints at once; a pull
//! request that leaves its list keeps its last detail, marked no longer
//! listed; a withheld file loads from it, with no request; and a review mark
//! is keyed against it.
//!
//! A read is answered from it, with no request, while its entry is under
//! [`FRESH_SECS`] old and its row unchanged, unless a manual refresh asks and
//! no manual refresh of that pull request sent a read in the last
//! [`MANUAL_REFRESH_SECS`]. At most one read of a pull request is in flight:
//! a caller asking for one whose read is in flight receives that read's
//! outcome rather than starting another.
//!
//! Each provider has a credential generation, which disabling it or saving
//! its credential advances, dropping its entries at once. A read is stored
//! only while the generation it started under is still current, checked
//! under the same lock that advances it, so a read in flight across a
//! credential change never lands in the cache: an entry only ever exists for
//! its provider's current generation. Every time is Unix epoch seconds,
//! passed in.

use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard};

use openspec_core::diff::REQUESTED_FILE_BYTES_LIMIT;
use openspec_core::pr_content_image::{canonical_source, image_sources};
use openspec_core::{DiffContent, DiffFile, FileStatus, LineKind};
use tokio::sync::watch;

use crate::credential_store::CredentialFingerprint;
use crate::events::PullRequestProvider;
use crate::gitattributes::{GitAttributes, ATTRIBUTES_PATH};
use crate::pull_request_content_images::{
    published_bodies, ContentImageAuthority, PublishedBodies,
};
use crate::pull_request_detail::{
    file_path, CachedFile, FetchPaths, Fetched, PullRequestCommitsOutcome, PullRequestDetail,
    PullRequestDetailOutcome, PullRequestKey, ReadCommits, ReadLinks, ReusedFiles,
};
use crate::pull_requests::{ChecksState, PullRequestSummary};
use crate::review_actions::CommitBasis;

/// The most details the cache holds.
pub const CAPACITY: usize = 32;
/// The most file text, in bytes, the cache keeps across every detail for
/// context expansion: four files at the 8 MiB per-file ceiling.
pub const KEPT_TEXT_BYTES_LIMIT: usize = 4 * REQUESTED_FILE_BYTES_LIMIT;
/// A cached detail younger than this is answered with no request while its
/// row is unchanged.
pub const FRESH_SECS: u64 = 60;
/// A manual refresh reads past the freshness rule unless a manual refresh of
/// the same pull request sent a read this recently.
pub const MANUAL_REFRESH_SECS: u64 = 30;

/// What a row says that its cached detail goes stale with: its updated time
/// and, on GitHub, its checks and its unresolved conversations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowSignature {
    updated_at_unix: u64,
    checks: Option<ChecksState>,
    unresolved_threads: u32,
}

impl RowSignature {
    pub(crate) fn of(row: &PullRequestSummary) -> Self {
        Self {
            updated_at_unix: row.updated_at_unix,
            checks: row.checks,
            unresolved_threads: row.unresolved_threads,
        }
    }
}

/// The freshness rule, for a cached detail `age` seconds old whose row is
/// unchanged or not, when the last manual refresh of it that sent a read was
/// `since_manual_read` seconds ago, if ever:
///
/// fromCache ⇔ age < 60 ∧ row unchanged ∧ ¬(manual ∧ now − lastManualRead ≥ 30)
fn answer_from_cache(
    age: u64,
    row_unchanged: bool,
    manual: bool,
    since_manual_read: Option<u64>,
) -> bool {
    let fresh = age < FRESH_SECS && row_unchanged;
    let manual_reads = manual && since_manual_read.is_none_or(|since| since >= MANUAL_REFRESH_SECS);
    fresh && !manual_reads
}

/// One cached detail, and beside each of its files what the cache keeps of
/// it.
#[derive(Debug, Clone)]
pub(crate) struct CachedDetail {
    pub(crate) detail: PullRequestDetail,
    /// In the order of `detail.files`.
    pub(crate) files: Vec<CachedFile>,
    /// The row it was read through.
    signature: RowSignature,
    /// When a manual refresh of it last sent a read.
    last_manual_read: Option<u64>,
    /// The merge base a file read or an image read learned, kept so the next
    /// one of this detail sends no compare. A new read of the pull request
    /// keeps it while that read reports the same head and base commits, and
    /// drops it otherwise.
    merge_base: Option<String>,
    /// The BitBucket links it was read by; `None` on GitHub.
    links: Option<ReadLinks>,
    /// The commits a commits read found, kept so showing the rail again
    /// sends nothing (`pull-request-viewer`: *Pull-Request Commit Reads*).
    /// A new read of the pull request keeps them while that read reports the
    /// same head and base commits, and drops them otherwise.
    commits: Option<ReadCommits>,
    /// What is known of the head commit's root `.gitattributes`
    /// (`pull-request-viewer`: *Generated Files Are Skipped*). A new read of
    /// the pull request keeps attributes it learnt while that read reports
    /// the same head commit, and drops them otherwise; a failed read is
    /// forgotten by any new read, so each detail read allows one retry.
    attributes: Attributes,
    /// The paths of `files` the attributes mark generated, matched once,
    /// outside the cache lock, after they are learnt. Dropped by every new
    /// read, since a retarget keeps the attributes but changes the files.
    generated: Option<Arc<BTreeSet<String>>>,
    /// Stable fingerprint of the credential that read this detail. Private to
    /// the service; it is never copied into [`PullRequestDetail`].
    credential_fingerprint: CredentialFingerprint,
    /// Source authority for embedded images, indexed outside the cache lock.
    published_bodies: PublishedBodies,
}

/// What a cached detail knows of its head commit's root `.gitattributes`
/// (`pull-request-viewer`: *Generated Files Are Skipped*).
#[derive(Debug, Clone, Default)]
pub(crate) enum Attributes {
    /// Not learnt yet: the first progress read at this head reads it.
    #[default]
    Unread,
    /// The read failed: nothing is generated, and nothing is read again until
    /// the next detail read, of the same commits or not.
    Failed,
    /// Learnt, from the diff or from an attributes read; empty when the
    /// head has no `.gitattributes`.
    Read(Arc<GitAttributes>),
}

/// What an attributes read needs, all from the cached detail: the commits it
/// is read at, the head's alone in its request, and the credential the
/// detail was read under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttributesFetch {
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) credential_fingerprint: CredentialFingerprint,
}

impl AttributesFetch {
    /// Whether `detail` is of these commits.
    pub(crate) fn matches(&self, detail: &PullRequestDetail) -> bool {
        detail.head_commit == self.head && detail.base_commit == self.base
    }

    /// Whether `entry` is the cached detail these commits and credential
    /// were taken from.
    fn names(&self, entry: &CachedDetail) -> bool {
        entry.detail.head_commit == self.head
            && entry.detail.base_commit == self.base
            && entry.credential_fingerprint == self.credential_fingerprint
    }
}

/// What the generated paths of a cached detail take (`pull-request-viewer`:
/// *Generated Files Are Skipped*), all to be done outside the cache lock.
#[derive(Debug, Clone)]
pub(crate) enum GeneratedStep {
    /// Matched already.
    Known(Arc<BTreeSet<String>>),
    /// The attributes are learnt: match `paths` against them, then keep the
    /// result with [`PullRequestDetails::keep_generated`].
    Match {
        attributes: Arc<GitAttributes>,
        paths: Vec<String>,
    },
    /// The diff holds the whole file, `text`: parse it and match `paths`,
    /// then keep both with [`PullRequestDetails::keep_learnt`].
    Parse { text: String, paths: Vec<String> },
    /// Nothing is generated yet; `read` says whether an attributes read is
    /// still to learn the file, rather than having failed.
    Unknown { read: bool },
}

/// The head commit's root `.gitattributes` when the diff holds its whole new
/// version: the pull request adds it and its hunks arrived, shown or
/// withheld. `None` when an attributes read must learn it. The text alone:
/// it is parsed outside the cache lock.
fn attributes_in_diff(entry: &CachedDetail) -> Option<String> {
    let (file, cached) = entry
        .detail
        .files
        .iter()
        .zip(&entry.files)
        .find(|(file, _)| file.new_path.as_deref() == Some(ATTRIBUTES_PATH))?;
    if file.status != FileStatus::Added {
        return None;
    }
    let hunks = match &file.content {
        DiffContent::Hunks { hunks } => hunks,
        _ => cached.withheld.as_ref()?,
    };
    let text: Vec<&str> = hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .filter(|line| line.kind == LineKind::Added)
        .map(|line| line.text.as_str())
        .collect();
    Some(text.join("\n"))
}

/// A file of the cached detail, as `get_pull_request_file` asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileAnswer {
    /// The file, from the cache.
    Ready(DiffFile),
    /// A file sent without its patch and not read yet: a file read fetches it.
    Fetch(FileFetch),
}

/// What a file read needs, all from the cached detail: the file as the
/// detail carries it, the paths to fetch, the commits, and the merge base
/// when a file read of this detail has learned it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileFetch {
    pub(crate) file: DiffFile,
    pub(crate) paths: FetchPaths,
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) merge_base: Option<String>,
    pub(crate) credential_fingerprint: CredentialFingerprint,
}

/// What an image read needs, all from the cached detail (`pull-request-viewer`:
/// *Pull-Request Image Reads*): the paths of the file's two versions, none on
/// a side it does not have, the commits, and the merge base when a file read
/// or an image read of this detail has learned it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImageFetch {
    pub(crate) paths: FetchPaths,
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) merge_base: Option<String>,
    pub(crate) credential_fingerprint: CredentialFingerprint,
}

/// What a file text read of a changed file needs, all from the cached detail
/// (`pull-request-viewer`: *Pull-Request File Text Reads*): the path the view
/// keys it by, its paths, the new one read at the head commit, and the
/// commits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextFetch {
    pub(crate) path: String,
    /// Its old path when it has one, which must be as addressable as the
    /// new one, and its new path, which the read requests.
    pub(crate) paths: FetchPaths,
    pub(crate) new_path: String,
    pub(crate) head: String,
    pub(crate) base: String,
    pub(crate) credential_fingerprint: CredentialFingerprint,
}

/// A file of the cached detail, as `get_pull_request_file_text` asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextAnswer {
    /// The text a text read of this detail already read: no request.
    Ready(Arc<str>),
    /// A deleted file, which has no new version to read.
    Deleted,
    /// Not read yet: a text read fetches it.
    Fetch(TextFetch),
}

/// What a commits read needs, all from the cached detail
/// (`pull-request-viewer`: *Pull-Request Commit Reads*): the commits it was
/// asked at and, on BitBucket, the `links.commits` its payload named when
/// that may be followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommitsFetch {
    pub(crate) head: String,
    pub(crate) base: String,
    /// `None` on GitHub, and on BitBucket when the payload named no link a
    /// read may follow.
    pub(crate) link: Option<String>,
    pub(crate) credential_fingerprint: CredentialFingerprint,
}

/// A pull request's commits, as `get_pull_request_commits` asks for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CommitsAnswer {
    /// The commits a commits read of this detail already kept: no request.
    Ready(ReadCommits),
    /// Not read yet: a commits read fetches them.
    Fetch(CommitsFetch),
}

/// What one commits read is asked for, and so what asks share its flight:
/// the pull request and the head and base commits it is read at.
pub(crate) type CommitsReadKey = (PullRequestKey, String, String);

/// Why the cache has no file to give: nothing cached, a commit that differs
/// from the cached detail's, or a path that is none of its files. The view
/// reads the pull request again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileChanged;

/// A read's result, as it asks to be stored.
pub(crate) struct ReadDetail {
    pub(crate) key: PullRequestKey,
    pub(crate) detail: PullRequestDetail,
    pub(crate) files: Vec<CachedFile>,
    pub(crate) signature: RowSignature,
    /// The credential generation it started under.
    pub(crate) generation: u64,
    /// The stable fingerprint of the resolved credential it used.
    pub(crate) credential_fingerprint: CredentialFingerprint,
    /// When it was sent, if a manual refresh asked for it.
    pub(crate) manual_at: Option<u64>,
    /// Whether it reused the cached detail's files rather than list them.
    pub(crate) reused: bool,
    /// The merge base its reused files carried; `None` for a listed read.
    pub(crate) merge_base: Option<String>,
    /// The BitBucket links it was read by; `None` on GitHub.
    pub(crate) links: Option<ReadLinks>,
}

#[derive(Debug, Default)]
struct Cache {
    /// The least recently used first. A use moves an entry to the end, so
    /// the order is the order of use, however many uses one second holds.
    entries: Vec<(PullRequestKey, CachedDetail)>,
    github_generation: u64,
    bitbucket_generation: u64,
}

impl Cache {
    fn generation(&self, provider: PullRequestProvider) -> u64 {
        match provider {
            PullRequestProvider::Github => self.github_generation,
            PullRequestProvider::Bitbucket => self.bitbucket_generation,
        }
    }

    fn position(&self, key: &PullRequestKey) -> Option<usize> {
        self.entries.iter().position(|(cached, _)| cached == key)
    }

    /// The entry of `key`, without counting as a use of it.
    fn get(&self, key: &PullRequestKey) -> Option<&CachedDetail> {
        self.position(key).map(|at| &self.entries[at].1)
    }

    /// The entry of `key`, to change, without counting as a use of it.
    fn get_mut(&mut self, key: &PullRequestKey) -> Option<&mut CachedDetail> {
        let at = self.position(key)?;
        Some(&mut self.entries[at].1)
    }

    /// The entry of `key`, moved to the most recently used end.
    fn touch(&mut self, key: &PullRequestKey) -> Option<&mut CachedDetail> {
        let entry = self.entries.remove(self.position(key)?);
        self.entries.push(entry);
        self.entries.last_mut().map(|(_, entry)| entry)
    }

    /// Stores `entry` under `key` as the most recently used, replacing the
    /// one it had, or first dropping the least recently used entry when the
    /// cache is full and `key` is new to it.
    fn insert(&mut self, key: PullRequestKey, entry: CachedDetail) {
        match self.position(&key) {
            Some(at) => {
                self.entries.remove(at);
            }
            None if self.entries.len() >= CAPACITY => {
                self.entries.remove(0);
            }
            None => {}
        }
        self.entries.push((key, entry));
    }

    /// The entry of `key`, moved to the most recently used end, while its
    /// commits are still `head` and `base`.
    fn touch_at(
        &mut self,
        key: &PullRequestKey,
        head: &str,
        base: &str,
    ) -> Option<&mut CachedDetail> {
        self.touch(key)
            .filter(|entry| entry.detail.head_commit == head && entry.detail.base_commit == base)
    }

    /// The entry of `key` a read may keep what it found in: its provider
    /// still enabled, its credential generation still `generation`, and its
    /// commits still `head` and `base`.
    fn keepable(
        &mut self,
        key: &PullRequestKey,
        head: &str,
        base: &str,
        generation: u64,
        credential_fingerprint: CredentialFingerprint,
        enabled: impl Fn() -> bool,
    ) -> Option<&mut CachedDetail> {
        if !enabled() || self.generation(key.provider) != generation {
            return None;
        }
        let entry = self.touch_at(key, head, base)?;
        (entry.credential_fingerprint == credential_fingerprint).then_some(entry)
    }

    /// The bytes of file text every entry keeps.
    fn kept_text_bytes(&self) -> usize {
        self.entries
            .iter()
            .flat_map(|(_, entry)| &entry.files)
            .filter_map(|file| file.text.as_ref())
            .map(|text| text.len())
            .sum()
    }

    /// Drops kept file texts, the least recently used pull requests' first
    /// and each one's in file order, until `bytes` more fit within
    /// [`KEPT_TEXT_BYTES_LIMIT`]. A dropped text is read again when asked.
    fn make_room_for_text(&mut self, bytes: usize) {
        let mut over = (self.kept_text_bytes() + bytes).saturating_sub(KEPT_TEXT_BYTES_LIMIT);
        for file in self
            .entries
            .iter_mut()
            .flat_map(|(_, entry)| &mut entry.files)
        {
            if over == 0 {
                break;
            }
            if let Some(text) = file.text.take() {
                over = over.saturating_sub(text.len());
            }
        }
    }

    /// Advances `provider`'s credential generation and drops its entries.
    fn forget(&mut self, provider: PullRequestProvider) {
        match provider {
            PullRequestProvider::Github => self.github_generation += 1,
            PullRequestProvider::Bitbucket => self.bitbucket_generation += 1,
        }
        self.entries.retain(|(key, _)| key.provider != provider);
    }
}

/// The reads of one kind in flight, by what each was asked for, each with
/// the channel its outcome is published on.
type InFlight<K, T> = Arc<Mutex<HashMap<K, Arc<watch::Sender<Option<T>>>>>>;

/// The detail cache and the reads in flight. Cheap to clone; clones share
/// one state, as the snapshot handles do.
#[derive(Debug, Clone, Default)]
pub(crate) struct PullRequestDetails {
    cache: Arc<Mutex<Cache>>,
    in_flight: InFlight<PullRequestKey, PullRequestDetailOutcome>,
    /// The commits reads in flight (`pull-request-viewer`: *Pull-Request
    /// Commit Reads*).
    commit_reads: InFlight<CommitsReadKey, PullRequestCommitsOutcome>,
    /// The attributes reads in flight (`pull-request-viewer`: *Generated
    /// Files Are Skipped*), each answering whether it learnt attributes that
    /// could change the reader's progress.
    attribute_reads: InFlight<CommitsReadKey, bool>,
}

impl PullRequestDetails {
    fn lock(&self) -> MutexGuard<'_, Cache> {
        self.cache.lock().unwrap()
    }

    /// `provider`'s credential generation, which a read records when it
    /// starts.
    pub(crate) fn generation(&self, provider: PullRequestProvider) -> u64 {
        self.lock().generation(provider)
    }

    /// Drops `provider`'s cached details at once and advances its credential
    /// generation, as disabling it or saving its credential must.
    pub(crate) fn forget(&self, provider: PullRequestProvider) {
        self.lock().forget(provider);
    }

    /// Drops one pull request's cached detail, and only it: a completed
    /// review submission makes that detail stale without touching any other
    /// pull request's entry or its provider's credential generation. The
    /// ordinary read that follows repopulates it from the provider, never
    /// from an optimistic injection (`pull-request-actions`: *Interrupted
    /// Operations Reconcile Without Automatic Mutation*).
    pub(crate) fn invalidate(&self, key: &PullRequestKey) {
        let mut cache = self.lock();
        if let Some(at) = cache.position(key) {
            cache.entries.remove(at);
        }
    }

    /// The commit basis of the cached detail of `key`, when the cache still
    /// holds an entry read under `credential_fingerprint`'s credential —
    /// everything the authorisation gate records a created or recovered
    /// revision with and compares a draft's basis against. This asks for no
    /// use of the entry, so the order of use stays as it was; an entry of
    /// any other credential answers nothing. An entry only ever exists for
    /// its provider's current credential generation (a change drops its
    /// provider's entries wholesale), so the fingerprint is the whole
    /// currency check.
    pub(crate) fn authorised_commits(
        &self,
        key: &PullRequestKey,
        credential_fingerprint: CredentialFingerprint,
    ) -> Option<CommitBasis> {
        let cache = self.lock();
        let entry = cache.get(key)?;
        if entry.credential_fingerprint != credential_fingerprint {
            return None;
        }
        if entry.detail.head_commit.is_empty() || entry.detail.base_commit.is_empty() {
            return None;
        }
        Some(CommitBasis {
            head: entry.detail.head_commit.clone(),
            base: entry.detail.base_commit.clone(),
        })
    }

    /// The cached detail of `key` as it was read under
    /// `credential_fingerprint`'s credential, handed to `read` while this
    /// cache's lock is held, with its cached file content — the anchor facts a
    /// draft edit validates its items against, including withheld and fetched
    /// hunks. This asks for no use of the entry, so the order of
    /// use stays as it was; `None` when nothing is cached, or the entry
    /// belongs to another credential.
    pub(crate) fn with_fingerprinted_entry<R>(
        &self,
        key: &PullRequestKey,
        credential_fingerprint: CredentialFingerprint,
        read: impl FnOnce(&PullRequestDetail, &[CachedFile]) -> R,
    ) -> Option<R> {
        let cache = self.lock();
        let entry = cache.get(key)?;
        (entry.credential_fingerprint == credential_fingerprint)
            .then(|| read(&entry.detail, &entry.files))
    }

    /// The cached detail of `key`, marked no longer listed as `not_listed`
    /// says, whatever its age; `None` when nothing is cached.
    pub(crate) fn cached(
        &self,
        key: &PullRequestKey,
        not_listed: bool,
    ) -> Option<PullRequestDetail> {
        let mut detail = self.lock().touch(key)?.detail.clone();
        detail.no_longer_listed = not_listed;
        Some(detail)
    }

    /// The cached detail of `key`, when the freshness rule answers a read of
    /// it from the cache at `now`, through `row` as its snapshot lists it
    /// now; `None` when the read goes to the provider.
    pub(crate) fn fresh(
        &self,
        key: &PullRequestKey,
        row: &PullRequestSummary,
        manual: bool,
        now: u64,
    ) -> Option<PullRequestDetail> {
        let mut cache = self.lock();
        let answered = {
            let entry = cache.get(key)?;
            answer_from_cache(
                now.saturating_sub(entry.detail.read_at_unix),
                entry.signature == RowSignature::of(row),
                manual,
                entry.last_manual_read.map(|at| now.saturating_sub(at)),
            )
        };
        if !answered {
            return None;
        }
        cache.touch(key).map(|entry| entry.detail.clone())
    }

    /// The cached detail's files, for a read of `key` that started under
    /// `generation` and whose first reply reports `head`, `base` and, on
    /// BitBucket, `links` (`pull-request-viewer`: *Detail Re-reads Reuse
    /// Unchanged Files*). `None` unless an entry exists under that
    /// generation with those commits and links, and `None` for a reply that
    /// named no head or no base. Probing is no use of the entry: the order
    /// of use is left as it was.
    pub(crate) fn reusable(
        &self,
        key: &PullRequestKey,
        generation: u64,
        credential_fingerprint: CredentialFingerprint,
        head: &str,
        base: &str,
        links: Option<&ReadLinks>,
    ) -> Option<ReusedFiles> {
        if head.is_empty() || base.is_empty() {
            return None;
        }
        let cache = self.lock();
        if cache.generation(key.provider) != generation {
            return None;
        }
        let entry = cache.get(key)?;
        let same = entry.detail.head_commit == head
            && entry.detail.base_commit == base
            && entry.links.as_ref().map(ReadLinks::files) == links.map(ReadLinks::files)
            && entry.credential_fingerprint == credential_fingerprint;
        same.then(|| ReusedFiles {
            files: entry.detail.files.clone(),
            cached: entry.files.clone(),
            unlisted_files: entry.detail.unlisted_files,
            merge_base: entry.merge_base.clone(),
        })
    }

    /// Stores a read's detail, unless its provider is no longer enabled or
    /// its credential generation has moved on since the read started.
    /// Checked under the lock [`Self::forget`] takes, so a read in flight
    /// across a credential change is never stored. A manual refresh that sent
    /// it dates the manual bound; any other read keeps the bound it found.
    ///
    /// It merges against the entry it replaces, under the same lock
    /// (`pull-request-viewer`: *Detail Re-reads Reuse Unchanged Files*).
    /// While that entry has the read's head and base commits and was read
    /// under the same credential, its merge base and its kept commits are
    /// kept, and a read that reused the files takes that entry's files as
    /// they are now, so a file read or an image read kept since the reuse
    /// probe is not lost. Otherwise a reused read stores the files it probed,
    /// and a listed read stores its own with no merge base. Returns whether
    /// it was stored.
    pub(crate) fn store(&self, read: ReadDetail, enabled: impl Fn() -> bool) -> bool {
        let published_bodies = published_bodies(&read.detail);
        let mut cache = self.lock();
        if !enabled() || cache.generation(read.key.provider) != read.generation {
            return false;
        }
        // The live entry is replaced below, so what is kept of it is moved
        // out rather than cloned.
        let live = cache.get_mut(&read.key);
        let last_manual_read = read
            .manual_at
            .or_else(|| live.as_ref().and_then(|entry| entry.last_manual_read));
        let mut detail = read.detail;
        let mut files = read.files;
        let mut merge_base = read.merge_base;
        let mut commits = None;
        // The attributes are the head's alone, so a retarget keeps them; a
        // failure is forgotten, so this read allows one retry.
        let attributes = live
            .as_ref()
            .filter(|entry| {
                entry.detail.head_commit == detail.head_commit
                    && entry.credential_fingerprint == read.credential_fingerprint
            })
            .and_then(|entry| match &entry.attributes {
                Attributes::Read(attributes) => Some(Attributes::Read(attributes.clone())),
                Attributes::Unread | Attributes::Failed => None,
            })
            .unwrap_or_default();
        // Only an entry read under the same credential gives anything up: a
        // merge base or commits read under another are not this read's.
        let same_commits = live.filter(|entry| {
            entry.detail.head_commit == detail.head_commit
                && entry.detail.base_commit == detail.base_commit
                && entry.credential_fingerprint == read.credential_fingerprint
        });
        if let Some(live) = same_commits {
            merge_base = live.merge_base.take();
            commits = live.commits.take();
            if read.reused {
                detail.files = std::mem::take(&mut live.detail.files);
                detail.unlisted_files = live.detail.unlisted_files;
                files = std::mem::take(&mut live.files);
            }
        }
        let entry = CachedDetail {
            detail,
            files,
            signature: read.signature,
            last_manual_read,
            merge_base,
            links: read.links,
            commits,
            attributes,
            generated: None,
            credential_fingerprint: read.credential_fingerprint,
            published_bodies,
        };
        cache.insert(read.key, entry);
        true
    }

    /// Authorise one parsed source from the exact published body. `current`
    /// checks the preference, provider and listed row; expensive parsing and
    /// hashing never happen while the cache mutex is held.
    pub(crate) fn content_image(
        &self,
        key: &PullRequestKey,
        body_digest: &str,
        source: &str,
        current: &dyn Fn() -> bool,
    ) -> Option<ContentImageAuthority> {
        if !current() {
            return None;
        }
        let source = canonical_source(source)?;
        let (generation, body) = {
            let mut cache = self.lock();
            let generation = cache.generation(key.provider);
            let body = cache.touch(key)?.published_bodies.get(body_digest)?.clone();
            (generation, body)
        };
        if !image_sources(&body).contains(&source) {
            return None;
        }
        let authority = ContentImageAuthority {
            key: key.clone(),
            generation,
            body_digest: body_digest.to_owned(),
            source,
        };
        self.content_image_current(&authority, current)
            .then_some(authority)
    }

    /// Rechecked before every request/redirect and before returning bytes, so
    /// an edited comment is stale even when the commits did not change.
    pub(crate) fn content_image_current(
        &self,
        authority: &ContentImageAuthority,
        current: &dyn Fn() -> bool,
    ) -> bool {
        if !current() {
            return false;
        }
        let cache = self.lock();
        cache.generation(authority.key.provider) == authority.generation
            && cache
                .get(&authority.key)
                .is_some_and(|entry| entry.published_bodies.contains_key(&authority.body_digest))
    }

    /// One file of the cached detail of `key`, as a withheld file's load asks
    /// for it (`pull-request-viewer`: *Detail Reads Are Scoped to the
    /// Snapshot*). `path` names it as the view keys it, and `head` and `base`
    /// are the commits the view rendered.
    ///
    /// [`FileChanged`] with nothing cached, when either commit differs from
    /// the cached detail's, as a push or a retarget read since makes them,
    /// and when no file has that path. A file the budgets withheld comes with
    /// its hunks, or too large past the per-file ceiling of `diff-view`'s
    /// *Line and Byte Budgets With On-Request Loading*, with no request. A
    /// file sent without its patch comes as a file read left it, or as what a
    /// file read needs while none has. Any other file comes as the detail
    /// carries it.
    pub(crate) fn file(
        &self,
        key: &PullRequestKey,
        path: &str,
        head: &str,
        base: &str,
    ) -> Result<FileAnswer, FileChanged> {
        let mut cache = self.lock();
        let entry = cache.touch_at(key, head, base).ok_or(FileChanged)?;
        let (file, cached) = entry
            .detail
            .files
            .iter()
            .zip(&entry.files)
            .find(|(file, _)| file_path(file) == Some(path))
            .ok_or(FileChanged)?;
        let patch_bytes = cached.patch.map_or(0, |patch| patch.len);
        let content = match (&cached.withheld, &cached.fetch, &cached.fetched) {
            (Some(_), _, _) if patch_bytes > REQUESTED_FILE_BYTES_LIMIT => DiffContent::TooLarge,
            (Some(hunks), _, _) => DiffContent::Hunks {
                hunks: hunks.clone(),
            },
            (None, Some(_), Some(fetched)) => fetched.clone(),
            (None, Some(paths), None) => {
                return Ok(FileAnswer::Fetch(FileFetch {
                    file: file.clone(),
                    paths: paths.clone(),
                    head: head.to_string(),
                    base: base.to_string(),
                    merge_base: entry.merge_base.clone(),
                    credential_fingerprint: entry.credential_fingerprint,
                }));
            }
            (None, None, _) => file.content.clone(),
        };
        Ok(FileAnswer::Ready(DiffFile {
            content,
            ..file.clone()
        }))
    }

    /// Keeps what a file read found for the file at `path`, its hunks' body
    /// digests among it, and the merge base it read by, unless the provider
    /// is no longer enabled, its
    /// credential generation has moved on since the file read started, or
    /// the cached detail is no longer the one the file read was asked of
    /// (its commits differ, or it is gone). Checked under the lock
    /// [`Self::forget`] takes, as [`Self::store`] checks a detail. Returns
    /// whether it was kept.
    pub(crate) fn keep_fetched(
        &self,
        key: &PullRequestKey,
        fetch: &FileFetch,
        merge_base: &str,
        fetched: Fetched,
        generation: u64,
        enabled: impl Fn() -> bool,
    ) -> bool {
        let mut cache = self.lock();
        let Some(entry) = cache.keepable(
            key,
            &fetch.head,
            &fetch.base,
            generation,
            fetch.credential_fingerprint,
            enabled,
        ) else {
            return false;
        };
        let path = file_path(&fetch.file);
        let Some(cached) = entry
            .detail
            .files
            .iter()
            .zip(entry.files.iter_mut())
            .find(|(file, _)| file_path(file) == path)
            .map(|(_, cached)| cached)
        else {
            return false;
        };
        cached.fetched = Some(fetched.content);
        cached.hunks = fetched.hunks;
        entry.merge_base = Some(merge_base.to_string());
        true
    }

    /// What an image read of the file at `path` needs, from the cached detail
    /// of `key` (`pull-request-viewer`: *Pull-Request Image Reads*). `head`
    /// and `base` are the commits the view rendered. [`FileChanged`] exactly
    /// when [`Self::file`] answers it: nothing cached, either commit differs
    /// from the cached detail's, or no file has that path.
    pub(crate) fn image_fetch(
        &self,
        key: &PullRequestKey,
        path: &str,
        head: &str,
        base: &str,
    ) -> Result<ImageFetch, FileChanged> {
        let mut cache = self.lock();
        let entry = cache.touch_at(key, head, base).ok_or(FileChanged)?;
        let file = entry
            .detail
            .files
            .iter()
            .find(|file| file_path(file) == Some(path))
            .ok_or(FileChanged)?;
        Ok(ImageFetch {
            paths: FetchPaths {
                old: file.old_path.clone(),
                new: file.new_path.clone(),
            },
            head: head.to_string(),
            base: base.to_string(),
            merge_base: entry.merge_base.clone(),
            credential_fingerprint: entry.credential_fingerprint,
        })
    }

    /// Keeps the merge base an image read read by, on the terms
    /// [`Self::keep_fetched`] keeps a file read's: unless the provider is no
    /// longer enabled, its credential generation has moved on since the read
    /// started, or the cached detail is no longer the one the read was asked
    /// of. Returns whether it was kept.
    pub(crate) fn keep_merge_base(
        &self,
        key: &PullRequestKey,
        fetch: &ImageFetch,
        merge_base: &str,
        generation: u64,
        enabled: impl Fn() -> bool,
    ) -> bool {
        let mut cache = self.lock();
        let Some(entry) = cache.keepable(
            key,
            &fetch.head,
            &fetch.base,
            generation,
            fetch.credential_fingerprint,
            enabled,
        ) else {
            return false;
        };
        entry.merge_base = Some(merge_base.to_string());
        true
    }

    /// What a file text read of the file at `path` needs, from the cached
    /// detail of `key` (`pull-request-viewer`: *Pull-Request File Text
    /// Reads*), or the lines one has already kept. `head` and `base` are the
    /// commits the view rendered. [`FileChanged`] exactly when [`Self::file`]
    /// answers it: nothing cached, either commit differs from the cached
    /// detail's, or no file has that path.
    pub(crate) fn text(
        &self,
        key: &PullRequestKey,
        path: &str,
        head: &str,
        base: &str,
    ) -> Result<TextAnswer, FileChanged> {
        let mut cache = self.lock();
        let entry = cache.touch_at(key, head, base).ok_or(FileChanged)?;
        let (file, cached) = entry
            .detail
            .files
            .iter()
            .zip(&entry.files)
            .find(|(file, _)| file_path(file) == Some(path))
            .ok_or(FileChanged)?;
        if let Some(text) = &cached.text {
            return Ok(TextAnswer::Ready(text.clone()));
        }
        let Some(new_path) = file.new_path.clone() else {
            return Ok(TextAnswer::Deleted);
        };
        Ok(TextAnswer::Fetch(TextFetch {
            path: path.to_string(),
            paths: FetchPaths {
                old: file.old_path.clone(),
                new: Some(new_path.clone()),
            },
            new_path,
            head: head.to_string(),
            base: base.to_string(),
            credential_fingerprint: entry.credential_fingerprint,
        }))
    }

    /// Keeps the text a file text read read for the file `fetch` names, on
    /// the terms [`Self::keep_fetched`] keeps a file read's: unless the
    /// provider is no longer enabled, its credential generation has moved on
    /// since the read started, or the cached detail is no longer the one the
    /// read was asked of. A re-read reporting other commits drops it with the
    /// rest of the entry, and the texts every entry keeps stay within
    /// [`KEPT_TEXT_BYTES_LIMIT`], older ones dropped first to make room.
    /// Returns whether it was kept.
    pub(crate) fn keep_text(
        &self,
        key: &PullRequestKey,
        fetch: &TextFetch,
        text: Arc<str>,
        generation: u64,
        enabled: impl Fn() -> bool,
    ) -> bool {
        let mut cache = self.lock();
        let Some(entry) = cache.keepable(
            key,
            &fetch.head,
            &fetch.base,
            generation,
            fetch.credential_fingerprint,
            enabled,
        ) else {
            return false;
        };
        let Some(index) = entry
            .detail
            .files
            .iter()
            .position(|file| file_path(file) == Some(fetch.path.as_str()))
        else {
            return false;
        };
        // Kept again, it replaces what it kept before.
        entry.files[index].text = None;
        cache.make_room_for_text(text.len());
        // `keepable` made the entry the most recently used: the last.
        let last = cache.entries.len() - 1;
        cache.entries[last].1.files[index].text = Some(text);
        true
    }

    /// The commits of the cached detail of `key`, as a commits read asks for
    /// them (`pull-request-viewer`: *Pull-Request Commit Reads*): the ones a
    /// commits read of this detail kept, or what one needs. `head` and `base`
    /// are the commits the view rendered. [`FileChanged`] with nothing cached,
    /// and when either commit differs from the cached detail's.
    pub(crate) fn commits(
        &self,
        key: &PullRequestKey,
        head: &str,
        base: &str,
    ) -> Result<CommitsAnswer, FileChanged> {
        let mut cache = self.lock();
        let entry = cache.touch_at(key, head, base).ok_or(FileChanged)?;
        if let Some(commits) = &entry.commits {
            return Ok(CommitsAnswer::Ready(commits.clone()));
        }
        Ok(CommitsAnswer::Fetch(CommitsFetch {
            head: head.to_string(),
            base: base.to_string(),
            link: entry.links.as_ref().and_then(|links| links.commits.clone()),
            credential_fingerprint: entry.credential_fingerprint,
        }))
    }

    /// Keeps the commits a commits read found, on the terms
    /// [`Self::keep_fetched`] keeps a file read's: unless the provider is no
    /// longer enabled, its credential generation has moved on since the read
    /// started, or the cached detail is no longer the one the read was asked
    /// of. Returns whether they were kept.
    pub(crate) fn keep_commits(
        &self,
        key: &PullRequestKey,
        fetch: &CommitsFetch,
        commits: ReadCommits,
        generation: u64,
        enabled: impl Fn() -> bool,
    ) -> bool {
        let mut cache = self.lock();
        let Some(entry) = cache.keepable(
            key,
            &fetch.head,
            &fetch.base,
            generation,
            fetch.credential_fingerprint,
            enabled,
        ) else {
            return false;
        };
        entry.commits = Some(commits);
        true
    }

    /// Runs `read` on the cached detail of `key` and its files' cached parts,
    /// in the detail's file order: the review keys are computed from these
    /// (`pull-request-viewer`: *Review Progress*). `None` when nothing is
    /// cached.
    pub(crate) fn with_entry<R>(
        &self,
        key: &PullRequestKey,
        read: impl FnOnce(&PullRequestDetail, &[CachedFile]) -> R,
    ) -> Option<R> {
        let mut cache = self.lock();
        let entry = cache.touch(key)?;
        Some(read(&entry.detail, &entry.files))
    }

    /// What the generated paths of `key`'s cached detail take, and the
    /// commits and credential they are of (`pull-request-viewer`: *Generated
    /// Files Are Skipped*): the matched paths once kept, else the attributes
    /// or the diff's text with the paths to match, outside the lock. `None`
    /// when nothing is cached.
    pub(crate) fn generated_step(
        &self,
        key: &PullRequestKey,
    ) -> Option<(GeneratedStep, AttributesFetch)> {
        let mut cache = self.lock();
        let entry = cache.touch(key)?;
        let at = AttributesFetch {
            head: entry.detail.head_commit.clone(),
            base: entry.detail.base_commit.clone(),
            credential_fingerprint: entry.credential_fingerprint,
        };
        let paths = || {
            entry
                .detail
                .files
                .iter()
                .filter_map(file_path)
                .map(str::to_string)
                .collect()
        };
        let step = match (&entry.attributes, &entry.generated) {
            (_, Some(generated)) => GeneratedStep::Known(generated.clone()),
            (Attributes::Read(attributes), None) => GeneratedStep::Match {
                attributes: attributes.clone(),
                paths: paths(),
            },
            (Attributes::Unread, None) => match attributes_in_diff(entry) {
                Some(text) => GeneratedStep::Parse {
                    text,
                    paths: paths(),
                },
                None => GeneratedStep::Unknown { read: true },
            },
            (Attributes::Failed, None) => GeneratedStep::Unknown { read: false },
        };
        Some((step, at))
    }

    /// Keeps `generated`, the paths matched against `attributes`, while the
    /// cached detail is still the one `at` names and still holds those
    /// attributes.
    pub(crate) fn keep_generated(
        &self,
        key: &PullRequestKey,
        at: &AttributesFetch,
        attributes: &Arc<GitAttributes>,
        generated: Arc<BTreeSet<String>>,
    ) {
        let mut cache = self.lock();
        if let Some(entry) = cache.get_mut(key).filter(|entry| at.names(entry)) {
            if matches!(&entry.attributes, Attributes::Read(held) if Arc::ptr_eq(held, attributes))
            {
                entry.generated = Some(generated);
            }
        }
    }

    /// Keeps `attributes`, parsed from the cached detail's own diff, and
    /// `generated`, the paths they mark, while that detail is still the one
    /// `at` names and still has not learnt its attributes.
    pub(crate) fn keep_learnt(
        &self,
        key: &PullRequestKey,
        at: &AttributesFetch,
        attributes: GitAttributes,
        generated: Arc<BTreeSet<String>>,
    ) {
        let mut cache = self.lock();
        if let Some(entry) = cache.get_mut(key).filter(|entry| at.names(entry)) {
            if matches!(entry.attributes, Attributes::Unread) {
                entry.attributes = Attributes::Read(Arc::new(attributes));
                entry.generated = Some(generated);
            }
        }
    }

    /// Whether the cached detail of `key` is still the one `fetch` was taken
    /// from and still has not learnt its attributes: an attributes read
    /// asks just before it sends, so one that starts after another has
    /// landed sends nothing.
    pub(crate) fn attributes_unread(&self, key: &PullRequestKey, fetch: &AttributesFetch) -> bool {
        self.lock().get(key).is_some_and(|entry| {
            fetch.names(entry) && matches!(entry.attributes, Attributes::Unread)
        })
    }

    /// Keeps what an attributes read learnt, `None` for a read that failed,
    /// on the terms [`Self::keep_commits`] keeps a commits read's. Returns
    /// whether attributes that could mark a file generated were kept, which
    /// is when the reader's progress may have changed.
    pub(crate) fn keep_attributes(
        &self,
        key: &PullRequestKey,
        fetch: &AttributesFetch,
        attributes: Option<GitAttributes>,
        generation: u64,
        enabled: impl Fn() -> bool,
    ) -> bool {
        let mut cache = self.lock();
        let Some(entry) = cache.keepable(
            key,
            &fetch.head,
            &fetch.base,
            generation,
            fetch.credential_fingerprint,
            enabled,
        ) else {
            return false;
        };
        let Some(attributes) = attributes else {
            entry.attributes = Attributes::Failed;
            return false;
        };
        let changes = !attributes.is_empty();
        entry.attributes = Attributes::Read(Arc::new(attributes));
        entry.generated = None;
        changes
    }

    /// The outcome of the attributes read of `key` already in flight, or of
    /// `read`, started now, as [`Self::read_commits_once`] shares a commits
    /// read: at most one per pull request and commits at a time. A read that
    /// panicked answers that nothing was learnt.
    pub(crate) async fn read_attributes_once(
        &self,
        key: CommitsReadKey,
        read: impl FnOnce() -> bool + Send + 'static,
    ) -> bool {
        once(&self.attribute_reads, key, read, false).await
    }

    /// The outcome of the read of `key` already in flight, or of `read`,
    /// started now. `read` runs on the blocking pool, never on the calling
    /// thread, and runs to its end even when no caller is left to hear it,
    /// so it stores what it read. Every caller asking for `key` meanwhile
    /// receives the same outcome.
    pub(crate) async fn read_once(
        &self,
        key: PullRequestKey,
        read: impl FnOnce() -> PullRequestDetailOutcome + Send + 'static,
    ) -> PullRequestDetailOutcome {
        once(
            &self.in_flight,
            key,
            read,
            PullRequestDetailOutcome::Transient,
        )
        .await
    }

    /// The outcome of the commits read of `key` already in flight, or of
    /// `read`, started now, as [`Self::read_once`] shares a detail read: at
    /// most one per pull request and commits at a time.
    ///
    /// The key names no credential generation. An ask made just after a
    /// credential change can therefore join a read begun under the old one;
    /// that read keeps nothing (`keep_commits` checks the generation) and
    /// answers transient, and the next ask reads afresh. That one transient
    /// answer is accepted rather than widening the key.
    pub(crate) async fn read_commits_once(
        &self,
        key: CommitsReadKey,
        read: impl FnOnce() -> PullRequestCommitsOutcome + Send + 'static,
    ) -> PullRequestCommitsOutcome {
        let panicked = PullRequestCommitsOutcome::Failed {
            reason: crate::pull_request_detail::FileReadFailure::Transient,
            until_unix: None,
        };
        once(&self.commit_reads, key, read, panicked).await
    }

    /// How many callers are waiting on the read of `key` in flight.
    #[cfg(test)]
    pub(crate) fn waiting(&self, key: &PullRequestKey) -> usize {
        waiting_on(&self.in_flight, key)
    }

    /// How many callers are waiting on the commits read of `key` in flight.
    #[cfg(test)]
    pub(crate) fn waiting_for_commits(&self, key: &CommitsReadKey) -> usize {
        waiting_on(&self.commit_reads, key)
    }
}

#[cfg(test)]
fn waiting_on<K: Hash + Eq, T>(in_flight: &InFlight<K, T>, key: &K) -> usize {
    in_flight
        .lock()
        .unwrap()
        .get(key)
        .map_or(0, |flight| flight.receiver_count())
}

/// The outcome of the read of `key` already in `in_flight`, or of `read`,
/// started now on the blocking pool and run to its end even when no caller is
/// left to hear it. Every caller asking for `key` meanwhile receives the same
/// outcome, and `panicked` is answered when the read ended without one.
async fn once<K, T>(
    in_flight: &InFlight<K, T>,
    key: K,
    read: impl FnOnce() -> T + Send + 'static,
    panicked: T,
) -> T
where
    K: Hash + Eq + Clone + Send + 'static,
    T: Clone + Send + Sync + 'static,
{
    let (mut outcome, started) = {
        let mut flights = in_flight.lock().unwrap();
        match flights.get(&key) {
            Some(flight) => (flight.subscribe(), None),
            None => {
                let (sender, receiver) = watch::channel(None);
                let sender = Arc::new(sender);
                flights.insert(key.clone(), sender.clone());
                let flight = Flight {
                    in_flight: in_flight.clone(),
                    key,
                    sender,
                };
                (receiver, Some(flight))
            }
        }
    };
    // Spawned with the lock released: a runtime shutting down drops the task
    // at once, and its flight's leaving takes the same lock.
    if let Some(flight) = started {
        tokio::task::spawn_blocking(move || flight.land(read()));
    }
    outcome
        .wait_for(Option::is_some)
        .await
        .ok()
        .and_then(|answer| answer.as_ref().cloned())
        // The read ended without an outcome: it panicked.
        .unwrap_or(panicked)
}

/// A read in flight. It publishes its outcome to every caller waiting on it,
/// and leaves the reads in flight however it ends, so the next ask starts a
/// read of its own.
struct Flight<K: Hash + Eq, T> {
    in_flight: InFlight<K, T>,
    key: K,
    sender: Arc<watch::Sender<Option<T>>>,
}

impl<K: Hash + Eq, T> Flight<K, T> {
    /// Leaves the reads in flight, unless a later read of the same pull
    /// request has already taken its place there.
    fn leave(&self) {
        let mut in_flight = self.in_flight.lock().unwrap();
        if in_flight
            .get(&self.key)
            .is_some_and(|sender| Arc::ptr_eq(sender, &self.sender))
        {
            in_flight.remove(&self.key);
        }
    }

    /// Publishes the read's outcome. It leaves first: a caller asking from
    /// then on finds the cache this read has just filled, or starts a read of
    /// its own, and never joins one that has ended.
    fn land(self, outcome: T) {
        self.leave();
        self.sender.send_replace(Some(outcome));
    }
}

impl<K: Hash + Eq, T> Drop for Flight<K, T> {
    /// A read that panicked never lands; it leaves all the same, and its
    /// waiters, their channel closed, answer transient.
    fn drop(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pull_request_detail::{PatchDigest, PullRequestReference};
    use openspec_core::{FileStatus, Hunk, Line, LineKind};

    const NOW: u64 = 1_800_000_000;

    fn key(provider: PullRequestProvider, number: u64) -> PullRequestKey {
        PullRequestKey {
            provider,
            owner: "acme".to_string(),
            repo: "api".to_string(),
            number,
        }
    }

    fn github(number: u64) -> PullRequestKey {
        key(PullRequestProvider::Github, number)
    }

    fn row(number: u64) -> PullRequestSummary {
        PullRequestSummary {
            id: number,
            title: format!("PR {number}"),
            repo_full_name: "acme/api".to_string(),
            source_branch: "feature".to_string(),
            destination_branch: "main".to_string(),
            url: format!("https://github.com/acme/api/pull/{number}"),
            draft: false,
            updated_at_unix: 1_700_000_000,
            review: None,
            open_tasks: 0,
            author: None,
            checks: Some(ChecksState::Pending),
            conflicting: false,
            unresolved_threads: 1,
            source_repo_full_name: "acme/api".to_string(),
            head_commit: None,
            commits: None,
            comments: None,
        }
    }

    fn hunk(text: &str) -> Hunk {
        Hunk {
            old_start: 1,
            old_lines: 0,
            new_start: 1,
            new_lines: 1,
            section: None,
            lines: vec![Line {
                kind: LineKind::Added,
                old_no: None,
                new_no: Some(1),
                text: text.to_string(),
                no_newline: false,
            }],
        }
    }

    fn file(path: &str, content: DiffContent) -> DiffFile {
        DiffFile {
            old_path: Some(path.to_string()),
            new_path: Some(path.to_string()),
            old_mode: None,
            new_mode: None,
            status: FileStatus::Modified,
            additions: Some(1),
            deletions: Some(0),
            content,
        }
    }

    fn detail(key: &PullRequestKey, read_at: u64) -> PullRequestDetail {
        PullRequestDetail {
            reference: PullRequestReference {
                provider: key.provider,
                owner: key.owner.clone(),
                repo: key.repo.clone(),
                number: key.number,
            },
            row: row(key.number),
            head_branch: "feature".to_string(),
            base_branch: "main".to_string(),
            head_commit: "head".to_string(),
            base_commit: "base".to_string(),
            author: None,
            description: String::new(),
            conversation: Vec::new(),
            checks: Vec::new(),
            threads: Vec::new(),
            files: Vec::new(),
            unlisted_files: 0,
            read_at_unix: read_at,
            no_longer_listed: false,
            state: crate::pull_request_detail::PullRequestState::Open,
            reviewers: Vec::new(),
            awaited_reviewers: Vec::new(),
            awaited_teams: 0,
            omitted_comments: 0,
            omitted_threads: 0,
            provider_viewed: Vec::new(),
        }
    }

    fn read(key: &PullRequestKey, read_at: u64) -> ReadDetail {
        ReadDetail {
            key: key.clone(),
            detail: detail(key, read_at),
            files: Vec::new(),
            signature: RowSignature::of(&row(key.number)),
            generation: 0,
            credential_fingerprint: fixture_fingerprint(),
            manual_at: None,
            reused: false,
            merge_base: None,
            links: None,
        }
    }

    /// The fingerprint every fixture carries, so reuse and keep checks match.
    fn fixture_fingerprint() -> CredentialFingerprint {
        crate::credential_store::test_fingerprint("fixture")
    }

    /// A cache holding `read`, stored as a read with nothing in its way.
    fn holding(reads: impl IntoIterator<Item = ReadDetail>) -> PullRequestDetails {
        let details = PullRequestDetails::default();
        for read in reads {
            assert!(details.store(read, || true));
        }
        details
    }

    #[test]
    fn content_image_authority_requires_the_current_body_and_parsed_source() {
        use crate::pull_request_content_images::body_digest;
        let pr = github(42);
        let body = "![screen](https://images.example/a.png?sig=secret#preview)";
        let mut read = read(&pr, NOW);
        read.detail.description = body.to_owned();
        let details = holding([read]);
        let digest = body_digest(body);
        let source = "https://images.example/a.png?sig=secret";
        let authority = details
            .content_image(&pr, &digest, source, &|| true)
            .unwrap();
        assert_eq!(authority.source.as_str(), source);
        assert!(details.content_image_current(&authority, &|| true));
        assert!(!details.content_image_current(&authority, &|| false));
        assert!(details
            .content_image(&pr, &digest, source, &|| false)
            .is_none());
        assert!(details
            .content_image(&pr, &body_digest("other"), source, &|| true)
            .is_none());
        assert!(details
            .content_image(&github(43), &digest, source, &|| true)
            .is_none());
        assert!(details
            .content_image(&pr, &digest, "https://images.example/other", &|| true)
            .is_none());
        let checks = std::cell::Cell::new(0);
        assert!(details
            .content_image(&pr, &digest, source, &|| {
                checks.set(checks.get() + 1);
                checks.get() == 1
            })
            .is_none());
        assert_eq!(checks.get(), 2, "authority is checked again after parsing");
    }

    #[test]
    fn content_image_text_code_and_html_do_not_authorise_a_url() {
        use crate::pull_request_content_images::body_digest;
        let pr = github(42);
        let source = "https://images.example/a.png";
        for body in [
            format!("Only text: {source}"),
            format!("[ordinary]({source})"),
            format!("`![code]({source})`"),
            format!("<!-- ![comment]({source}) -->"),
            format!("<img src=\"{source}\">"),
        ] {
            let mut read = read(&pr, NOW);
            read.detail.description = body.clone();
            let details = holding([read]);
            assert!(details
                .content_image(&pr, &body_digest(&body), source, &|| true)
                .is_none());
        }
    }

    #[test]
    fn content_image_edited_body_invalidates_without_a_commit_change() {
        use crate::pull_request_content_images::body_digest;
        let pr = github(42);
        let body = "![screen](https://images.example/a.png)";
        let mut original = read(&pr, NOW);
        original.detail.description = body.into();
        let details = holding([original]);
        let authority = details
            .content_image(
                &pr,
                &body_digest(body),
                "https://images.example/a.png",
                &|| true,
            )
            .unwrap();
        let mut unchanged = read(&pr, NOW + 1);
        unchanged.detail.description = body.into();
        assert!(details.store(unchanged, || true));
        assert!(details.content_image_current(&authority, &|| true));
        assert!(details.store(read(&pr, NOW + 2), || true));
        assert!(!details.content_image_current(&authority, &|| true));
    }

    #[test]
    fn content_image_provider_generation_and_eviction_revoke_authority() {
        use crate::pull_request_content_images::body_digest;
        let pr = github(42);
        let body = "![screen](https://images.example/a.png)";
        let mut original = read(&pr, NOW);
        original.detail.description = body.into();
        let details = holding([original]);
        let authority = details
            .content_image(
                &pr,
                &body_digest(body),
                "https://images.example/a.png",
                &|| true,
            )
            .unwrap();
        details.forget(PullRequestProvider::Bitbucket);
        assert!(details.content_image_current(&authority, &|| true));
        details.forget(PullRequestProvider::Github);
        assert!(!details.content_image_current(&authority, &|| true));
        let mut replacement = read(&pr, NOW + 1);
        replacement.generation = details.generation(pr.provider);
        replacement.detail.description = body.into();
        assert!(details.store(replacement, || true));
        assert!(!details.content_image_current(&authority, &|| true));
        let current = details
            .content_image(
                &pr,
                &body_digest(body),
                "https://images.example/a.png",
                &|| true,
            )
            .unwrap();
        details.invalidate(&pr);
        assert!(!details.content_image_current(&current, &|| true));
    }

    #[test]
    fn content_image_only_published_non_deleted_comment_bodies_are_indexed() {
        use crate::pull_request_content_images::body_digest;
        use crate::pull_request_detail::{
            ConversationEntry, DiffSide, PullRequestComment, ReviewThread,
        };
        let comment = |body: &str, deleted| PullRequestComment {
            id: body.to_owned(),
            author: None,
            body: body.to_owned(),
            posted_at_unix: NOW,
            url: None,
            minimized_reason: None,
            deleted,
            viewer_can_edit: false,
            viewer_can_delete: false,
            author_ids: Vec::new(),
        };
        let pr = github(42);
        let source = "https://images.example/a.png";
        let general = format!("general ![screen]({source})");
        let inline = format!("inline ![screen]({source})");
        let deleted = format!("deleted ![screen]({source})");
        let mut original = read(&pr, NOW);
        original.detail.conversation = vec![
            ConversationEntry {
                review: None,
                comment: comment(&general, false),
                resolved: None,
            },
            ConversationEntry {
                review: None,
                comment: comment(&deleted, true),
                resolved: None,
            },
        ];
        original.detail.threads = vec![ReviewThread {
            id: "thread".into(),
            path: "a.rs".into(),
            side: DiffSide::New,
            line: Some(1),
            start_side: None,
            start_line: None,
            original_line: None,
            original_start_line: None,
            resolved: false,
            outdated: false,
            replyable: true,
            comments: vec![comment(&inline, false)],
        }];
        let details = holding([original]);
        for body in [&general, &inline] {
            assert!(details
                .content_image(&pr, &body_digest(body), source, &|| true)
                .is_some());
        }
        assert!(details
            .content_image(&pr, &body_digest(&deleted), source, &|| true)
            .is_none());
        assert!(details
            .content_image(&pr, &body_digest("unsaved draft"), source, &|| true)
            .is_none());
    }

    fn is_cached(details: &PullRequestDetails, key: &PullRequestKey) -> bool {
        details.cached(key, false).is_some()
    }

    // ------------------------------------------------------------ file reads

    /// A cache holding `acme/api#42`, whose `page.tsx` GitHub sent without its
    /// patch, and what a file read of it needs.
    fn with_a_patchless_page() -> (PullRequestDetails, PullRequestKey, FileFetch) {
        let pr = github(42);
        let details = holding([ReadDetail {
            detail: PullRequestDetail {
                files: vec![file("page.tsx", DiffContent::Withheld)],
                ..detail(&pr, NOW)
            },
            files: vec![CachedFile {
                fetch: Some(FetchPaths {
                    old: Some("page.tsx".to_string()),
                    new: Some("page.tsx".to_string()),
                }),
                ..Default::default()
            }],
            ..read(&pr, NOW)
        }]);
        let Ok(FileAnswer::Fetch(fetch)) = details.file(&pr, "page.tsx", "head", "base") else {
            panic!("a patchless file asks to be fetched");
        };
        assert_eq!(fetch.merge_base, None);
        (details, pr, fetch)
    }

    fn loaded() -> Fetched {
        Fetched {
            content: DiffContent::Hunks {
                hunks: vec![hunk("page")],
            },
            hunks: Some(vec![[9; 32]]),
        }
    }

    /// The hunk digests the cache keeps for the patchless page.
    fn page_hunks(details: &PullRequestDetails, pr: &PullRequestKey) -> Option<Vec<[u8; 32]>> {
        details
            .with_entry(pr, |_, files| files[0].hunks.clone())
            .expect("the detail is cached")
    }

    /// `pull-request-viewer`: *A file read is read once and kept*: what a file
    /// read found, its hunks' digests and its merge base are kept, and the
    /// next ask is served. The page's hunks are known only from then on
    /// (*A loaded file's hunks become known*).
    #[test]
    fn a_file_read_keeps_its_content_and_merge_base() {
        let (details, pr, fetch) = with_a_patchless_page();
        assert_eq!(page_hunks(&details, &pr), None);
        assert!(details.keep_fetched(&pr, &fetch, "merge", loaded(), 0, || true));
        let Ok(FileAnswer::Ready(served)) = details.file(&pr, "page.tsx", "head", "base") else {
            panic!("served from the cache");
        };
        assert_eq!(served.content, loaded().content);
        assert_eq!(page_hunks(&details, &pr), Some(vec![[9; 32]]));
        let entry = details.lock();
        assert_eq!(entry.get(&pr).unwrap().merge_base.as_deref(), Some("merge"));
    }

    /// *Credential changes*, for a file read: kept only while the provider is
    /// enabled under the generation the file read started with, each on its
    /// own, and only into the detail it was asked of, each commit on its own.
    #[test]
    fn a_file_read_is_kept_only_under_its_generation_and_commits() {
        let (details, pr, fetch) = with_a_patchless_page();
        assert!(!details.keep_fetched(&pr, &fetch, "merge", loaded(), 0, || false));
        assert!(!details.keep_fetched(&pr, &fetch, "merge", loaded(), 1, || true));
        let other_base = FileFetch {
            base: "rebased".to_string(),
            ..fetch.clone()
        };
        assert!(!details.keep_fetched(&pr, &other_base, "merge", loaded(), 0, || true));
        let other_head = FileFetch {
            head: "pushed".to_string(),
            ..fetch.clone()
        };
        assert!(!details.keep_fetched(&pr, &other_head, "merge", loaded(), 0, || true));
        assert!(
            matches!(
                details.file(&pr, "page.tsx", "head", "base"),
                Ok(FileAnswer::Fetch(_))
            ),
            "nothing was kept"
        );
        assert_eq!(page_hunks(&details, &pr), None, "no digests were kept");
        assert!(!details.keep_fetched(&github(7), &fetch, "merge", loaded(), 0, || true));
    }

    /// A file read of a file the cached detail no longer lists is not
    /// kept: neither its content, its digests nor its merge base.
    #[test]
    fn a_file_read_of_a_file_the_detail_does_not_list_is_not_kept() {
        let (details, pr, fetch) = with_a_patchless_page();
        let unlisted = FileFetch {
            file: file("gone.tsx", DiffContent::Withheld),
            ..fetch
        };
        assert!(!details.keep_fetched(&pr, &unlisted, "merge", loaded(), 0, || true));
        assert!(
            matches!(
                details.file(&pr, "page.tsx", "head", "base"),
                Ok(FileAnswer::Fetch(_))
            ),
            "nothing was kept for the listed file"
        );
        assert_eq!(page_hunks(&details, &pr), None);
        assert_eq!(details.lock().get(&pr).unwrap().merge_base, None);
    }

    /// Invalidating drops one pull request's entry and only it: another's
    /// stays, and a key the cache does not hold drops nothing.
    #[test]
    fn invalidating_drops_only_the_named_entry() {
        let details = holding([read(&github(1), NOW), read(&github(2), NOW)]);
        details.invalidate(&github(9));
        assert!(is_cached(&details, &github(1)) && is_cached(&details, &github(2)));
        details.invalidate(&github(1));
        assert!(!is_cached(&details, &github(1)));
        assert!(is_cached(&details, &github(2)));
    }

    // ------------------------------------------------------------ re-reads

    fn links(diff: &str) -> ReadLinks {
        ReadLinks {
            diff: diff.to_string(),
            diffstat: "diffstat".to_string(),
            commits: Some("commits".to_string()),
        }
    }

    /// A cache holding the patchless page of `acme/api#42`, read by `links`,
    /// with a file read of it kept: its content, its hunk keys and the merge
    /// base.
    fn with_a_loaded_page(links: Option<ReadLinks>) -> (PullRequestDetails, PullRequestKey) {
        let (details, pr, fetch) = with_a_patchless_page();
        if links.is_some() {
            let stored = details.with_entry(&pr, |detail, files| ReadDetail {
                detail: detail.clone(),
                files: files.to_vec(),
                links: links.clone(),
                ..read(&pr, NOW)
            });
            assert!(details.store(stored.unwrap(), || true));
        }
        assert!(details.keep_fetched(&pr, &fetch, "merge", loaded(), 0, || true));
        (details, pr)
    }

    /// `pull-request-viewer`: *Detail Re-reads Reuse Unchanged Files*: an
    /// entry under the read's generation, with its head, its base and its
    /// links, gives its files as they are cached, a file read's result, its
    /// hunk keys and the merge base among them.
    #[test]
    fn a_matching_entry_is_reusable_with_everything_it_learned() {
        let (details, pr) = with_a_loaded_page(None);
        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .expect("reusable");
        assert_eq!(reused.files, vec![file("page.tsx", DiffContent::Withheld)]);
        assert_eq!(reused.cached[0].fetched, Some(loaded().content));
        assert_eq!(reused.cached[0].hunks, Some(vec![[9; 32]]));
        assert_eq!(reused.unlisted_files, 0);
        assert_eq!(reused.merge_base.as_deref(), Some("merge"));

        let by_links = Some(links("diff"));
        let (details, pr) = with_a_loaded_page(by_links.clone());
        assert!(details
            .reusable(
                &pr,
                0,
                fixture_fingerprint(),
                "head",
                "base",
                by_links.as_ref()
            )
            .is_some());
        // The commits link names no file: another one, or none, still reuses
        // (`pull-request-viewer`: *Pull-Request Commit Reads*).
        for commits in [Some("elsewhere".to_string()), None] {
            let other_commits = ReadLinks {
                commits,
                ..links("diff")
            };
            assert!(details
                .reusable(
                    &pr,
                    0,
                    fixture_fingerprint(),
                    "head",
                    "base",
                    Some(&other_commits)
                )
                .is_some());
        }
    }

    /// One condition at a time: another head, another base, other links (or
    /// none where some were kept, or some where none were), and no entry.
    #[test]
    fn each_condition_alone_refuses_reuse() {
        let kept = Some(links("diff"));
        let (details, pr) = with_a_loaded_page(kept.clone());
        let other = links("other");
        let diffstat = ReadLinks {
            diffstat: "other".to_string(),
            ..links("diff")
        };
        for (head, base, links) in [
            ("pushed", "base", kept.as_ref()),
            ("head", "rebased", kept.as_ref()),
            ("head", "base", Some(&other)),
            ("head", "base", Some(&diffstat)),
            ("head", "base", None),
        ] {
            assert_eq!(
                details.reusable(&pr, 0, fixture_fingerprint(), head, base, links),
                None,
                "{head}/{base} {links:?}"
            );
        }
        let (details, pr) = with_a_loaded_page(None);
        assert_eq!(
            details.reusable(&pr, 0, fixture_fingerprint(), "head", "base", Some(&other)),
            None,
            "links where none were kept"
        );
        // A reply that named no head, or no base, against an entry cached
        // with none.
        for (head, base) in [("", "base"), ("head", "")] {
            let pr = github(9);
            let details = holding([ReadDetail {
                detail: PullRequestDetail {
                    head_commit: head.to_string(),
                    base_commit: base.to_string(),
                    ..detail(&pr, NOW)
                },
                ..read(&pr, NOW)
            }]);
            assert_eq!(
                details.reusable(&pr, 0, fixture_fingerprint(), head, base, None),
                None,
                "{head:?}/{base:?}"
            );
        }
        assert_eq!(
            details.reusable(&github(7), 0, fixture_fingerprint(), "head", "base", None),
            None
        );
    }

    /// A read that started before a credential change is refused even while
    /// an entry of the same commits exists, stored since under the new
    /// generation.
    #[test]
    fn a_read_begun_under_a_stale_generation_reuses_nothing() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        details.forget(PullRequestProvider::Github);
        assert!(details.store(
            ReadDetail {
                generation: 1,
                ..read(&pr, NOW)
            },
            || true
        ));
        assert!(details
            .reusable(&pr, 1, fixture_fingerprint(), "head", "base", None)
            .is_some());
        assert_eq!(
            details.reusable(&pr, 0, fixture_fingerprint(), "head", "base", None),
            None
        );
    }

    /// Probing for reuse is no use of the entry: a 33rd read still drops the
    /// entry that was least recently used before the probe.
    #[test]
    fn probing_for_reuse_leaves_the_order_of_use() {
        let keys: Vec<PullRequestKey> = (1..=33).map(github).collect();
        let details = holding(keys[..32].iter().map(|key| read(key, NOW)));
        assert!(details
            .reusable(&keys[0], 0, fixture_fingerprint(), "head", "base", None)
            .is_some());
        assert!(details.store(read(&keys[32], NOW), || true));
        assert!(
            !is_cached(&details, &keys[0]),
            "still the least recently used"
        );
        assert!(is_cached(&details, &keys[1]));
    }

    fn merge_base_of(details: &PullRequestDetails, pr: &PullRequestKey) -> Option<String> {
        details.lock().get(pr).unwrap().merge_base.clone()
    }

    /// A listed read of `pr` at `head` and `base`, of one plain file.
    fn listed_at(pr: &PullRequestKey, head: &str, base: &str) -> ReadDetail {
        let plain = file(
            "plain.rs",
            DiffContent::Hunks {
                hunks: vec![hunk("p")],
            },
        );
        ReadDetail {
            detail: PullRequestDetail {
                head_commit: head.to_string(),
                base_commit: base.to_string(),
                files: vec![plain],
                ..detail(pr, NOW + 70)
            },
            files: vec![CachedFile::default()],
            ..read(pr, NOW + 70)
        }
    }

    /// A read that reused `reused`, at the cached commits.
    fn reusing(pr: &PullRequestKey, reused: ReusedFiles) -> ReadDetail {
        ReadDetail {
            detail: PullRequestDetail {
                files: reused.files,
                unlisted_files: reused.unlisted_files,
                description: "edited".to_string(),
                ..detail(pr, NOW + 70)
            },
            files: reused.cached,
            reused: true,
            merge_base: reused.merge_base,
            ..read(pr, NOW + 70)
        }
    }

    /// A listed read of the same commits — a manual refresh — replaces the
    /// files but keeps the merge base; one of another head, or of another
    /// base, drops it.
    #[test]
    fn a_listed_read_keeps_the_merge_base_only_for_the_same_commits() {
        let (details, pr) = with_a_loaded_page(None);
        assert!(details.store(listed_at(&pr, "head", "base"), || true));
        assert_eq!(merge_base_of(&details, &pr).as_deref(), Some("merge"));
        let cached = details.cached(&pr, false).unwrap();
        assert_eq!(cached.files[0].new_path.as_deref(), Some("plain.rs"));
        assert_eq!(cached.read_at_unix, NOW + 70);
        assert_eq!(page_hunks(&details, &pr), None, "the fresh files' keys");

        for (head, base) in [("pushed", "base"), ("head", "rebased")] {
            let (details, pr) = with_a_loaded_page(None);
            assert!(details.store(listed_at(&pr, head, base), || true));
            assert_eq!(merge_base_of(&details, &pr), None, "{head}/{base}");
        }
    }

    /// A file read kept between a reusing read's probe and its store is
    /// still there once it is stored, beside what the read itself brought.
    #[test]
    fn a_file_read_kept_during_a_reusing_read_survives_its_store() {
        let (details, pr, fetch) = with_a_patchless_page();
        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .expect("reusable");
        assert_eq!(reused.cached[0].fetched, None);
        assert!(details.keep_fetched(&pr, &fetch, "merge", loaded(), 0, || true));
        assert!(details.store(reusing(&pr, reused), || true));
        assert_eq!(page_hunks(&details, &pr), Some(vec![[9; 32]]));
        assert_eq!(merge_base_of(&details, &pr).as_deref(), Some("merge"));
        let Ok(FileAnswer::Ready(served)) = details.file(&pr, "page.tsx", "head", "base") else {
            panic!("served from the cache");
        };
        assert_eq!(served.content, loaded().content);
        assert_eq!(details.cached(&pr, false).unwrap().description, "edited");
    }

    /// A reusing read whose entry was dropped meanwhile stores the files it
    /// probed, merge base and all.
    #[test]
    fn a_reusing_read_whose_entry_was_dropped_stores_its_snapshot() {
        let (details, pr) = with_a_loaded_page(None);
        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .unwrap();
        for evicting in (100..100 + CAPACITY as u64).map(github) {
            assert!(details.store(read(&evicting, NOW), || true));
        }
        assert!(!is_cached(&details, &pr));
        assert!(details.store(reusing(&pr, reused), || true));
        assert_eq!(page_hunks(&details, &pr), Some(vec![[9; 32]]));
        assert_eq!(merge_base_of(&details, &pr).as_deref(), Some("merge"));
    }

    /// A reusing read whose entry was replaced meanwhile by a read of other
    /// commits stores the files it probed, not that read's. Single flight
    /// (one detail read of a pull request at a time) makes this state
    /// unreachable in production: the test pins the defensive behaviour, not
    /// an intended rule.
    #[test]
    fn a_reusing_read_stores_its_snapshot_over_an_entry_of_other_commits() {
        let (details, pr) = with_a_loaded_page(None);
        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .unwrap();
        assert!(details.store(listed_at(&pr, "pushed", "base"), || true));
        assert!(details.store(reusing(&pr, reused), || true));
        assert_eq!(page_hunks(&details, &pr), Some(vec![[9; 32]]));
        assert_eq!(merge_base_of(&details, &pr).as_deref(), Some("merge"));
        let cached = details.cached(&pr, false).unwrap();
        assert_eq!(cached.head_commit, "head");
        assert_eq!(cached.files[0].new_path.as_deref(), Some("page.tsx"));
    }

    /// A reusing read that a credential change overtook is not stored.
    #[test]
    fn a_reusing_read_under_an_advanced_generation_is_not_stored() {
        let (details, pr) = with_a_loaded_page(None);
        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .unwrap();
        details.forget(PullRequestProvider::Github);
        assert!(!details.store(reusing(&pr, reused), || true));
        assert!(!is_cached(&details, &pr));
    }

    /// A stored read keeps the links it was read by.
    #[test]
    fn a_stored_read_keeps_its_links() {
        let pr = key(PullRequestProvider::Bitbucket, 42);
        let details = holding([ReadDetail {
            links: Some(links("diff")),
            ..read(&pr, NOW)
        }]);
        assert_eq!(details.lock().get(&pr).unwrap().links, Some(links("diff")));
    }

    // ----------------------------------------------------------- image reads

    /// A cache holding `acme/api#42` with a modified, an added, a deleted and
    /// a renamed image.
    fn with_images() -> (PullRequestDetails, PullRequestKey) {
        let pr = github(42);
        (holding([images_detail(&pr)]), pr)
    }

    /// A detail of `pr` changing four image files: modified, added, deleted
    /// and renamed.
    fn images_detail(pr: &PullRequestKey) -> ReadDetail {
        let image = |old: Option<&str>, new: Option<&str>, status| DiffFile {
            old_path: old.map(str::to_string),
            new_path: new.map(str::to_string),
            status,
            content: DiffContent::Binary,
            ..file("", DiffContent::Binary)
        };
        let files = vec![
            image(Some("app.png"), Some("app.png"), FileStatus::Modified),
            image(None, Some("new.png"), FileStatus::Added),
            image(Some("gone.png"), None, FileStatus::Deleted),
            image(
                Some("old.png"),
                Some("moved.png"),
                FileStatus::Renamed { similarity: None },
            ),
        ];
        ReadDetail {
            files: vec![CachedFile::default(); files.len()],
            detail: PullRequestDetail {
                files,
                ..detail(pr, NOW)
            },
            ..read(pr, NOW)
        }
    }

    fn paths(old: Option<&str>, new: Option<&str>) -> FetchPaths {
        FetchPaths {
            old: old.map(str::to_string),
            new: new.map(str::to_string),
        }
    }

    /// `pull-request-viewer`: *Pull-Request Image Reads*: each version's path
    /// from the cached detail, none on a side the file does not have, and the
    /// merge base once a file read or an image read has learned it.
    #[test]
    fn an_image_read_takes_its_paths_and_merge_base_from_the_cached_detail() {
        let (details, pr) = with_images();
        let fetch = |path| {
            details
                .image_fetch(&pr, path, "head", "base")
                .map(|f| f.paths)
        };
        assert_eq!(
            fetch("app.png"),
            Ok(paths(Some("app.png"), Some("app.png")))
        );
        assert_eq!(fetch("new.png"), Ok(paths(None, Some("new.png"))));
        assert_eq!(fetch("gone.png"), Ok(paths(Some("gone.png"), None)));
        assert_eq!(
            fetch("moved.png"),
            Ok(paths(Some("old.png"), Some("moved.png")))
        );

        let first = details.image_fetch(&pr, "app.png", "head", "base").unwrap();
        assert_eq!(
            (
                first.head.as_str(),
                first.base.as_str(),
                first.merge_base.as_deref()
            ),
            ("head", "base", None)
        );
        assert!(details.keep_merge_base(&pr, &first, "merge", 0, || true));
        let next = details.image_fetch(&pr, "new.png", "head", "base").unwrap();
        assert_eq!(next.merge_base.as_deref(), Some("merge"));
    }

    /// `pull-request-viewer`: *An image read after a push answers changed*:
    /// exactly when a file's load would.
    #[test]
    fn an_image_read_answers_changed_when_a_file_load_would() {
        let (details, pr) = with_images();
        for (pr, path, head, base) in [
            (&github(7), "app.png", "head", "base"),
            (&pr, "app.png", "pushed", "base"),
            (&pr, "app.png", "head", "rebased"),
            (&pr, "other.png", "head", "base"),
            (&pr, "old.png", "head", "base"),
        ] {
            assert_eq!(
                details.image_fetch(pr, path, head, base),
                Err(FileChanged),
                "{path} at {head}/{base}"
            );
            assert_eq!(
                details.file(pr, path, head, base).err(),
                Some(FileChanged),
                "{path} at {head}/{base}"
            );
        }
    }

    /// *Credential changes*, for an image read: its merge base is kept only
    /// while the provider is enabled under the generation it started with,
    /// and only into the detail it was asked of, each commit on its own.
    #[test]
    fn an_image_reads_merge_base_is_kept_only_under_its_generation_and_commits() {
        let (details, pr) = with_images();
        let fetch = details.image_fetch(&pr, "app.png", "head", "base").unwrap();
        assert!(!details.keep_merge_base(&pr, &fetch, "merge", 0, || false));
        assert!(!details.keep_merge_base(&pr, &fetch, "merge", 1, || true));
        let other_base = ImageFetch {
            base: "rebased".to_string(),
            ..fetch.clone()
        };
        assert!(!details.keep_merge_base(&pr, &other_base, "merge", 0, || true));
        let other_head = ImageFetch {
            head: "pushed".to_string(),
            ..fetch.clone()
        };
        assert!(!details.keep_merge_base(&pr, &other_head, "merge", 0, || true));
        assert!(!details.keep_merge_base(&github(7), &fetch, "merge", 0, || true));
        let again = details.image_fetch(&pr, "app.png", "head", "base").unwrap();
        assert_eq!(again.merge_base, None, "nothing was kept");
    }

    // ------------------------------------------------------- file text reads

    fn text_fetch(details: &PullRequestDetails, pr: &PullRequestKey, path: &str) -> TextFetch {
        match details.text(pr, path, "head", "base") {
            Ok(TextAnswer::Fetch(fetch)) => fetch,
            other => panic!("expected a fetch for {path}, found {other:?}"),
        }
    }

    fn lines(text: &[&str]) -> Arc<str> {
        Arc::from(text.join("\n"))
    }

    /// `pull-request-viewer`: *Pull-Request File Text Reads*: the new path
    /// and the head commit from the cached detail, the old path beside it for
    /// the dot-segment check, and a deleted file answered as such.
    #[test]
    fn a_text_read_takes_its_paths_and_commits_from_the_cached_detail() {
        let (details, pr) = with_images();
        let fetch = text_fetch(&details, &pr, "moved.png");
        assert_eq!(
            fetch,
            TextFetch {
                path: "moved.png".to_string(),
                paths: paths(Some("old.png"), Some("moved.png")),
                new_path: "moved.png".to_string(),
                head: "head".to_string(),
                base: "base".to_string(),
                credential_fingerprint: fixture_fingerprint(),
            }
        );
        assert_eq!(
            text_fetch(&details, &pr, "new.png").paths,
            paths(None, Some("new.png"))
        );
        assert_eq!(
            details.text(&pr, "gone.png", "head", "base"),
            Ok(TextAnswer::Deleted)
        );
    }

    /// `pull-request-viewer`: *A push since the view's read*: exactly when a
    /// file's load would.
    #[test]
    fn a_text_read_answers_changed_when_a_file_load_would() {
        let (details, pr) = with_images();
        for (pr, path, head, base) in [
            (&github(7), "app.png", "head", "base"),
            (&pr, "app.png", "pushed", "base"),
            (&pr, "app.png", "head", "rebased"),
            (&pr, "other.png", "head", "base"),
            (&pr, "old.png", "head", "base"),
        ] {
            assert_eq!(
                details.text(pr, path, head, base),
                Err(FileChanged),
                "{path} at {head}/{base}"
            );
        }
    }

    /// `pull-request-viewer`: *One read serves every expansion of a file*:
    /// kept lines answer later asks, a reusing read keeps them, and a read
    /// reporting other commits drops them.
    #[test]
    fn kept_text_serves_later_asks_until_the_commits_change() {
        let (details, pr) = with_images();
        let fetch = text_fetch(&details, &pr, "app.png");
        assert!(details.keep_text(&pr, &fetch, lines(&["a", "b"]), 0, || true));
        assert_eq!(
            details.text(&pr, "app.png", "head", "base"),
            Ok(TextAnswer::Ready(lines(&["a", "b"])))
        );
        // Only that file's.
        text_fetch(&details, &pr, "new.png");

        let reused = details
            .reusable(&pr, 0, fixture_fingerprint(), "head", "base", None)
            .unwrap();
        assert!(details.store(reusing(&pr, reused), || true));
        assert_eq!(
            details.text(&pr, "app.png", "head", "base"),
            Ok(TextAnswer::Ready(lines(&["a", "b"])))
        );

        let entry = details.lock().get(&pr).unwrap().clone();
        assert!(details.store(
            ReadDetail {
                detail: PullRequestDetail {
                    head_commit: "pushed".to_string(),
                    ..entry.detail.clone()
                },
                files: vec![CachedFile::default(); entry.files.len()],
                ..read(&pr, NOW + 70)
            },
            || true
        ));
        assert!(matches!(
            details.text(&pr, "app.png", "pushed", "base"),
            Ok(TextAnswer::Fetch(_))
        ));
    }

    /// The bytes of text the cached detail of `pr` keeps for its file at
    /// `index`, read without touching the entry.
    fn kept(details: &PullRequestDetails, pr: &PullRequestKey, index: usize) -> Option<usize> {
        let cache = details.lock();
        let entry = cache.get(pr).unwrap();
        entry.files[index].text.as_ref().map(|text| text.len())
    }

    /// The texts every detail keeps stay within the ceiling: a text that
    /// would pass it drops the least recently used details' texts first, only
    /// as many as it needs, and a file kept again replaces its own.
    #[test]
    fn kept_text_stays_within_its_ceiling_older_texts_first() {
        let (older, newer) = (github(1), github(2));
        let details = holding([images_detail(&older), images_detail(&newer)]);
        // 32 MiB: four texts at the per-file ceiling.
        assert_eq!(KEPT_TEXT_BYTES_LIMIT, 33_554_432);
        let half = KEPT_TEXT_BYTES_LIMIT / 2;
        let text = |bytes: usize| -> Arc<str> { Arc::from("x".repeat(bytes)) };
        let fetch = |pr: &PullRequestKey, path: &str| {
            let fetch = text_fetch(&details, pr, path);
            // Asking touched it: the newer detail stays the most recent.
            details.lock().touch(&newer);
            fetch
        };
        // The older detail's text is in its second file, so making room
        // walks past a file that keeps none.
        let (older_new, newer_app, newer_new) = (
            fetch(&older, "new.png"),
            fetch(&newer, "app.png"),
            fetch(&newer, "new.png"),
        );

        assert!(details.keep_text(&older, &older_new, text(half), 0, || true));
        details.lock().touch(&newer);
        assert!(details.keep_text(&newer, &newer_app, text(half), 0, || true));
        assert_eq!(
            kept(&details, &older, 1),
            Some(half),
            "exactly the ceiling fits"
        );
        assert_eq!(kept(&details, &newer, 0), Some(half));

        assert!(details.keep_text(&newer, &newer_new, text(1), 0, || true));
        assert_eq!(
            kept(&details, &older, 1),
            None,
            "the older detail's text went"
        );
        assert_eq!(
            kept(&details, &newer, 0),
            Some(half),
            "and no more than needed"
        );
        assert_eq!(kept(&details, &newer, 1), Some(1));

        assert!(details.keep_text(&newer, &newer_app, text(half), 0, || true));
        assert_eq!(kept(&details, &newer, 0), Some(half));
        assert_eq!(
            kept(&details, &newer, 1),
            Some(1),
            "its own text made the room"
        );
        assert_eq!(details.lock().kept_text_bytes(), half + 1);
    }

    /// *Credential changes*, for a text read: its lines are kept only while
    /// the provider is enabled under the generation and credential it
    /// started with, only into the detail it was asked of, each commit on
    /// its own, and only for a file that detail lists.
    #[test]
    fn a_text_read_is_kept_only_under_its_generation_and_commits() {
        let (details, pr) = with_images();
        let fetch = text_fetch(&details, &pr, "app.png");
        let keep = |pr: &PullRequestKey, fetch: &TextFetch, generation, enabled: bool| {
            details.keep_text(pr, fetch, lines(&["x"]), generation, || enabled)
        };
        assert!(!keep(&pr, &fetch, 0, false));
        assert!(!keep(&pr, &fetch, 1, true));
        for other in [
            TextFetch {
                base: "rebased".to_string(),
                ..fetch.clone()
            },
            TextFetch {
                head: "pushed".to_string(),
                ..fetch.clone()
            },
            TextFetch {
                credential_fingerprint: crate::credential_store::test_fingerprint("other"),
                ..fetch.clone()
            },
            TextFetch {
                path: "other.png".to_string(),
                ..fetch.clone()
            },
        ] {
            assert!(!keep(&pr, &other, 0, true), "{other:?}");
        }
        assert!(!keep(&github(7), &fetch, 0, true));
        text_fetch(&details, &pr, "app.png");
        assert!(keep(&pr, &fetch, 0, true));
    }

    // ------------------------------------------------------------ freshness

    #[test]
    fn an_entry_exactly_sixty_seconds_old_reads_again_and_one_fifty_nine_old_does_not() {
        assert!(answer_from_cache(59, true, false, None));
        assert!(!answer_from_cache(60, true, false, None));
        assert_eq!(FRESH_SECS, 60);
    }

    #[test]
    fn a_changed_row_reads_again_however_young_the_entry() {
        assert!(!answer_from_cache(0, false, false, None));
    }

    /// A manual refresh exactly 30 s after the last manual read reads, and
    /// one 29 s after does not; with no manual read before it, it reads.
    #[test]
    fn the_manual_bound_is_thirty_seconds_to_the_second() {
        assert!(!answer_from_cache(10, true, true, Some(30)));
        assert!(answer_from_cache(10, true, true, Some(29)));
        assert!(!answer_from_cache(10, true, true, None));
        assert_eq!(MANUAL_REFRESH_SECS, 30);
    }

    /// The manual bound only ever adds reads: a stale entry or a changed row
    /// reads whether or not a manual refresh asks.
    #[test]
    fn a_manual_refresh_never_answers_a_stale_entry_from_the_cache() {
        assert!(!answer_from_cache(70, true, true, Some(10)));
        assert!(!answer_from_cache(10, false, true, Some(10)));
    }

    #[test]
    fn a_row_signature_is_its_updated_time_checks_and_unresolved_threads() {
        let base = row(42);
        let signature = RowSignature::of(&base);
        assert_eq!(signature, RowSignature::of(&base.clone()));
        let retitled = PullRequestSummary {
            title: "Renamed".to_string(),
            ..base.clone()
        };
        assert_eq!(
            RowSignature::of(&retitled),
            signature,
            "a title is no signal"
        );
        for changed in [
            PullRequestSummary {
                updated_at_unix: base.updated_at_unix + 1,
                ..base.clone()
            },
            PullRequestSummary {
                checks: Some(ChecksState::Failing),
                ..base.clone()
            },
            PullRequestSummary {
                unresolved_threads: 2,
                ..base.clone()
            },
        ] {
            assert_ne!(RowSignature::of(&changed), signature, "{changed:?}");
        }
    }

    #[test]
    fn fresh_answers_by_the_rule_through_the_row_as_listed_now() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        assert!(details.fresh(&pr, &row(42), false, NOW + 59).is_some());
        assert!(details.fresh(&pr, &row(42), false, NOW + 60).is_none());
        let failing = PullRequestSummary {
            checks: Some(ChecksState::Failing),
            ..row(42)
        };
        assert!(details.fresh(&pr, &failing, false, NOW + 1).is_none());
        assert!(details.fresh(&github(7), &row(7), false, NOW).is_none());
    }

    /// The manual bound dates from the manual refresh that sent a read, and
    /// a later read that was not manual keeps it.
    #[test]
    fn a_manual_read_dates_the_bound_and_a_later_read_keeps_it() {
        let pr = github(42);
        let details = holding([ReadDetail {
            manual_at: Some(NOW),
            ..read(&pr, NOW)
        }]);
        assert!(details.fresh(&pr, &row(42), true, NOW + 29).is_some());
        assert!(details.store(read(&pr, NOW + 20), || true));
        assert!(
            details.fresh(&pr, &row(42), true, NOW + 29).is_some(),
            "still bound by the manual read at NOW"
        );
        assert!(details.fresh(&pr, &row(42), true, NOW + 30).is_none());
    }

    // ------------------------------------------------------------ the cache

    /// With 32 cached, a 33rd drops the least recently used and keeps the
    /// other 31; using the oldest first moves the drop to the next oldest.
    #[test]
    fn a_thirty_third_detail_drops_the_least_recently_used() {
        let keys: Vec<PullRequestKey> = (1..=33).map(github).collect();
        let details = holding(keys[..32].iter().map(|key| read(key, NOW)));
        assert!(keys[..32].iter().all(|key| is_cached(&details, key)));
        assert_eq!(CAPACITY, 32);

        // Using #1 again makes #2 the least recently used.
        assert!(details.fresh(&keys[0], &row(1), false, NOW).is_some());
        assert!(details.store(read(&keys[32], NOW), || true));
        assert!(!is_cached(&details, &keys[1]));
        let kept = keys.iter().filter(|key| is_cached(&details, key)).count();
        assert_eq!(kept, 32, "the 33rd and the other 31");
    }

    /// The cache only drops for a pull request new to it: a re-read of one
    /// already cached, with the cache full, drops nothing.
    #[test]
    fn re_reading_a_cached_detail_with_the_cache_full_drops_nothing() {
        let keys: Vec<PullRequestKey> = (1..=32).map(github).collect();
        let details = holding(keys.iter().map(|key| read(key, NOW)));
        assert!(details.store(read(&keys[5], NOW + 70), || true));
        assert!(keys.iter().all(|key| is_cached(&details, key)));
        assert_eq!(
            details.cached(&keys[5], false).unwrap().read_at_unix,
            NOW + 70,
            "replaced in place"
        );
    }

    #[test]
    fn a_cached_detail_is_marked_as_listed_or_not_whatever_its_age() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        assert!(details.cached(&pr, true).unwrap().no_longer_listed);
        assert!(!details.cached(&pr, false).unwrap().no_longer_listed);
        assert_eq!(details.cached(&github(7), true), None);
    }

    /// Forgetting a provider drops its details, and only its, and advances
    /// its generation, so a read that started before is not stored.
    #[test]
    fn forgetting_a_provider_drops_its_details_and_refuses_reads_begun_before() {
        let (on_github, on_bitbucket) = (github(42), key(PullRequestProvider::Bitbucket, 42));
        let details = holding([read(&on_github, NOW), read(&on_bitbucket, NOW)]);
        assert_eq!(details.generation(PullRequestProvider::Github), 0);

        details.forget(PullRequestProvider::Github);
        assert!(!is_cached(&details, &on_github));
        assert!(is_cached(&details, &on_bitbucket));
        assert_eq!(details.generation(PullRequestProvider::Github), 1);
        assert_eq!(details.generation(PullRequestProvider::Bitbucket), 0);

        assert!(
            !details.store(read(&on_github, NOW), || true),
            "generation 0"
        );
        assert!(details.store(
            ReadDetail {
                generation: 1,
                ..read(&on_github, NOW)
            },
            || true
        ));
        details.forget(PullRequestProvider::Bitbucket);
        assert!(!is_cached(&details, &on_bitbucket));
        assert!(is_cached(&details, &on_github));
        assert_eq!(details.generation(PullRequestProvider::Bitbucket), 1);
    }

    #[test]
    fn a_read_ending_after_its_provider_was_disabled_is_not_stored() {
        let pr = github(42);
        let details = PullRequestDetails::default();
        assert!(!details.store(read(&pr, NOW), || false));
        assert!(!is_cached(&details, &pr));
    }

    // ------------------------------------------------------------ withheld files

    /// A detail of three files: `a.rs` eager, `b.rs` withheld with its hunks
    /// cached, `gone.rs` deleted and eager.
    fn with_files(patch_bytes: usize) -> (PullRequestDetails, PullRequestKey) {
        let pr = github(42);
        let mut deleted = file(
            "gone.rs",
            DiffContent::Hunks {
                hunks: vec![hunk("x")],
            },
        );
        deleted.new_path = None;
        deleted.status = FileStatus::Deleted;
        let files = vec![
            file(
                "a.rs",
                DiffContent::Hunks {
                    hunks: vec![hunk("a")],
                },
            ),
            file("b.rs", DiffContent::Withheld),
            deleted,
        ];
        let cached = |withheld: Option<Vec<Hunk>>, bytes: usize| CachedFile {
            withheld,
            patch: Some(PatchDigest {
                len: bytes,
                sha256: [0; 32],
            }),
            blob_sha: None,
            ..Default::default()
        };
        let details = holding([ReadDetail {
            detail: PullRequestDetail {
                files,
                ..detail(&pr, NOW)
            },
            files: vec![
                cached(None, 10),
                cached(Some(vec![hunk("b")]), patch_bytes),
                cached(None, 10),
            ],
            ..read(&pr, NOW)
        }]);
        (details, pr)
    }

    /// The file a load gets from the cache, which must have it ready.
    fn ready(answer: Result<FileAnswer, FileChanged>) -> DiffFile {
        match answer {
            Ok(FileAnswer::Ready(file)) => file,
            other => panic!("expected a ready file, found {other:?}"),
        }
    }

    #[test]
    fn a_withheld_file_is_served_with_its_hunks_from_the_cache() {
        let (details, pr) = with_files(100);
        let served = ready(details.file(&pr, "b.rs", "head", "base"));
        assert_eq!(
            served.content,
            DiffContent::Hunks {
                hunks: vec![hunk("b")]
            }
        );
        assert_eq!(served.new_path.as_deref(), Some("b.rs"));
        // Any other file comes as the detail carries it, a deleted one by its
        // old path.
        let eager = ready(details.file(&pr, "a.rs", "head", "base"));
        assert_eq!(
            eager.content,
            DiffContent::Hunks {
                hunks: vec![hunk("a")]
            }
        );
        let gone = ready(details.file(&pr, "gone.rs", "head", "base"));
        assert_eq!(gone.status, FileStatus::Deleted);
    }

    /// The per-file ceiling of a load on request: exactly 8 MiB of patch text
    /// is served, a byte more is too large to preview.
    #[test]
    fn a_withheld_file_past_eight_mebibytes_is_too_large() {
        let (details, pr) = with_files(REQUESTED_FILE_BYTES_LIMIT);
        assert!(matches!(
            ready(details.file(&pr, "b.rs", "head", "base")).content,
            DiffContent::Hunks { .. }
        ));
        let (details, pr) = with_files(REQUESTED_FILE_BYTES_LIMIT + 1);
        assert_eq!(
            ready(details.file(&pr, "b.rs", "head", "base")).content,
            DiffContent::TooLarge
        );
        assert_eq!(REQUESTED_FILE_BYTES_LIMIT, 8 * 1024 * 1024);
    }

    /// A head commit a push changed, or a base a retarget changed, is
    /// refused; so is a path not among the files, and a pull request with
    /// nothing cached.
    #[test]
    fn a_withheld_file_load_is_refused_against_another_commit_or_path() {
        let (details, pr) = with_files(100);
        for (path, head, base) in [
            ("b.rs", "pushed", "base"),
            ("b.rs", "head", "retargeted"),
            ("c.rs", "head", "base"),
        ] {
            assert!(
                details.file(&pr, path, head, base).is_err(),
                "{path} at {head}..{base}"
            );
        }
        assert!(details.file(&github(7), "b.rs", "head", "base").is_err());
    }

    #[test]
    fn with_entry_reads_the_cached_detail_and_its_files_in_order() {
        let (details, pr) = with_files(100);
        let read = details.with_entry(&pr, |detail, files| {
            (
                detail.head_commit.clone(),
                files
                    .iter()
                    .map(|file| file.withheld.is_some())
                    .collect::<Vec<_>>(),
            )
        });
        assert_eq!(read, Some(("head".to_string(), vec![false, true, false])));
        assert_eq!(details.with_entry(&github(7), |_, _| ()), None);
    }

    // ------------------------------------------------------------ one read in flight

    /// Awaits `answer`, failing the test rather than hanging it should it
    /// never come: a hung test is a mutation timeout, not a catch.
    async fn within_bound<T>(answer: impl std::future::Future<Output = T>) -> T {
        tokio::time::timeout(std::time::Duration::from_secs(10), answer)
            .await
            .expect("answered within the bound")
    }

    /// Two asks for one pull request while its read is in flight run one
    /// read, and both receive its outcome.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_asks_for_one_pull_request_share_one_read() {
        let details = PullRequestDetails::default();
        let pr = github(42);
        let (entered, entered_rx) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let first = {
            let (details, pr, reads) = (details.clone(), pr.clone(), reads.clone());
            tokio::spawn(async move {
                details
                    .read_once(pr, move || {
                        reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        entered.send(()).unwrap();
                        released.recv().unwrap();
                        PullRequestDetailOutcome::Unavailable
                    })
                    .await
            })
        };
        entered_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the first read starts");
        let second = {
            let (details, pr) = (details.clone(), pr.clone());
            tokio::spawn(async move {
                details
                    .read_once(pr, || panic!("a second read is never started"))
                    .await
            })
        };
        within_bound(async {
            while details.waiting(&pr) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await;
        release.send(()).unwrap();

        assert_eq!(
            within_bound(first).await.unwrap(),
            PullRequestDetailOutcome::Unavailable
        );
        assert_eq!(
            within_bound(second).await.unwrap(),
            PullRequestDetailOutcome::Unavailable
        );
        assert_eq!(reads.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(details.waiting(&pr), 0, "the read has left the line");
    }

    /// A read that ended leaves the reads in flight, so the next ask reads
    /// again; one that panicked answers transient, and leaves too.
    #[tokio::test]
    async fn an_ended_read_leaves_and_a_panicked_one_answers_transient() {
        let details = PullRequestDetails::default();
        let pr = github(42);
        let ask = |read: fn() -> PullRequestDetailOutcome| {
            within_bound(details.read_once(pr.clone(), read))
        };
        assert_eq!(
            ask(|| PullRequestDetailOutcome::Unavailable).await,
            PullRequestDetailOutcome::Unavailable
        );
        assert_eq!(
            ask(|| PullRequestDetailOutcome::NotListed).await,
            PullRequestDetailOutcome::NotListed,
            "a read of its own"
        );
        assert_eq!(
            ask(|| panic!("the read fails")).await,
            PullRequestDetailOutcome::Transient
        );
        assert_eq!(details.waiting(&pr), 0);
        assert_eq!(
            ask(|| PullRequestDetailOutcome::Refused).await,
            PullRequestDetailOutcome::Refused
        );
    }

    /// The authorisation gate's commit basis: only the entry the resolved
    /// credential's fingerprint was read under answers, in full; any other
    /// credential's entry or an uncached pull request answers nothing.
    #[test]
    fn authorised_commits_answer_only_the_resolved_fingerprints_entry() {
        let pr = github(7);
        let details = holding(vec![read(&pr, 1_000)]);
        assert_eq!(
            details.authorised_commits(&pr, fixture_fingerprint()),
            Some(CommitBasis {
                head: "head".to_string(),
                base: "base".to_string()
            })
        );
        assert_eq!(
            details.authorised_commits(&pr, crate::credential_store::test_fingerprint("other")),
            None,
            "a detail read under another credential is no basis"
        );
        assert_eq!(
            details.authorised_commits(&github(8), fixture_fingerprint()),
            None,
            "no cached detail, no basis"
        );
    }

    /// A basis is both commits or none: a detail read that named only its
    /// head, or only its base, gives the authorisation gate nothing to record
    /// a revision with or compare a draft against.
    #[test]
    fn a_detail_missing_either_commit_is_no_basis() {
        let pr = github(7);
        for (head, base) in [("head", ""), ("", "base"), ("", "")] {
            let details = holding([ReadDetail {
                detail: PullRequestDetail {
                    head_commit: head.to_string(),
                    base_commit: base.to_string(),
                    ..detail(&pr, 1_000)
                },
                ..read(&pr, 1_000)
            }]);
            assert_eq!(
                details.authorised_commits(&pr, fixture_fingerprint()),
                None,
                "head {head:?} and base {base:?} are no basis"
            );
        }
    }

    // ------------------------------------------------------------ commits

    fn read_commits(ids: &[&str]) -> ReadCommits {
        ReadCommits {
            commits: ids
                .iter()
                .map(|id| crate::pull_request_detail::PullRequestCommit {
                    id: (*id).to_string(),
                    headline: format!("Commit {id}"),
                    author: None,
                    committed_at_unix: 0,
                    url: None,
                })
                .collect(),
            total: Some(ids.len() as u32),
        }
    }

    fn commits_fetch(details: &PullRequestDetails, pr: &PullRequestKey) -> CommitsFetch {
        match details.commits(pr, "head", "base") {
            Ok(CommitsAnswer::Fetch(fetch)) => fetch,
            other => panic!("expected a fetch, got {other:?}"),
        }
    }

    /// `pull-request-viewer`: *Pull-Request Commit Reads*: a commits read
    /// takes its commits, its link and its credential from the cached
    /// detail, and nothing cached or other commits answer changed.
    #[test]
    fn a_commits_read_takes_what_it_needs_from_the_cached_detail() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        assert_eq!(
            details.commits(&pr, "head", "base"),
            Ok(CommitsAnswer::Fetch(CommitsFetch {
                head: "head".to_string(),
                base: "base".to_string(),
                link: None,
                credential_fingerprint: fixture_fingerprint(),
            }))
        );
        assert_eq!(details.commits(&pr, "pushed", "base"), Err(FileChanged));
        assert_eq!(details.commits(&pr, "head", "rebased"), Err(FileChanged));
        assert_eq!(
            details.commits(&github(7), "head", "base"),
            Err(FileChanged)
        );

        let linked = holding([ReadDetail {
            links: Some(links("diff")),
            ..read(&pr, NOW)
        }]);
        assert_eq!(commits_fetch(&linked, &pr).link.as_deref(), Some("commits"));
    }

    /// Kept commits answer later asks with no request, a re-read at the same
    /// commits keeps them, and one reporting other commits drops them.
    #[test]
    fn kept_commits_serve_later_asks_until_the_commits_change() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        let fetch = commits_fetch(&details, &pr);
        assert!(details.keep_commits(&pr, &fetch, read_commits(&["a", "b"]), 0, || true));
        assert_eq!(
            details.commits(&pr, "head", "base"),
            Ok(CommitsAnswer::Ready(read_commits(&["a", "b"])))
        );

        assert!(details.store(read(&pr, NOW + 70), || true));
        assert_eq!(
            details.commits(&pr, "head", "base"),
            Ok(CommitsAnswer::Ready(read_commits(&["a", "b"]))),
            "the same commits keep them"
        );

        for (head, base) in [("pushed", "base"), ("pushed", "rebased")] {
            assert!(details.store(
                ReadDetail {
                    detail: PullRequestDetail {
                        head_commit: head.to_string(),
                        base_commit: base.to_string(),
                        ..detail(&pr, NOW + 140)
                    },
                    ..read(&pr, NOW + 140)
                },
                || true
            ));
            assert!(
                matches!(
                    details.commits(&pr, head, base),
                    Ok(CommitsAnswer::Fetch(_))
                ),
                "{head} {base}"
            );
        }
        let details = holding([read(&pr, NOW)]);
        let fetch = commits_fetch(&details, &pr);
        assert!(details.keep_commits(&pr, &fetch, read_commits(&["a"]), 0, || true));
        assert!(details.store(
            ReadDetail {
                detail: PullRequestDetail {
                    base_commit: "rebased".to_string(),
                    ..detail(&pr, NOW + 70)
                },
                ..read(&pr, NOW + 70)
            },
            || true
        ));
        assert!(matches!(
            details.commits(&pr, "head", "rebased"),
            Ok(CommitsAnswer::Fetch(_))
        ));
    }

    /// A re-read at the same commits under another credential carries
    /// neither the kept commits nor the merge base: they were read under
    /// the other.
    #[test]
    fn a_re_read_under_another_credential_carries_nothing() {
        let pr = github(42);
        let details = holding([ReadDetail {
            merge_base: Some("merge".to_string()),
            ..read(&pr, NOW)
        }]);
        let fetch = commits_fetch(&details, &pr);
        assert!(details.keep_commits(&pr, &fetch, read_commits(&["a"]), 0, || true));
        let other = crate::credential_store::test_fingerprint("other");
        assert!(details.store(
            ReadDetail {
                credential_fingerprint: other,
                ..read(&pr, NOW + 70)
            },
            || true
        ));
        let entry = details.lock().get(&pr).unwrap().clone();
        assert_eq!(entry.commits, None);
        assert_eq!(entry.merge_base, None);
        assert_eq!(entry.credential_fingerprint, other);
    }

    /// *Credential changes*, for a commits read: its commits are kept only
    /// while the provider is enabled under the generation and credential it
    /// started with, and only into the detail it was asked of.
    #[test]
    fn a_commits_read_is_kept_only_under_its_generation_and_commits() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        let fetch = commits_fetch(&details, &pr);
        let keep = |pr: &PullRequestKey, fetch: &CommitsFetch, generation, enabled: bool| {
            details.keep_commits(pr, fetch, read_commits(&["a"]), generation, || enabled)
        };
        assert!(!keep(&pr, &fetch, 0, false));
        assert!(!keep(&pr, &fetch, 1, true));
        for other in [
            CommitsFetch {
                base: "rebased".to_string(),
                ..fetch.clone()
            },
            CommitsFetch {
                head: "pushed".to_string(),
                ..fetch.clone()
            },
            CommitsFetch {
                credential_fingerprint: crate::credential_store::test_fingerprint("other"),
                ..fetch.clone()
            },
        ] {
            assert!(!keep(&pr, &other, 0, true), "{other:?}");
        }
        assert!(!keep(&github(7), &fetch, 0, true));
        assert!(matches!(
            details.commits(&pr, "head", "base"),
            Ok(CommitsAnswer::Fetch(_))
        ));
        assert!(keep(&pr, &fetch, 0, true));
    }

    /// Two asks for one pull request's commits while a commits read is in
    /// flight run one read; asks at other commits run their own; and a read
    /// that panicked answers transient.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_asks_for_one_pull_requests_commits_share_one_read() {
        let details = PullRequestDetails::default();
        let key: CommitsReadKey = (github(42), "head".to_string(), "base".to_string());
        let (entered, entered_rx) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let changed = || PullRequestCommitsOutcome::Changed;

        let first = {
            let (details, key) = (details.clone(), key.clone());
            tokio::spawn(async move {
                details
                    .read_commits_once(key, move || {
                        entered.send(()).unwrap();
                        released.recv().unwrap();
                        PullRequestCommitsOutcome::Changed
                    })
                    .await
            })
        };
        entered_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the first read starts");
        let second = {
            let (details, key) = (details.clone(), key.clone());
            tokio::spawn(async move {
                details
                    .read_commits_once(key, || panic!("a second read is never started"))
                    .await
            })
        };
        // Other commits are another read, answered while the first waits.
        let other = (github(42), "pushed".to_string(), "base".to_string());
        let empty = PullRequestCommitsOutcome::Commits {
            commits: Vec::new(),
            total: Some(0),
        };
        let answer = empty.clone();
        assert_eq!(
            within_bound(details.read_commits_once(other, move || answer)).await,
            empty
        );
        within_bound(async {
            while details.waiting_for_commits(&key) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await;
        release.send(()).unwrap();
        assert_eq!(within_bound(first).await.unwrap(), changed());
        assert_eq!(within_bound(second).await.unwrap(), changed());
        assert_eq!(details.waiting_for_commits(&key), 0);

        assert_eq!(
            within_bound(details.read_commits_once(key, || panic!("the read fails"))).await,
            PullRequestCommitsOutcome::Failed {
                reason: crate::pull_request_detail::FileReadFailure::Transient,
                until_unix: None,
            }
        );
    }

    // ------------------------------------------------------------ attributes

    /// A detail of `pr` at `head` and `base` holding `files`, each with its
    /// cached part.
    fn holding_files(
        pr: &PullRequestKey,
        head: &str,
        base: &str,
        files: Vec<(DiffFile, CachedFile)>,
    ) -> ReadDetail {
        let (files, cached): (Vec<_>, Vec<_>) = files.into_iter().unzip();
        ReadDetail {
            detail: PullRequestDetail {
                head_commit: head.to_string(),
                base_commit: base.to_string(),
                files,
                ..detail(pr, NOW)
            },
            files: cached,
            ..read(pr, NOW)
        }
    }

    /// What `pr`'s generated paths take, done as the service does it:
    /// whether the attributes are learnt, which paths of `paths` they mark
    /// (the kept set once one is kept), and what an attributes read needs.
    fn attributes_of(
        details: &PullRequestDetails,
        pr: &PullRequestKey,
        paths: &[&str],
    ) -> (bool, Vec<String>, Option<AttributesFetch>) {
        let (step, at) = details.generated_step(pr).unwrap();
        let matched = |attributes: &GitAttributes| -> BTreeSet<String> {
            attributes.generated(paths.iter().copied())
        };
        let (learnt, generated, fetch) = match step {
            GeneratedStep::Known(generated) => (true, (*generated).clone(), None),
            GeneratedStep::Match { attributes, .. } => {
                let generated = matched(&attributes);
                details.keep_generated(pr, &at, &attributes, Arc::new(generated.clone()));
                (true, generated, None)
            }
            GeneratedStep::Parse { text, .. } => {
                let attributes = GitAttributes::parse(text);
                let generated = matched(&attributes);
                details.keep_learnt(pr, &at, attributes, Arc::new(generated.clone()));
                (true, generated, None)
            }
            GeneratedStep::Unknown { read } => (false, BTreeSet::new(), read.then_some(at)),
        };
        (learnt, generated.into_iter().collect(), fetch)
    }

    fn attributes_fetch(head: &str, base: &str) -> AttributesFetch {
        AttributesFetch {
            head: head.to_string(),
            base: base.to_string(),
            credential_fingerprint: fixture_fingerprint(),
        }
    }

    /// `.gitattributes` added by the pull request with `lines`.
    fn added_attributes(lines: &[&str]) -> DiffFile {
        let lines = lines
            .iter()
            .enumerate()
            .map(|(at, text)| Line {
                kind: LineKind::Added,
                old_no: None,
                new_no: Some(at as u32 + 1),
                text: text.to_string(),
                no_newline: false,
            })
            .collect();
        DiffFile {
            old_path: None,
            status: FileStatus::Added,
            content: DiffContent::Hunks {
                hunks: vec![Hunk { lines, ..hunk("") }],
            },
            ..file(ATTRIBUTES_PATH, DiffContent::Withheld)
        }
    }

    /// `pull-request-viewer`: *Generated Files Are Skipped*: with nothing
    /// learnt, an attributes read needs the cached commits and credential,
    /// and nothing cached answers nothing.
    #[test]
    fn an_unread_detail_asks_for_an_attributes_read() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        assert_eq!(
            attributes_of(&details, &pr, &["dist/a.js"]),
            (false, Vec::new(), Some(attributes_fetch("head", "base")))
        );
        assert!(details.attributes_unread(&pr, &attributes_fetch("head", "base")));
        assert!(details.generated_step(&github(7)).is_none());
    }

    /// A pull request that adds `.gitattributes` whole is learnt from its
    /// diff, shown or withheld, with no read; one that only modifies it, or
    /// whose hunks did not arrive, still needs the read.
    #[test]
    fn an_added_gitattributes_is_learnt_from_the_diff() {
        let pr = github(42);
        let added = added_attributes(&["# generated", "dist/** linguist-generated"]);
        let from_diff = holding([holding_files(
            &pr,
            "head",
            "base",
            vec![(added.clone(), CachedFile::default())],
        )]);
        assert_eq!(
            attributes_of(&from_diff, &pr, &["dist/a.js", "src/a.ts"]),
            (true, vec!["dist/a.js".to_string()], None)
        );
        assert!(!from_diff.attributes_unread(&pr, &attributes_fetch("head", "base")));

        let DiffContent::Hunks { hunks } = added.content.clone() else {
            unreachable!()
        };
        let withheld = holding([holding_files(
            &pr,
            "head",
            "base",
            vec![(
                DiffFile {
                    content: DiffContent::Withheld,
                    ..added.clone()
                },
                CachedFile {
                    withheld: Some(hunks),
                    ..CachedFile::default()
                },
            )],
        )]);
        assert_eq!(
            attributes_of(&withheld, &pr, &["dist/a.js"]),
            (true, vec!["dist/a.js".to_string()], None)
        );

        let not_whole = [
            DiffFile {
                status: FileStatus::Deleted,
                old_path: Some(ATTRIBUTES_PATH.to_string()),
                new_path: None,
                ..added.clone()
            },
            DiffFile {
                status: FileStatus::Modified,
                old_path: Some(ATTRIBUTES_PATH.to_string()),
                ..added.clone()
            },
            DiffFile {
                content: DiffContent::TooLarge,
                ..added.clone()
            },
            DiffFile {
                content: DiffContent::Withheld,
                ..added.clone()
            },
            DiffFile {
                new_path: Some("docs/.gitattributes".to_string()),
                ..added
            },
        ];
        for file in not_whole {
            let details = holding([holding_files(
                &pr,
                "head",
                "base",
                vec![(file.clone(), CachedFile::default())],
            )]);
            assert_eq!(
                attributes_of(&details, &pr, &["dist/a.js"]),
                (false, Vec::new(), Some(attributes_fetch("head", "base"))),
                "{file:?}"
            );
        }
    }

    /// An added empty `.gitattributes` is learnt as nothing generated.
    #[test]
    fn an_added_empty_gitattributes_marks_nothing() {
        let pr = github(42);
        let empty = DiffFile {
            content: DiffContent::Hunks { hunks: Vec::new() },
            ..added_attributes(&[])
        };
        let details = holding([holding_files(
            &pr,
            "head",
            "base",
            vec![(empty, CachedFile::default())],
        )]);
        assert_eq!(
            attributes_of(&details, &pr, &["a"]),
            (true, Vec::new(), None)
        );
    }

    /// Kept attributes answer later asks with no read; an empty file is
    /// learnt but changes nothing; a failure is kept as nothing generated and
    /// no read.
    #[test]
    fn kept_attributes_answer_later_asks() {
        let pr = github(42);
        let fetch = attributes_fetch("head", "base");
        let generated = GitAttributes::parse("*.lock linguist-generated");

        let details = holding([read(&pr, NOW)]);
        assert!(details.keep_attributes(&pr, &fetch, Some(generated.clone()), 0, || true));
        assert_eq!(
            attributes_of(&details, &pr, &["bun.lock", "a.rs"]),
            (true, vec!["bun.lock".to_string()], None)
        );
        assert!(!details.attributes_unread(&pr, &fetch));

        let details = holding([read(&pr, NOW)]);
        assert!(!details.keep_attributes(&pr, &fetch, Some(GitAttributes::default()), 0, || true));
        assert_eq!(
            attributes_of(&details, &pr, &["bun.lock"]),
            (true, Vec::new(), None)
        );

        let details = holding([read(&pr, NOW)]);
        assert!(!details.keep_attributes(&pr, &fetch, None, 0, || true));
        assert_eq!(
            attributes_of(&details, &pr, &["bun.lock"]),
            (false, Vec::new(), None)
        );
        assert!(!details.attributes_unread(&pr, &fetch));
    }

    /// *Credential changes*, for an attributes read: kept only while the
    /// provider is enabled under the generation and credential it started
    /// with, and only into the detail it was asked of; and it is unread only
    /// for that detail.
    #[test]
    fn an_attributes_read_is_kept_only_under_its_generation_and_commits() {
        let pr = github(42);
        let details = holding([read(&pr, NOW)]);
        let fetch = attributes_fetch("head", "base");
        let attributes = || Some(GitAttributes::parse("* linguist-generated"));
        assert!(!details.keep_attributes(&pr, &fetch, attributes(), 0, || false));
        assert!(!details.keep_attributes(&pr, &fetch, attributes(), 1, || true));
        let others = [
            attributes_fetch("pushed", "base"),
            attributes_fetch("head", "rebased"),
            AttributesFetch {
                credential_fingerprint: crate::credential_store::test_fingerprint("other"),
                ..fetch.clone()
            },
        ];
        for other in &others {
            assert!(!details.attributes_unread(&pr, other), "{other:?}");
            assert!(
                !details.keep_attributes(&pr, other, attributes(), 0, || true),
                "{other:?}"
            );
        }
        assert!(!details.keep_attributes(&github(7), &fetch, attributes(), 0, || true));
        assert!(!details.attributes_unread(&github(7), &fetch));
        // A failure is kept on the same terms.
        assert!(!details.keep_attributes(&pr, &others[0], None, 0, || true));
        assert!(details.attributes_unread(&pr, &fetch));
        assert!(details.keep_attributes(&pr, &fetch, attributes(), 0, || true));
    }

    /// A re-read at the same head keeps what was learnt, a retarget
    /// included; a new head or another credential drops it. A failure is
    /// forgotten by any re-read, the same commits' included, so each detail
    /// read allows one retry.
    #[test]
    fn a_re_read_keeps_the_attributes_only_at_the_same_head() {
        let pr = github(42);
        let fetch = attributes_fetch("head", "base");
        let learnt = |details: &PullRequestDetails| attributes_of(details, &pr, &["a.lock"]);
        let generated = GitAttributes::parse("*.lock linguist-generated");
        let at = |head: &str, base: &str| holding_files(&pr, head, base, Vec::new());

        let details = holding([read(&pr, NOW)]);
        assert!(details.keep_attributes(&pr, &fetch, Some(generated.clone()), 0, || true));
        assert!(details.store(at("head", "base"), || true));
        assert_eq!(learnt(&details), (true, vec!["a.lock".to_string()], None));
        assert!(details.store(at("head", "rebased"), || true));
        assert_eq!(learnt(&details), (true, vec!["a.lock".to_string()], None));
        assert!(details.store(at("pushed", "rebased"), || true));
        assert_eq!(
            learnt(&details),
            (
                false,
                Vec::new(),
                Some(attributes_fetch("pushed", "rebased"))
            )
        );

        let details = holding([read(&pr, NOW)]);
        assert!(!details.keep_attributes(&pr, &fetch, None, 0, || true));
        assert!(details.store(at("head", "base"), || true));
        assert_eq!(
            learnt(&details),
            (false, Vec::new(), Some(fetch.clone())),
            "a failure is retried once after each detail read"
        );
        assert!(details.attributes_unread(&pr, &fetch));

        let details = holding([read(&pr, NOW)]);
        assert!(details.keep_attributes(&pr, &fetch, Some(generated), 0, || true));
        assert!(details.store(
            ReadDetail {
                credential_fingerprint: crate::credential_store::test_fingerprint("other"),
                ..at("head", "base")
            },
            || true
        ));
        assert!(learnt(&details).2.is_some(), "another credential drops it");
    }

    /// The generated paths are matched once and kept: a later ask takes the
    /// same set, a re-read drops it (a retarget keeps the attributes but
    /// may change the files), and so does newly kept attributes. A set
    /// matched against other attributes, or for another detail, is not
    /// kept, and neither are parsed attributes once others are learnt.
    #[test]
    fn the_generated_paths_are_matched_once_per_detail() {
        let pr = github(42);
        let fetch = attributes_fetch("head", "base");
        let details = holding([read(&pr, NOW)]);
        assert!(details.keep_attributes(
            &pr,
            &fetch,
            Some(GitAttributes::parse("*.lock linguist-generated")),
            0,
            || true
        ));
        let (GeneratedStep::Match { attributes, .. }, at) = details.generated_step(&pr).unwrap()
        else {
            panic!("the paths are still to match");
        };
        assert_eq!(at, fetch);
        let kept = Arc::new(BTreeSet::from(["a.lock".to_string()]));
        let other = Arc::new(GitAttributes::parse("*.lock linguist-generated"));
        details.keep_generated(&pr, &fetch, &other, Arc::default());
        details.keep_generated(
            &pr,
            &attributes_fetch("head", "rebased"),
            &attributes,
            Arc::default(),
        );
        details.keep_generated(&github(7), &fetch, &attributes, Arc::default());
        assert!(matches!(
            details.generated_step(&pr).unwrap().0,
            GeneratedStep::Match { .. }
        ));
        details.keep_generated(&pr, &fetch, &attributes, kept.clone());
        for _ in 0..2 {
            let (GeneratedStep::Known(generated), _) = details.generated_step(&pr).unwrap() else {
                panic!("the kept set answers");
            };
            assert!(Arc::ptr_eq(&generated, &kept));
        }
        // Parsed attributes are kept only into the detail they were parsed
        // from, and only while it has learnt none.
        let unread = holding([read(&pr, NOW)]);
        let parsed = || GitAttributes::parse("* linguist-generated");
        unread.keep_learnt(&github(7), &fetch, parsed(), Arc::default());
        unread.keep_learnt(
            &pr,
            &attributes_fetch("pushed", "base"),
            parsed(),
            Arc::default(),
        );
        assert!(matches!(
            unread.generated_step(&pr).unwrap().0,
            GeneratedStep::Unknown { read: true }
        ));
        let learnt = Arc::new(BTreeSet::from(["a".to_string()]));
        unread.keep_learnt(&pr, &fetch, parsed(), learnt.clone());
        let (GeneratedStep::Known(generated), _) = unread.generated_step(&pr).unwrap() else {
            panic!("the parsed attributes and their set are kept");
        };
        assert!(Arc::ptr_eq(&generated, &learnt));
        assert!(!unread.attributes_unread(&pr, &fetch));
        // Learnt attributes are not replaced by ones parsed meanwhile.
        details.keep_learnt(&pr, &fetch, GitAttributes::default(), Arc::default());
        assert!(matches!(
            details.generated_step(&pr).unwrap().0,
            GeneratedStep::Known(_)
        ));

        assert!(details.keep_attributes(
            &pr,
            &fetch,
            Some(GitAttributes::parse("*.js linguist-generated")),
            0,
            || true
        ));
        assert!(matches!(
            details.generated_step(&pr).unwrap().0,
            GeneratedStep::Match { .. }
        ));
        details.keep_generated(&pr, &fetch, &attributes, kept.clone());
        assert!(matches!(
            details.generated_step(&pr).unwrap().0,
            GeneratedStep::Match { .. }
        ));

        let (GeneratedStep::Match { attributes, .. }, _) = details.generated_step(&pr).unwrap()
        else {
            panic!("the paths are still to match");
        };
        details.keep_generated(&pr, &fetch, &attributes, kept);
        assert!(details.store(holding_files(&pr, "head", "rebased", Vec::new()), || true));
        assert!(matches!(
            details.generated_step(&pr).unwrap().0,
            GeneratedStep::Match { .. }
        ));
    }

    /// Commits a match was taken at answer for a detail of those commits
    /// alone.
    #[test]
    fn a_match_answers_for_its_own_commits_alone() {
        let pr = github(42);
        let at = attributes_fetch("head", "base");
        let detail = |head: &str, base: &str| PullRequestDetail {
            head_commit: head.to_string(),
            base_commit: base.to_string(),
            ..detail(&pr, NOW)
        };
        assert!(at.matches(&detail("head", "base")));
        assert!(!at.matches(&detail("pushed", "base")));
        assert!(!at.matches(&detail("head", "rebased")));
    }

    /// The paths to match are each file's by the path the view keys it by:
    /// its new path, or its old one once deleted.
    #[test]
    fn the_paths_to_match_are_the_files_keys() {
        let pr = github(42);
        let deleted = DiffFile {
            new_path: None,
            old_path: Some("dist/old.js".to_string()),
            status: FileStatus::Deleted,
            ..file("x", DiffContent::Withheld)
        };
        let details = holding([holding_files(
            &pr,
            "head",
            "base",
            vec![
                (
                    file("dist/app.js", DiffContent::Withheld),
                    CachedFile::default(),
                ),
                (deleted, CachedFile::default()),
            ],
        )]);
        let fetch = attributes_fetch("head", "base");
        assert!(details.keep_attributes(
            &pr,
            &fetch,
            Some(GitAttributes::parse("* linguist-generated")),
            0,
            || true
        ));
        let (GeneratedStep::Match { paths, .. }, _) = details.generated_step(&pr).unwrap() else {
            panic!("the paths are still to match");
        };
        assert_eq!(paths, ["dist/app.js", "dist/old.js"]);
    }

    /// Two asks for one pull request's attributes while a read is in flight
    /// run one read, and a read that panicked learnt nothing.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn two_asks_for_one_pull_requests_attributes_share_one_read() {
        let details = PullRequestDetails::default();
        let key: CommitsReadKey = (github(42), "head".to_string(), "base".to_string());
        let (entered, entered_rx) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let first = {
            let (details, key) = (details.clone(), key.clone());
            tokio::spawn(async move {
                details
                    .read_attributes_once(key, move || {
                        entered.send(()).unwrap();
                        released.recv().unwrap();
                        true
                    })
                    .await
            })
        };
        entered_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the first read starts");
        let second = {
            let (details, key) = (details.clone(), key.clone());
            tokio::spawn(async move {
                details
                    .read_attributes_once(key, || panic!("a second read is never started"))
                    .await
            })
        };
        within_bound(async {
            while waiting_on(&details.attribute_reads, &key) < 2 {
                tokio::task::yield_now().await;
            }
        })
        .await;
        release.send(()).unwrap();
        assert!(within_bound(first).await.unwrap());
        assert!(within_bound(second).await.unwrap());
        assert!(
            !within_bound(details.read_attributes_once(key, || panic!("the read fails"))).await
        );
    }
}
