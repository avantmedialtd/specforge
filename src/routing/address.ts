// Addressable viewing state — the identifier-only value that names what the
// center pane (or the settings / archive overlay) currently shows. See the
// `view-routing` capability spec's *Addressable Viewing State* requirement.
// A settings address names which of the Settings view's groups is shown; the
// width-dependent form of the group navigation is presentation, not address.
//
// An Address carries only stable identifiers (registry slugs, change ids,
// artifact kinds) — never a resolved payload, a derived display label, or an
// absolute filesystem path. It means nothing on its own; `resolve.ts` turns
// one into a render target against the currently loaded `WorkspaceView[]`,
// or, for a pull request, against the providers' flags and snapshots.

import type { SettingsGroup } from "../settingsGroups"
import type { ArtifactReadKind, PullRequestProvider, PullRequestReference } from "../types"

/// Identifies which registered entity a `files`/`artifact` address's scope
/// names: a flat (non-git) workspace by its own registry slug, or a
/// repository by its slug — optionally naming one of its worktree instances,
/// which only a multi-instance change ever needs (*Shortest Unambiguous
/// Address*). Slugs are opaque tokens assigned by `slug.ts`; nothing here is
/// or contains a filesystem path.
export type Scope =
    | { kind: "workspace"; workspace: string }
    | { kind: "repo"; repo: string; instance?: string }

/// A pending archive pre-selection: which registered entity's archive to
/// browse, and the on-disk archive directory name (`<YYYY-MM-DD>-<id>` or a
/// legacy bare id) to open within it. `workspace` never carries a repo
/// `instance`-shaped segment the way an artifact `Scope` can — archived
/// changes carry no per-worktree distinction in the data the frontend reads
/// (`ArchivedChangeSummary`); `worktreeHint` (below) is a narrower, opt-in
/// mechanism for the one case that does need worktree precision.
export interface ArchiveSelection {
    /// Registry slug — resolved against BOTH the flat-workspace and repo
    /// pools by `resolve.ts`, since the `/archive/<workspace>/...` grammar
    /// carries no `w`/`r` prefix to pre-classify it (unlike `files`/
    /// `artifact`), and the codec must decode without workspace data.
    workspace: string
    archiveDir: string
    /// A hash of the exact worktree (see `shortHash`) the address was formed
    /// from, for a repo-scoped selection — never the path itself (*An
    /// address never contains a host path*). `openspec/changes/archive/` is
    /// git-tracked, so a worktree whose checkout hasn't yet merged the
    /// archival commit that just happened in a DIFFERENT worktree of the
    /// same repo (a routine state for a repo archived from inside its own
    /// feature worktrees, per this project's own workflow) would otherwise
    /// silently show an archive listing that doesn't contain the very
    /// change the link named. Re-verified at resolution against the repo's
    /// currently active instances; when none match — the worktree no longer
    /// hosts anything active, e.g. it was a throwaway worktree removed after
    /// merging — resolution falls back to the repo's main worktree rather
    /// than failing outright. Absent for a flat-workspace selection, which
    /// has no worktree concept, and absent when the address was formed
    /// without a known worktree to hint (e.g. picking an archive
    /// disambiguation candidate).
    worktreeHint?: string
}

export type Address =
    | { kind: "home" }
    /// The Settings view at one of its groups. Always carries a group — the
    /// bare `/settings` path decodes to the default one — so there is exactly
    /// one address per group and nothing to normalise when comparing them.
    | { kind: "settings"; group: SettingsGroup }
    | { kind: "archive"; selection: ArchiveSelection | null }
    | { kind: "files"; scope: Scope }
    /// One markdown file beneath a browse root. `path` is root-relative and
    /// forward-slash separated — never a host path, in keeping with *An
    /// address never contains a host path*. A repo-scoped file address always
    /// names the repository's MAIN worktree and carries no `instance`, exactly
    /// as the `files` address it refines does.
    | { kind: "file"; scope: Scope; path: string }
    | {
          kind: "artifact"
          scope: Scope
          changeId: string
          artifactKind: ArtifactReadKind
          /// Present iff `artifactKind === "spec"`.
          capability?: string
      }
    /// One pull request, by its reference and nothing else (`view-routing`:
    /// *Pull-Request Addresses*): no web URL, title or detail, and nothing
    /// chosen inside the view, such as the selected file or the diff layout.
    /// `owner` (a GitHub owner, or a BitBucket workspace) and `repo` are the
    /// provider's names, never registry slugs, so a pull request linked to a
    /// worktree is still named without that worktree's path.
    | {
          kind: "pullRequest"
          provider: PullRequestProvider
          owner: string
          repo: string
          number: number
      }

/// A pull-request address on its own.
export type PullRequestAddress = Extract<Address, { kind: "pullRequest" }>

/// The reference a pull-request address names, as every pull-request command
/// takes it: the address without its `kind`.
export function referenceOf(address: PullRequestAddress): PullRequestReference {
    return {
        provider: address.provider,
        owner: address.owner,
        repo: address.repo,
        number: address.number,
    }
}

/// Whether two references name the same pull request: equal providers and
/// numbers, and owners and repositories equal ignoring ASCII case, as
/// `openspec-app` compares them. Only `A`–`Z` fold, so `Acme/API` is
/// `acme/api` while `Ä` and `ä` stay different (`view-routing`: *Pull-Request
/// Addresses*, whose `lower` maps those 26 letters and nothing else).
export function sameReference(a: PullRequestReference, b: PullRequestReference): boolean {
    return (
        a.provider === b.provider &&
        a.number === b.number &&
        asciiLower(a.owner) === asciiLower(b.owner) &&
        asciiLower(a.repo) === asciiLower(b.repo)
    )
}

/// `text` with its ASCII letters lowered and nothing else: the fold
/// `sameReference` compares under, for anything keyed the same way.
export function asciiLower(text: string): string {
    return text.replace(/[A-Z]+/g, (run) => run.toLowerCase())
}

/// The outcome of decoding a path that does not match the Address grammar —
/// never a partially-populated `Address` (*Address and URL Round-Trip
/// Through a Pure Codec*). Carries a `kind` discriminant like every `Address`
/// variant, so callers can switch on one union covering both.
export interface Unresolvable {
    kind: "unresolvable"
}

export const UNRESOLVABLE: Unresolvable = { kind: "unresolvable" }
