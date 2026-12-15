// Resolves an Address against the currently loaded WorkspaceView[] into
// exactly what the shell needs to render — or reports why it can't
// (`view-routing`: *Cold-Load Address Resolution*, *Shortest Unambiguous
// Address*). The reverse mapping, `renderTargetToAddress`, lets a tree/rail
// click publish the same Address this module would resolve back to it.
//
// Resolution never reads an artifact or lists a directory for an unresolved
// slug — every outcome below is computed purely from the already-loaded
// `WorkspaceView[]` (an *Unknown slug reads nothing* — the same closed-set
// guarantee the `view-routing` capability's *Workspace Identity Is a
// Registry Slug* requirement makes for slugs generally).
//
// A pull-request address is the exception: it names a provider's repository
// rather than a registered one, so `resolvePullRequestAddress` resolves it
// against the providers' enabled flags and snapshots instead, and no outcome
// of it depends on what is registered.

import { pullRequestAddressFor } from "../pullRequestOpen"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import { SETTINGS_GROUPS, type SettingsGroup } from "../settingsGroups"
import type {
    ArtifactReadKind,
    ArtifactRenderTarget,
    ChangeData,
    ChangeInstance,
    FilesRenderTarget,
    PullRequestProvider,
    PullRequestSummary,
    RegisteredWorkspace,
    RenderTarget,
    WorkspaceView,
} from "../types"
import { matchParkedSlug } from "../workspaceRows"
import type { Address, ArchiveSelection, PullRequestAddress, Scope } from "./address"
import { sameReference } from "./address"
import { archiveSlugFor, instanceToken, matchInstance, matchSlug, scopeFor, shortHash } from "./slug"

/// What the resolved address means for the shell to render — narrower than
/// `RenderTarget` because it also covers the settings/archive overlay panes,
/// which are not render targets at all (there is no `centerTarget` value for
/// "settings is open" today, and this change does not invent one).
export type ResolvedView =
    | { kind: "home" }
    | { kind: "settings"; group: SettingsGroup }
    | { kind: "archive"; selection: ResolvedArchiveSelection | null }
    | { kind: "target"; target: RenderTarget }

export interface ResolvedArchiveSelection {
    workspaceUri: string
    archiveDir: string
}

/// One candidate an ambiguous address could mean — a human-presentable label
/// plus the fully-disambiguated Address that names exactly it.
export interface Candidate {
    label: string
    address: Address
}

export type ResolveResult =
    | { status: "resolved"; view: ResolvedView }
    | { status: "ambiguous"; candidates: Candidate[] }
    /// The address names a workspace that IS registered but is disabled, so it
    /// is absent from `views` and has nothing to open — a distinct outcome from
    /// not-found, because parking is reversible and the row is still there
    /// (`view-routing`: *Cold-Load Address Resolution*). At most one entry per
    /// parked top-level row.
    | { status: "disabled"; workspaces: RegisteredWorkspace[] }
    | { status: "notFound" }

const RESOLVED_HOME: ResolveResult = { status: "resolved", view: { kind: "home" } }
/// One shared result per settings group, so resolving the same settings
/// address twice yields the same object — the identity the single
/// `RESOLVED_SETTINGS` constant gave before groups existed.
const RESOLVED_SETTINGS = Object.fromEntries(
    SETTINGS_GROUPS.map((group) => [group, { status: "resolved", view: { kind: "settings", group } }]),
) as Record<SettingsGroup, ResolveResult>
const NOT_FOUND: ResolveResult = { status: "notFound" }

