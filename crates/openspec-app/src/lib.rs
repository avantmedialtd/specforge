//! Headless application service for SpecForge.
//!
//! Sits between the pure-primitive core (`openspec-core`) and the user-facing
//! frontends (the Tauri shell `specforge`, and the terminal frontend
//! `specforge-tui`). Owns the stateful "brain" that neither frontend should
//! duplicate: the file-backed settings store, the dashboard assembly,
//! first-launch backfill/seeding, the watcher lifecycle, and resolution of the
//! shared configuration directory.
//!
//! Nothing here depends on Tauri or on a terminal, so the orchestration stays
//! testable from `cargo test` and identical across both frontends.

pub mod bitbucket;
pub(crate) mod bitbucket_detail;
pub mod bitbucket_review;
pub mod chatgpt_quota;
pub mod config;
pub mod credential_store;
pub mod events;
pub mod file_lock;
pub(crate) mod gitattributes;
pub mod github;
pub(crate) mod github_detail;
pub mod github_review;
pub mod proxy;
pub mod pull_request_actions;
pub mod pull_request_cache;
pub mod pull_request_content_images;
pub mod pull_request_detail;
pub mod pull_request_limits;
pub mod pull_request_links;
pub(crate) mod pull_request_read;
pub mod pull_requests;
pub mod quota;
pub mod review_action_io;
pub mod review_action_store;
pub mod review_actions;
pub mod review_groups;
pub mod review_progress;
pub mod review_skip;
pub mod service;
pub mod settings;
pub mod trust_roots;
pub(crate) mod usage_http;
pub mod window_title;

pub use bitbucket::{BitbucketLimits, BitbucketPullRequestsHandle, BitbucketPullRequestsState};
pub use chatgpt_quota::{ChatGptQuotaHandle, ChatGptQuotaState, ChatGptQuotaWindow};
pub use config::{config_dir, APP_IDENTIFIER};
pub use credential_store::{
    new_bitbucket_entry_ids, new_github_entry_id, CredentialEntryId, CredentialSource,
    CredentialStore, CredentialStoreError, CredentialStoreOperation, InMemoryCredentialStore,
    OsCredentialStore, BITBUCKET_NAMESPACE, GITHUB_NAMESPACE,
};
pub use events::{
    action_envelope, document_envelope, event_envelope, notice_envelope, PullRequestProvider,
    PullRequestProviderChangedPayload, ReviewFileGroupsChangedPayload,
    ReviewSkipPatternsChangedPayload, ServiceNotice, EVENT_APPEARANCE_CHANGED,
    EVENT_DOCUMENT_CHANGED, EVENT_PR_CONTENT_LOADING_CHANGED, EVENT_PULL_REQUEST_PROVIDER_CHANGED,
    EVENT_REVIEW_ACTION_CHANGED, EVENT_REVIEW_FILE_GROUPS_CHANGED, EVENT_REVIEW_PROGRESS_CHANGED,
    EVENT_REVIEW_SKIP_PATTERNS_CHANGED,
};
pub use github::{GithubLimits, GithubPullRequestsHandle, GithubPullRequestsState};
pub use proxy::ProxyConfigView;
pub use pull_request_content_images::{ContentImageFailure, PullRequestContentImageOutcome};
pub use pull_request_detail::{
    ConversationEntry, DiffSide, FileLines, FileReadFailure, FileTextOutcome, ImageSide,
    ImageVersions, PullRequestCheck, PullRequestCheckState, PullRequestComment, PullRequestCommit,
    PullRequestCommitsOutcome, PullRequestDetail, PullRequestDetailOutcome, PullRequestFileOutcome,
    PullRequestFileTextOutcome, PullRequestImageOutcome, PullRequestKey, PullRequestReference,
    ReviewState, ReviewThread,
};
pub use pull_request_links::{
    LinkedPullRequest, LinkedWorktree, PullRequestLinks, PullRequestRepositories, PullRequestRole,
    PullRequestWorktrees, WorktreePullRequests,
};
pub use pull_requests::{ChecksState, PullRequestSummary, PullRequestsStatus, ReviewSummary};
pub use quota::{ClaudeQuotaState, QuotaHandle, QuotaStatus, QuotaWindow, ScopedQuotaWindow};
pub use review_action_store::{
    ActionAuthorisationStamp, ActionDocuments, ActionDraft, ActionOperation, ActionStoreFailure,
    ReviewActionStore,
};
pub use review_actions::{
    BlockedReason, CommitBasis, DraftItem, LedgerEntry, LedgerOutcome, LedgerStep, OperationPhase,
    PartialResult, ReviewActionState, ReviewCapability, ReviewCapabilityName, ReviewDecision,
    ReviewDraft, ReviewOperationState, ReviewReceipt,
};
pub use review_groups::{
    FileGroupsOutcome, GroupError, RepositoryFileGroups, ReviewFileGroup, ReviewFileGroups,
};
pub use review_progress::{FileReviewProgress, FileReviewState, ReviewProgress, SkipReason};
pub use review_skip::{PatternError, ReviewSkipPatterns, SkipPatternsOutcome};
pub use service::{
    row_key_for_workspace, AppService, ArtifactRead, IdentityInfo, LinkResolution,
    DASHBOARD_HEATMAP_WINDOW_DAYS,
};
pub use settings::{
    AppSettings, Appearance, BitbucketConfig, BitbucketConfigView, ColorScheme, DocumentWidth,
    FileFilter, GithubConfig, GithubConfigView, PrContentLoading, PrContentPreference,
    PullRequestWindowGeometry, ReaderWindowGeometry, SettingsStore, StoredCredentialSource,
    TailscaleConfig, Theme, WebServerConfig, PULL_REQUEST_WINDOW_MIN_HEIGHT,
    PULL_REQUEST_WINDOW_MIN_WIDTH,
};
pub use usage_http::UnavailableReason;
pub use window_title::{sanitize_window_title, WINDOW_TITLE_CAP};