/// `registered` is the UNFILTERED registered listing (`list_workspaces`),
/// consulted only when a workspace token matches no view: it is the sole
/// source that still carries a parked row, so it is what tells "this link's
/// workspace is disabled" apart from "this link names nothing at all". It
/// defaults to empty for callers that only need the resolved/not-resolved
/// distinction (`addressToNodePath`, which reveals nothing for either).
export function resolveAddress(
    address: Address,
    views: WorkspaceView[],
    registered: RegisteredWorkspace[] = [],
): ResolveResult {
    switch (address.kind) {
        case "home":
            return RESOLVED_HOME
        case "settings":
            return RESOLVED_SETTINGS[address.group]
        case "archive":
            return resolveArchive(address.selection, views, registered)
        case "files":
            return resolveFiles(address.scope, views, registered)
        case "file":
            return resolveFiles(address.scope, views, registered, address.path)
        case "artifact":
            return resolveArtifact(address, views, registered)
        // Nothing among the workspaces: `resolvePullRequestAddress` resolves
        // it. So the tree reveals nothing for it, and a reader window shown
        // one reads "Document not found".
        case "pullRequest":
            return NOT_FOUND
    }
}

/// The parked rows `token` could name, as a `disabled` result — or `null` when
/// it names none, leaving the caller's not-found outcome intact. Consulted ONLY
/// where a workspace/repo token matched no view: a change or artifact missing
/// *inside* a resolvable workspace is a genuine miss, not a parked row.
function parkedResult(
    token: string,
    registered: RegisteredWorkspace[],
    kind?: "flat" | "repo",
): ResolveResult | null {
    const parked = matchParkedSlug(token, registered, kind)
    return parked.length > 0 ? { status: "disabled", workspaces: parked } : null
}

// ---- Archive ---------------------------------------------------------

function resolveArchive(
    selection: ArchiveSelection | null,
    views: WorkspaceView[],
    registered: RegisteredWorkspace[],
): ResolveResult {
    if (!selection) {
        return { status: "resolved", view: { kind: "archive", selection: null } }
    }
    // Both pools together, deliberately — see the *archive-style cross-pool
    // lookup* case in `slug.test.ts` and `archiveSlugFor`'s own doc comment.
    // The parked lookup passes no `kind` for the same reason.
    const matches = matchSlug(selection.workspace, views)
    if (matches.length === 0) {
        return parkedResult(selection.workspace, registered) ?? NOT_FOUND
    }
    if (matches.length > 1) {
        return {
            status: "ambiguous",
            candidates: matches.map((v) => ({
                label: candidateLabel(v),
                address: {
                    kind: "archive",
                    selection: {
                        // C1: `archiveSlugFor`, not `scopeFor`/`slugFor` —
                        // those de-duplicate per-kind, so a same-named flat
                        // workspace and repo would each re-encode to the
                        // identical bare slug and the chooser would never
                        // resolve. `worktreeHint` carries forward
                        // unconditionally, same reasoning as B3's
                        // `carryInstance`: harmless if the picked candidate
                        // turns out to be the wrong one (it just won't match
                        // there, and resolution degrades to that
                        // candidate's main worktree).
                        workspace: archiveSlugFor(v, views),
                        archiveDir: selection.archiveDir,
                        worktreeHint: selection.worktreeHint,
                    },
                },
            })),
        }
    }
    const view = matches[0]!
    const workspaceUri =
        view.kind === "repo"
            ? worktreeForHint(view, selection.worktreeHint) ?? view.mainWorktree
            : view.workspace.uri
    return {
        status: "resolved",
        view: { kind: "archive", selection: { workspaceUri, archiveDir: selection.archiveDir } },
    }
}

/// The worktree of `view`'s repository that `hint` names, searched over the
/// repository's TRACKED WORKTREES. `null` when `hint` is absent or names none,
/// leaving the caller's fallback to the repo's main worktree.
///
/// `RepoView.worktrees` is the only pool needed, and it subsumes the two this
/// once also searched. It is built from every registry entry of the repository
/// with no filesystem check (`gather_repo_inputs`), so a repo's active
/// instances — whose paths are those same entries — and its registered folders
/// are both strict subsets of it. Searching them afterwards could only ever
/// re-find something already found.
///
/// The pool matters because of the shape of the case the hint exists for. A
/// `worktreeHint` is minted by the today's-ships feed for the worktree a change
/// was ARCHIVED from, and such a worktree routinely hosts no active change
/// afterwards and was auto-discovered rather than registered by the user — so
/// scanning only active instances, or only `list_workspaces` rows, misses
/// precisely the worktree that holds the change.
///
/// Since the Archive view now lists a repository's archived changes across all
/// of its tracked worktrees, a miss here no longer loses the change; it only
/// picks a different copy to open first.
///
/// The search is restricted to this repository: `shortHash` is a 32-bit token
/// over a bare path with no repository in it, so an unrestricted scan could
/// hand back a wholly unrelated repository's worktree on a collision.
function worktreeForHint(
    view: Extract<WorkspaceView, { kind: "repo" }>,
    hint: string | undefined,
): string | null {
    if (!hint) { return null }
    return view.worktrees.find((wt) => shortHash(wt) === hint) ?? null
}

// ---- Files ---------------------------------------------------------------

/// Resolves both the `files` address (browse root only) and the `file`
/// address (browse root plus a selected document) — they differ by exactly
/// `selectedPath`, and a file address is a `files` address that also names
/// which file, so resolving them separately would duplicate the scope
/// matching, the ambiguity fan-out and the parked-workspace fallback.
function resolveFiles(
    scope: Scope,
    views: WorkspaceView[],
    registered: RegisteredWorkspace[],
    selectedPath?: string,
): ResolveResult {
    const matches = matchScope(scope, views)
    if (matches.length === 0) { return parkedScope(scope, registered) ?? NOT_FOUND }
    if (matches.length > 1) {
        return {
            status: "ambiguous",
            candidates: matches.map((v) => ({
                label: candidateLabel(v),
                address:
                    selectedPath === undefined
                        ? { kind: "files", scope: scopeFor(v, views) }
                        : { kind: "file", scope: scopeFor(v, views), path: selectedPath },
            })),
        }
    }
    const view = matches[0]!
    const target: FilesRenderTarget = {
        kind: "files",
        // A repository-scoped file address names the REPOSITORY, whose listing
        // is pooled across its tracked worktrees; which worktree's copy is
        // rendered is resolved at load time from that listing, not here
        // (`view-routing`: *File Addresses*). Naming the main worktree instead
        // would report not found for a file that exists only in a feature
        // worktree, which is the case the union exists for.
        root: view.kind === "repo" ? view.repoId : view.workspace.uri,
        ...(selectedPath !== undefined ? { selectedPath } : {}),
    }
    return { status: "resolved", view: { kind: "target", target } }
}

// ---- Artifact --------------------------------------------------------

function resolveArtifact(
    address: Extract<Address, { kind: "artifact" }>,
    views: WorkspaceView[],
    registered: RegisteredWorkspace[],
): ResolveResult {
    const matches = matchScope(address.scope, views)
    if (matches.length === 0) { return parkedScope(address.scope, registered) ?? NOT_FOUND }
    if (matches.length > 1) {
        return {
            status: "ambiguous",
            candidates: matches.map((v) => ({
                label: candidateLabel(v),
                address: { ...address, scope: carryInstance(address.scope, scopeFor(v, views)) },
            })),
        }
    }
    const view = matches[0]!
    return view.kind === "repo" ? resolveRepoArtifact(view, address) : resolveFlatArtifact(view, address)
}

/// Preserve an ORIGINAL repo-scoped instance token onto a freshly-resolved
/// scope candidate (B3: a scope-level collision — e.g. a second repo
/// registered under the same slug — must not also discard an instance the
/// original address already named exactly; `scopeFor` never emits one on
/// its own, so a candidate rebuilt only from it silently forces a second,
/// spurious instance chooser for a worktree the link had already picked).
/// If the picked candidate isn't actually the repo the instance token was
/// computed against, `matchInstance` simply won't find it there and
/// resolution reports not-found — an honest outcome for having picked the
/// wrong scope candidate, not a second guess.
function carryInstance(original: Scope, resolved: Scope): Scope {
    return original.kind === "repo" && original.instance !== undefined && resolved.kind === "repo"
        ? { ...resolved, instance: original.instance }
        : resolved
}

function resolveFlatArtifact(
    view: Extract<WorkspaceView, { kind: "flat" }>,
    address: Extract<Address, { kind: "artifact" }>,
): ResolveResult {
    const change = view.changes.find((c) => c.changeId === address.changeId)
    if (!change) { return NOT_FOUND }
    if (!artifactPresent(change, address.artifactKind, address.capability)) { return NOT_FOUND }
    return targetResult({
        kind: "artifact",
        workspace: view.workspace.uri,
        changeId: change.changeId,
        artifactKind: address.artifactKind,
        capability: address.capability,
    })
}

function resolveRepoArtifact(
    view: Extract<WorkspaceView, { kind: "repo" }>,
    address: Extract<Address, { kind: "artifact" }>,
): ResolveResult {
    const lc = view.active.find((l) => l.name === address.changeId)
    if (!lc) { return NOT_FOUND }

    const scope = address.scope
    const instanceTok = scope.kind === "repo" ? scope.instance : undefined

    if (instanceTok === undefined) {
        if (lc.instances.length === 0) { return NOT_FOUND }
        if (lc.instances.length === 1) {
            return resolveInstance(lc.instances[0]!, address)
        }
        // No instance named, but more than one now exists — ambiguous (*A
        // multi-instance change names its instance* / *An address that has
        // become ambiguous presents a choice*), one candidate per instance.
        return {
            status: "ambiguous",
            candidates: lc.instances.map((inst) => ({
                label: instanceLabel(inst),
                address: {
                    ...address,
                    scope: { ...scope, instance: instanceToken(inst.worktreePath, lc.instances) },
                },
            })),
        }
    }

    const inst = matchInstance(instanceTok, lc.instances)
    if (!inst) { return NOT_FOUND }
    return resolveInstance(inst, address)
}

function resolveInstance(
    inst: ChangeInstance,
    address: Extract<Address, { kind: "artifact" }>,
): ResolveResult {
    if (!artifactPresent(inst.change, address.artifactKind, address.capability)) { return NOT_FOUND }
    return targetResult({
        kind: "artifact",
        workspace: inst.worktreePath,
        changeId: inst.change.changeId,
        artifactKind: address.artifactKind,
        capability: address.capability,
    })
}

function targetResult(target: ArtifactRenderTarget): ResolveResult {
    return { status: "resolved", view: { kind: "target", target } }
}

/// Whether `change` actually has the artifact `kind` (`capability` too, for
/// a spec) on disk — an address naming a present workspace/change but a
/// missing artifact is treated as not-found rather than handed to the detail
/// pane to fail loudly on.
function artifactPresent(change: ChangeData, kind: ArtifactReadKind, capability?: string): boolean {
    switch (kind) {
        case "proposal":
            return change.artifacts.proposal
        case "design":
            return change.artifacts.design
        case "tasks":
            return change.artifacts.tasks
        case "spec":
            return capability !== undefined && change.artifacts.specs.includes(capability)
    }
}

// ---- Pull requests -----------------------------------------------------

/// Each provider's enabled flag, as the resolving root last read it from
/// `get_github_config` / `get_bitbucket_config` and kept it current from the
/// `pull-request-provider-changed` notice; `null` until it is first read.
export type PullRequestProviderFlags = Record<PullRequestProvider, boolean | null>

/// Each provider's pull-request snapshot, as the resolving root last read it
/// (`usePullRequestSnapshot`), under its own provider's key; `null` until it
/// is first read.
export type PullRequestSnapshots = Record<PullRequestProvider, PullRequestSnapshot | null>

/// What a pull-request address resolves to: the first of these, in this order,
/// whose condition holds for the address's own provider (`view-routing`:
/// *Pull-Request Addresses*, *Cold-Load Address Resolution*). Exactly one is
/// reached for any flag and snapshot, and none presents a choice.
export type PullRequestResolution =
    /// The flag or the snapshot is not read yet, or the provider is enabled
    /// and its first poll is still running: "Loading…", never the home
    /// surface.
    | { status: "pending" }
    /// The provider's configuration says it is off.
    | { status: "providerOff" }
    /// The provider's list could not be read, and `reason` says why.
    | { status: "unavailable"; reason: "unauthenticated" | "unavailable" }
    /// The list holds the pull request. `address` is its canonical spelling,
    /// the row's, which replaces a case variant in place.
    | { status: "listed"; row: PullRequestSummary; address: PullRequestAddress }
    /// No row with a web URL names it: the view asks the service for a
    /// cached detail, which shows marked "no longer listed" when there is one.
    | { status: "notListed" }

const PENDING: PullRequestResolution = { status: "pending" }
const PROVIDER_OFF: PullRequestResolution = { status: "providerOff" }
const NOT_LISTED: PullRequestResolution = { status: "notListed" }

/// Resolve a pull-request address against the flags and snapshots a root last
/// read. Pure: it builds no URL and sends no request, so a pull request no
/// list holds is never fetched from here.
export function resolvePullRequestAddress(
    address: PullRequestAddress,
    flags: PullRequestProviderFlags,
    snapshots: PullRequestSnapshots,
): PullRequestResolution {
    const enabled = flags[address.provider]
    const tagged = snapshots[address.provider]
    if (enabled === null || tagged === null) { return PENDING }
    // Only the flag says off. Every snapshot reads `disabled` from startup
    // until its first poll completes, so an enabled provider whose snapshot
    // still reads it is pending, not off.
    if (!enabled) { return PROVIDER_OFF }
    const status = tagged.snapshot.status
    if (status === "disabled") { return PENDING }
    if (status === "unauthenticated" || status === "unavailable") {
        return { status: "unavailable", reason: status }
    }
    // A stale list keeps its rows, so it still resolves; a row without a URL
    // never does, since `pullRequestAddressFor` builds it no address.
    for (const row of listedRows(tagged)) {
        const canonical = pullRequestAddressFor(address.provider, row)
        if (canonical && sameReference(canonical, address)) {
            return { status: "listed", row, address: canonical }
        }
    }
    return NOT_LISTED
}

/// Every row a provider lists: both of its lists, the account's own and those
/// awaiting its review.
function listedRows(tagged: PullRequestSnapshot): PullRequestSummary[] {
    const authored = tagged.provider === "github" ? tagged.snapshot.authored : tagged.snapshot.pullRequests
    return [...authored, ...tagged.snapshot.reviewRequested]
}

// ---- Shared helpers --------------------------------------------------

function matchScope(scope: Scope, views: WorkspaceView[]): WorkspaceView[] {
    return scope.kind === "workspace"
        ? matchSlug(scope.workspace, views, "flat")
        : matchSlug(scope.repo, views, "repo")
}

/// `parkedResult` for a scope — same pool split as `matchScope`, so a `/w/`
/// token never resolves to a parked repository or vice versa.
function parkedScope(scope: Scope, registered: RegisteredWorkspace[]): ResolveResult | null {
    return scope.kind === "workspace"
        ? parkedResult(scope.workspace, registered, "flat")
        : parkedResult(scope.repo, registered, "repo")
}

function candidateLabel(view: WorkspaceView): string {
    const name = view.kind === "repo" ? (view.displayName ?? view.name) : (view.displayName ?? view.workspace.name)
    const detail = view.kind === "repo" ? view.mainWorktree : view.workspace.uri
    return `${name} (${detail})`
}

function instanceLabel(inst: ChangeInstance): string {
    return inst.branch ?? basename(inst.worktreePath) ?? inst.worktreePath
}

function basename(path: string): string | null {
    const parts = path.split("/").filter(Boolean)
    return parts.length > 0 ? parts[parts.length - 1]! : null
}

// ---- Reverse mapping: click -> Address --------------------------------

/// The Address a tree/rail selection's RenderTarget would resolve back to —
/// `null` for a target that has none (`CommitRenderTarget`; see design.md's
/// *Normalize FilesRenderTarget now, leave CommitRenderTarget alone*, and the
/// `view-routing` *Addressable Viewing State* requirement's carve-out for
/// nodes that render nothing of their own).
export function renderTargetToAddress(target: RenderTarget, views: WorkspaceView[]): Address | null {
    switch (target.kind) {
        case "dashboard":
            return { kind: "home" }
        case "commit":
            return null
        case "files": {
            const view = findViewByRoot(target.root, views)
            if (!view) { return null }
            const scope = scopeFor(view, views)
            return target.selectedPath === undefined
                ? { kind: "files", scope }
                : { kind: "file", scope, path: target.selectedPath }
        }
        case "artifact": {
            const found = findWorkspaceMatch(target.workspace, views, target.changeId)
            if (!found) { return null }
            const baseScope = scopeFor(found.view, views)
            const scope: Scope =
                baseScope.kind === "repo" && found.instances && found.instances.length > 1
                    ? { ...baseScope, instance: instanceToken(target.workspace, found.instances) }
                    : baseScope
            return {
                kind: "artifact",
                scope,
                changeId: target.changeId,
                artifactKind: target.artifactKind,
                ...(target.capability !== undefined ? { capability: target.capability } : {}),
            }
        }
    }
}

export interface WorkspaceMatch {
    view: WorkspaceView
    /// Populated only for a repo-hosted match: the owning logical change's
    /// name (`logicalChangeId`'s second argument in `WorkspaceTree.tsx`, which
    /// is what its change row is keyed by) and its sibling instances, for
    /// `instanceToken` to disambiguate against.
    logicalChangeName?: string
    instances?: ChangeInstance[]
}

/// The view whose flat-workspace uri, repository identifier, or repo
/// main-worktree equals `root` — what a `files` RenderTarget's `root` (or a
/// `files`/`archive` Address's resolved scope) points at.
///
/// A `files` target's root is now a repository IDENTIFIER for a Repo group,
/// because the browse root is the repository rather than one of its worktrees.
/// The main-worktree arm is kept alongside it because this lookup does double
/// duty: it is also how an ARTIFACT's `workspace` — a real worktree path — is
/// mapped back to a view for labelling. The two never collide (a repository
/// identifier is a `.git` directory inside the worktree that names it), so
/// matching both keeps the label lookup working without widening what a browse
/// root may be.
export function findViewByRoot(root: string, views: WorkspaceView[]): WorkspaceView | null {
    for (const view of views) {
        if (view.kind === "flat" && view.workspace.uri === root) { return view }
        if (view.kind === "repo" && (view.repoId === root || view.mainWorktree === root))
            { return view }
    }
    return null
}

/// The view (and, for a repo, the owning logical change) whose worktree
/// equals `workspaceUri` — a flat workspace's own uri, or one instance's
/// `worktreePath` among a repo's active changes.
///
/// `changeId`, when given, restricts the search to the logical change named
/// by it — required whenever the caller actually needs the right one back.
/// A single worktree can simultaneously host more than one active change
/// (e.g. two different `openspec/changes/<id>/` directories both checked
/// out in the same main worktree, with no separate worktree for either) —
/// without `changeId`, this would silently return whichever logical change
/// happens to be first, which is only safe when the caller (like
/// `repoIdForTarget`) only reads `.view` from the result, never
/// `.logicalChangeName`/`.instances` (B2: a caller that DOES read those,
/// resolved for one change, previously got another's, producing a node id
/// that matches no real row and a reveal that force-opens the wrong
/// change's subtree entirely).
export function findWorkspaceMatch(
    workspaceUri: string,
    views: WorkspaceView[],
    changeId?: string,
): WorkspaceMatch | null {
    for (const view of views) {
        if (view.kind === "flat" && view.workspace.uri === workspaceUri) {
            return { view }
        }
        if (view.kind === "repo") {
            for (const lc of view.active) {
                if (changeId !== undefined && lc.name !== changeId) { continue }
                for (const inst of lc.instances) {
                    if (inst.worktreePath === workspaceUri) {
                        return { view, logicalChangeName: lc.name, instances: lc.instances }
                    }
                }
            }
        }
    }
    return null
}
