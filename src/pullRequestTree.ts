// The workspace tree's pull-request model (`pull-requests-in-tree` design D2).
//
// Pull requests are rows of the tree: under the registered repository each
// belongs to, grouped by branch beside that branch's changes, and under an
// "Other repositories" section when no registered repository claims them.
// Which repository a row goes under, which branch group it joins, the order of
// groups and rows, a row's node id and
// reveal path, and what the providers have to say beneath the tree are all
// decided here, as pure functions; `WorkspaceTree.tsx` only renders the result.
// JSX is not exercised by `bun test` and a frontend-only diff skips the
// mutation gate, so `pullRequestTree.test.ts` is the only coverage these
// decisions get.
//
// Nothing here depends on a pull request's updated time, so a provider refresh
// never moves a row.

import { defaultInstanceFor, worktreeBasename } from "./changeNavigation"
import { worktreesForPullRequest } from "./pullRequestLinks"
import { pullRequestAddressFor } from "./pullRequestOpen"
import { updateKey, updateReason } from "./pullRequestUpdates"
import {
    checksLabel,
    checksWash,
    CERTIFICATE_HINT,
    PROVIDER_MESSAGES,
    unavailableReasonText,
    type PullRequestSnapshot,
} from "./pullRequestSnapshot"
import { PROVIDER_NAMES } from "./pullRequestView"
import { asciiLower, sameReference, type PullRequestAddress } from "./routing/address"
import { repoId as repositoryRowId } from "./treeNodeIds"
import type {
    LogicalChange,
    PullRequestLinks,
    PullRequestProvider,
    PullRequestRole,
    PullRequestSummary,
    RepoView,
    UnavailableReason,
    WorkspaceView,
} from "./types"

// ---- The rows ------------------------------------------------------------

/// One pull request as the tree lists it: the provider's row, which provider
/// and which of its lists it came from, and whether that list is one kept from
/// an earlier refresh.
export interface TreePullRequest {
    provider: PullRequestProvider
    role: PullRequestRole
    row: PullRequestSummary
    stale: boolean
    update?: string
}

/// Every pull request both snapshots list, provider by provider: BitBucket's
/// own, then those awaiting the viewer's review there, then GitHub's in the
/// same order. A snapshot not read yet
/// (`null`), a disabled provider and one with no list (unauthenticated,
/// unavailable) contribute nothing; a stale list contributes its rows, marked.
export function treePullRequests(
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
): TreePullRequest[] {
    return [...snapshotRows(bitbucket), ...snapshotRows(github)]
}

function snapshotRows(tagged: PullRequestSnapshot | null): TreePullRequest[] {
    if (!tagged || tagged.snapshot.status !== "ok") { return [] }
    const { stale } = tagged.snapshot
    const rows = (role: PullRequestRole, list: PullRequestSummary[]): TreePullRequest[] =>
        list.map((row) => ({ provider: tagged.provider, role, row, stale }))
    const authored = tagged.provider === "bitbucket" ? tagged.snapshot.pullRequests : tagged.snapshot.authored
    return [
        ...rows("authored", authored),
        ...rows("reviewRequested", tagged.snapshot.reviewRequested),
    ]
}

/// Give each row the update badge's reason when its baseline (`seen`, kept by
/// `usePullRequestUpdates`) says it changed since the reader last saw it. The
/// rows are `treePullRequests`' own, fresh per call, so they are set in place.
/// Every surface that badges a pull request goes through this, so the tree and
/// the Dashboard's card never disagree about one (`spec-browser`:
/// *Pull-Request Update Badges*).
export function markUpdates(rows: TreePullRequest[], seen: ReadonlyMap<string, string>): void {
    for (const pr of rows) {
        const key = updateKey(pr.provider, pr.row)
        const reason = key && updateReason(seen.get(key), pr.row)
        if (reason) { pr.update = reason }
    }
}

/// How a row awaiting the viewer's review names its author: GitHub's login
/// as a mention, BitBucket's display name as it is, since a display name is
/// no handle. `null` when the row names no author.
export function authorLabel(pr: TreePullRequest): string | null {
    const { author } = pr.row
    if (!author) { return null }
    return pr.provider === "github" ? `@${author}` : author
}

// ---- Placement -----------------------------------------------------------

/// One registered repository's pull requests, in `treePullRequests` order.
export interface RepositoryPullRequests {
    repoId: string
    pullRequests: TreePullRequest[]
}

/// Where every pull request is listed. `repositories` has one entry per
/// repository view, in `views` order and empty lists included, so an entry
/// keeps its position (and, through structural sharing, its identity) while
/// another repository's rows change.
export interface PullRequestPlacement {
    repositories: RepositoryPullRequests[]
    /// The pull requests no registered repository claims.
    other: TreePullRequest[]
}

/// Place each pull request under EVERY registered repository the links
/// snapshot says it belongs to (`PullRequestLinks.repositories`, keyed by web
/// URL), and in `other` when it belongs to none that is among `views`. A flat
/// workspace takes none: it has no remote to belong to.
///
/// The links name every pull request they were joined from, with no
/// repository for one that belongs nowhere. A pull request they do not name
/// yet is therefore one a newer snapshot lists and the links have not caught
/// up with: it is HELD, placed nowhere, until they do. The snapshot and the
/// links are two reads that land in either order, and placing such a row at
/// once would flash it under "Other repositories" (and pull a reveal there)
/// before moving it to its repository. A row without a web URL has no key to
/// wait on and goes to `other` at once.
///
/// `links` is `null` until the views and the links have both been read. Until
/// then nothing is placed anywhere, for the same reason.
///
/// Each list is ordered by provider, repository and number, never by the
/// snapshot's newest-first order: structural sharing matches lists by
/// position, so an order that activity reshuffles would hand every row
/// between a pull request's old and new places a new identity.
export function placePullRequests(
    views: WorkspaceView[],
    pullRequests: TreePullRequest[],
    links: PullRequestLinks | null,
): PullRequestPlacement {
    const repositories: RepositoryPullRequests[] = []
    const byRepo = new Map<string, TreePullRequest[]>()
    for (const view of views) {
        if (view.kind !== "repo") { continue }
        const entry: RepositoryPullRequests = { repoId: view.repoId, pullRequests: [] }
        repositories.push(entry)
        byRepo.set(view.repoId, entry.pullRequests)
    }
    const other: TreePullRequest[] = []
    if (links === null) { return { repositories, other } }

    const membership = new Map(links.repositories.map((entry) => [entry.url, entry.repoIds]))
    for (const pr of [...pullRequests].sort(byPlacementOrder)) {
        // The empty URL is no key: a row without a web URL belongs nowhere.
        const repoIds = pr.row.url === "" ? [] : membership.get(pr.row.url)
        // Not joined yet: held until the links name it.
        if (repoIds === undefined) { continue }
        let placed = false
        for (const id of repoIds) {
            const list = byRepo.get(id)
            if (list && !list.includes(pr)) {
                list.push(pr)
                placed = true
            }
        }
        if (!placed) { other.push(pr) }
    }
    return { repositories, other }
}

/// The order of a placement's lists: provider, then repository ignoring ASCII
/// case, then number. Nothing a refresh routinely changes.
function byPlacementOrder(a: TreePullRequest, b: TreePullRequest): number {
    const left = asciiLower(a.row.repoFullName)
    const right = asciiLower(b.row.repoFullName)
    return (
        PROVIDER_ORDER[a.provider] - PROVIDER_ORDER[b.provider] ||
        compareText(left, right) ||
        a.row.id - b.row.id
    )
}

// ---- Branch groups -------------------------------------------------------

/// One branch's rows inside a repository: its changes, then its pull requests.
/// Never a tree level of its own: a labelled group, whose heading is not a row.
export interface BranchGroup {
    /// `wt:<worktree path>` for a checked-out branch, `head:<label>` for one
    /// that is not, so a fork's `main` never merges with the local `main`.
    key: string
    /// The branch, a worktree's folder name when its branch is unknown, or
    /// `owner:branch` for a fork's.
    label: string
    /// Whether this is a tracked worktree's group. A worktree's group and a
    /// not-checked-out one never merge, even under one label.
    checkedOut: boolean
    /// Whether the group is one piece of work drawn as ONE row: a worktree's
    /// group holding exactly one single-instance change and exactly one pull
    /// request that can be opened. `changes[0]` and `pullRequests[0]` are then
    /// the pair, and the group shows no heading (`spec-browser`: *Merged
    /// Change and Pull-Request Row*).
    merged: boolean
    changes: LogicalChange[]
    pullRequests: TreePullRequest[]
}

/// How a pull request's head branch is named where it is not checked out: the
/// branch, or `owner:branch` when it comes from another repository than the
/// one it targets (a fork), as GitHub writes it. A head repository the
/// provider no longer reports (a deleted fork) is named by its branch alone.
export function headBranchLabel(
    row: Pick<PullRequestSummary, "repoFullName" | "sourceRepoFullName" | "sourceBranch">,
): string {
    const source = row.sourceRepoFullName
    if (source === "" || asciiLower(source) === asciiLower(row.repoFullName)) {
        return row.sourceBranch
    }
    return `${source.split("/")[0]}:${row.sourceBranch}`
}

const PROVIDER_ORDER: Record<PullRequestProvider, number> = { bitbucket: 0, github: 1 }

/// Code-unit order: the same on every machine, whatever its locale.
function compareText(a: string, b: string): number {
    if (a < b) { return -1 }
    return a > b ? 1 : 0
}

/// A group's pull requests: BitBucket's before GitHub's, then by number. Two
/// repositories' pull requests can share a number, so the repository settles a
/// tie and the order never depends on the order the provider answered in.
function comparePullRequests(a: TreePullRequest, b: TreePullRequest): number {
    return (
        PROVIDER_ORDER[a.provider] - PROVIDER_ORDER[b.provider] ||
        a.row.id - b.row.id ||
        compareText(asciiLower(a.row.repoFullName), asciiLower(b.row.repoFullName))
    )
}

/// Pull-request-only groups: checked-out ones first, each run by label.
function compareGroups(a: BranchGroup, b: BranchGroup): number {
    return (
        Number(b.checkedOut) - Number(a.checkedOut) ||
        compareText(a.label, b.label) ||
        compareText(a.key, b.key)
    )
}

/// Whether a branch group is drawn as one merged row: it is a worktree's
/// group, and what it holds is one change with a single rendered instance and
/// one pull request with an address to open. Anything else keeps a row per
/// change and per pull request: with two of either there is no pair to name,
/// a multi-instance change's row speaks for several worktrees, and a pull
/// request that cannot be opened would leave the merged row nothing to do.
function isMergedGroup(group: BranchGroup): boolean {
    const [change] = group.changes
    const [pr] = group.pullRequests
    return (
        group.checkedOut &&
        group.changes.length === 1 &&
        group.pullRequests.length === 1 &&
        change !== undefined &&
        change.instances.length === 1 &&
        pr !== undefined &&
        pullRequestAddressFor(pr.provider, pr.row) !== null
    )
}

/// A repository's rows, partitioned by branch (design D3).
///
/// - A change goes to the group of its default instance's worktree (the
///   instance a click opens), labelled with that worktree's branch, or its
///   folder name when the branch is unknown. `changes` is the repository's
///   changes in the order the tree lists them, favorites first.
/// - A pull request linked to a worktree of THIS repository goes to that
///   worktree's group: the first such worktree, in the links' order.
/// - Any other pull request goes to a group for its head branch
///   (`headBranchLabel`), marked not checked out.
///
/// Groups hosting a change come first, in the order their first change
/// appears; then pull-request-only groups, checked-out before not, by label.
/// Inside a group the changes keep their order and the pull requests follow,
/// by provider and number.
export function branchGroups(
    repo: Pick<RepoView, "repoId">,
    changes: LogicalChange[],
    pullRequests: TreePullRequest[],
    links: PullRequestLinks | null,
): BranchGroup[] {
    const groups = new Map<string, BranchGroup>()
    const groupFor = (key: string, label: string): BranchGroup => {
        let group = groups.get(key)
        if (!group) {
            group = {
                key,
                label,
                checkedOut: key.startsWith("wt:"),
                merged: false,
                changes: [],
                pullRequests: [],
            }
            groups.set(key, group)
        }
        return group
    }
    const worktreeGroup = (path: string, branch: string | null): BranchGroup =>
        groupFor(`wt:${path}`, branch ?? worktreeBasename(path))
    for (const change of changes) {
        const instance = defaultInstanceFor(change.instances)
        if (!instance) { continue }
        worktreeGroup(instance.worktreePath, instance.branch).changes.push(change)
    }
    for (const pr of pullRequests) {
        const worktree = worktreesForPullRequest(links, pr.row.url).find(
            (linked) => linked.repoId === repo.repoId,
        )
        const head = headBranchLabel(pr.row)
        const group = worktree
            ? worktreeGroup(worktree.worktreePath, worktree.branch)
            : groupFor(`head:${head}`, head)
        group.pullRequests.push(pr)
    }
    // A Map lists its entries in insertion order, and every change's group was
    // inserted before any pull-request-only one.
    const all = [...groups.values()]
    for (const group of all) { group.pullRequests.sort(comparePullRequests) }
    const ordered = [
        ...all.filter((group) => group.changes.length > 0),
        ...all.filter((group) => group.changes.length === 0).sort(compareGroups),
    ]
    for (const group of ordered) { group.merged = isMergedGroup(group) }
    return ordered
}

/// The accessible name of a branch group, which its `role="group"` carries
/// without a visible heading. Under "Other
/// repositories" every group is by definition not checked out, so the phrase
/// is left out there (`sayNotCheckedOut` false).
export function branchGroupName(
    group: Pick<BranchGroup, "label" | "checkedOut">,
    sayNotCheckedOut: boolean,
): string {
    return !group.checkedOut && sayNotCheckedOut ? `${group.label}, not checked out` : group.label
}

// ---- Other repositories --------------------------------------------------

/// One unregistered repository's pull requests: a top-level disclosure row
/// under "Other repositories" (design D6).
export interface OtherRepository {
    /// Its row's node id (`otherRepositoryId`).
    id: string
    provider: PullRequestProvider
    /// `owner/repo`, as its first pull request spells it.
    name: string
    /// Grouped by head branch; every group is not checked out.
    groups: BranchGroup[]
    count: number
}

/// What an unregistered repository is called when its rows name none.
export const UNKNOWN_REPOSITORY = "Unknown repository"

/// The pull requests no registered repository claims, grouped by provider and
/// destination repository (ignoring ASCII case), ordered by repository name
/// and then provider, and inside each by head branch and then as
/// `branchGroups` orders a group's pull requests.
export function otherRepositories(pullRequests: TreePullRequest[]): OtherRepository[] {
    const byId = new Map<string, { first: TreePullRequest; pullRequests: TreePullRequest[] }>()
    for (const pr of pullRequests) {
        const id = otherRepositoryId(pr.provider, pr.row.repoFullName)
        const entry = byId.get(id)
        if (entry) { entry.pullRequests.push(pr) }
        else { byId.set(id, { first: pr, pullRequests: [pr] }) }
    }
    return [...byId]
        .map(([id, entry]): OtherRepository => ({
            id,
            provider: entry.first.provider,
            name: entry.first.row.repoFullName || UNKNOWN_REPOSITORY,
            groups: branchGroups(OTHER_REPOSITORY, [], entry.pullRequests, null),
            count: entry.pullRequests.length,
        }))
        .sort(
            (a, b) =>
                compareText(asciiLower(a.name), asciiLower(b.name)) ||
                PROVIDER_ORDER[a.provider] - PROVIDER_ORDER[b.provider],
        )
}

/// An unregistered repository as `branchGroups` sees it: no worktree to link
/// to and no default branch, so every group is a head-branch group.
const OTHER_REPOSITORY: Pick<RepoView, "repoId"> = {
    repoId: "",
}

// ---- Node ids, selection and reveal --------------------------------------

/// An unregistered repository's row: `other:<provider>:<owner>/<repo>`, the
/// name's ASCII letters lowered.
export function otherRepositoryId(provider: PullRequestProvider, repoFullName: string): string {
    return `other:${provider}:${asciiLower(repoFullName)}`
}

/// A pull request's row: `<container id>/pr:<provider>:<owner>/<repo>#<number>`,
/// the repository's ASCII letters lowered. The container is its repository
/// row's id or its other-repository row's id, so one pull request listed under
/// two repositories has two rows with two ids. A row that names no repository
/// is keyed by its URL instead.
export function pullRequestRowId(
    containerId: string,
    pr: Pick<TreePullRequest, "provider" | "row">,
): string {
    const repository = asciiLower(pr.row.repoFullName || pr.row.url)
    return `${containerId}/pr:${pr.provider}:${repository}#${pr.row.id}`
}

/// The tree's node path for a pull-request address: `[container id, row id]`,
/// or `null` when the tree lists no such pull request. References compare as
/// `sameReference` compares them (owner and repository ignoring ASCII case),
/// and a row without a web URL has no address, so it is never the answer. A
/// pull request listed under several repositories selects its first placement,
/// in `views` order; one under none selects its other-repository row.
export function pullRequestNodePath(
    address: PullRequestAddress,
    placement: PullRequestPlacement,
): string[] | null {
    const names = (pr: TreePullRequest): boolean => {
        const own = pullRequestAddressFor(pr.provider, pr.row)
        return own !== null && sameReference(own, address)
    }
    for (const repository of placement.repositories) {
        const pr = repository.pullRequests.find(names)
        if (pr) {
            const container = repositoryRowId(repository.repoId)
            return [container, pullRequestRowId(container, pr)]
        }
    }
    const pr = placement.other.find(names)
    if (!pr) { return null }
    const container = otherRepositoryId(pr.provider, pr.row.repoFullName)
    return [container, pullRequestRowId(container, pr)]
}

// ---- Wording -------------------------------------------------------------

/// A top-level row's pull-request count in words: its tooltip and accessible
/// name.
export function pullRequestCountLabel(count: number): string {
    return `${count} pull request${count === 1 ? "" : "s"}`
}

/// Whether a pull-request row names the branch it targets on its second line:
/// only when that is not its repository's default branch: a pull request into
/// the default is the expected case, so one into anything else stands out. Under
/// "Other repositories" the default is not known (`null`) and the target is
/// always named. The tooltip names it either way (`pullRequestRowTitle`).
export function showsTargetBranch(
    row: Pick<PullRequestSummary, "destinationBranch">,
    defaultBranch: string | null,
): boolean {
    return row.destinationBranch !== "" && row.destinationBranch !== defaultBranch
}

/// A pull-request row's tooltip: its title in full (the row truncates it), the
/// provider and the whole `owner/repo#number`, the branch it targets (the row
/// leaves the default branch out), that its checks pass or are pending (the
/// row says so with its wash alone), and, for a row with nothing to open, that
/// it cannot be opened.
export function pullRequestRowTitle(pr: Pick<TreePullRequest, "provider" | "row">): string {
    const repository = pr.row.repoFullName || UNKNOWN_REPOSITORY.toLowerCase()
    const lines = [
        pr.row.title,
        `${PROVIDER_NAMES[pr.provider]} pull request ${repository}#${pr.row.id}`,
    ]
    if (pr.row.destinationBranch !== "") {
        lines.push(`Into ${pr.row.destinationBranch}`)
    }
    // The wash that says so has no tooltip of its own, as a build mark has.
    const wash = checksWash(pr.row.checks)
    if (wash) { lines.push(checksLabel(wash)) }
    if (!pullRequestAddressFor(pr.provider, pr.row)) {
        lines.push(
            pr.row.url === ""
                ? "It cannot be opened: its provider gave no web address."
                : "It cannot be opened here.",
        )
    }
    return lines.join("\n")
}

/// A merged row's tooltip: its pull request's, then the branch its heading
/// would have named and the change it also stands for, since the row shows
/// neither on its lines.
export function mergedRowTitle(
    pr: Pick<TreePullRequest, "provider" | "row">,
    branchLabel: string,
    changeName: string,
): string {
    return [pullRequestRowTitle(pr), `Branch ${branchLabel}`, `Change ${changeName}`].join("\n")
}

// ---- Provider notices ----------------------------------------------------

export type TreeNoticeKind = "unauthenticated" | "unavailable" | "stale" | "withheld" | "skipped"

/// One quiet line beneath the tree (design D8).
export interface TreeNotice {
    /// `<provider>:<kind>`: at most one line per condition, per provider.
    key: string
    provider: PullRequestProvider
    kind: TreeNoticeKind
    text: string
    /// More, on request: the line's tooltip. `null` when there is no more.
    title: string | null
    /// Whether the line carries the control that opens Settings › Integrations.
    opensSettings: boolean
}

/// What the providers have to say beneath the tree, BitBucket's lines before
/// GitHub's. A provider that is disabled, not read yet, or enabled with
/// nothing to report has no line; an enabled provider with no open pull
/// request has none either.
export function treeNotices(
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
): TreeNotice[] {
    return [...providerNotices(bitbucket), ...providerNotices(github)]
}

/// One provider's lines, as `treeNotices` lists them: what the Dashboard's
/// "Waiting on you" card says about a provider it could not list in full, in
/// the tree's words.
export function providerNotices(tagged: PullRequestSnapshot | null): TreeNotice[] {
    if (!tagged) { return [] }
    const { provider } = tagged
    const notice = (
        kind: TreeNoticeKind,
        text: string,
        title: string | null = null,
    ): TreeNotice => ({
        key: `${provider}:${kind}`,
        provider,
        kind,
        text,
        title,
        opensSettings: kind === "unauthenticated",
    })
    // Only BitBucket's snapshot says why a refresh failed.
    const reason = tagged.provider === "bitbucket" ? tagged.snapshot.reason : null
    switch (tagged.snapshot.status) {
        case "disabled":
            return []
        case "unauthenticated":
            return [notice("unauthenticated", PROVIDER_MESSAGES[provider].unauthenticated)]
        case "unavailable":
            return [notice("unavailable", unavailableText(provider, reason), certificateHint(reason))]
        case "ok": {
            const notices: TreeNotice[] = []
            if (tagged.snapshot.stale) {
                notices.push(notice("stale", staleText(provider, reason), certificateHint(reason)))
            }
            if (tagged.provider === "github" && tagged.snapshot.withheld > 0) {
                const count = tagged.snapshot.withheld
                notices.push(
                    notice(
                        "withheld",
                        `${count} result${count === 1 ? "" : "s"} withheld by GitHub`,
                        WITHHELD_HINT,
                    ),
                )
            }
            if (tagged.provider === "bitbucket" && tagged.snapshot.skippedWorkspaces.length > 0) {
                const skipped = tagged.snapshot.skippedWorkspaces
                notices.push(
                    notice(
                        "skipped",
                        `${skipped.length} BitBucket workspace${skipped.length === 1 ? "" : "s"} skipped`,
                        `Skipped (no access): ${skipped.join(", ")}`,
                    ),
                )
            }
            return notices
        }
    }
}

/// Why GitHub withholds a result: the withheld line's tooltip.
export const WITHHELD_HINT =
    "An organisation may require the token to be authorised for single sign-on, " +
    "and a fine-grained token sees only the one account or organisation it was " +
    "created for."

function unavailableText(provider: PullRequestProvider, reason: UnavailableReason | null): string {
    return reason
        ? `${PROVIDER_NAMES[provider]} is unavailable: ${unavailableReasonText(reason)}`
        : PROVIDER_MESSAGES[provider].unavailable
}

/// GitHub keeps two lists, so it says "lists".
function staleText(provider: PullRequestProvider, reason: UnavailableReason | null): string {
    const kept = provider === "github" ? "Showing the last lists" : "Showing the last list"
    return reason
        ? `${kept} — ${unavailableText(provider, reason)}`
        : `${kept} — ${PROVIDER_NAMES[provider]} could not be reached.`
}

function certificateHint(reason: UnavailableReason | null): string | null {
    return reason?.kind === "certificateUntrusted" ? CERTIFICATE_HINT : null
}

// ---- The whole model -----------------------------------------------------

/// Everything the tree renders about pull requests, built in one pass so
/// `WorkspaceTree` can hand it through `shareStructure`: an unchanged provider
/// refresh then keeps every part's identity and re-renders no row, and one
/// that changes a row re-renders that row's repository alone.
export interface PullRequestTreeModel {
    repositories: RepositoryPullRequests[]
    other: OtherRepository[]
    notices: TreeNotice[]
}

export function pullRequestTreeModel(
    views: WorkspaceView[],
    bitbucket: PullRequestSnapshot | null,
    github: PullRequestSnapshot | null,
    links: PullRequestLinks | null,
    seen?: ReadonlyMap<string, string>,
): PullRequestTreeModel {
    const rows = treePullRequests(bitbucket, github)
    if (seen) { markUpdates(rows, seen) }
    const placement = placePullRequests(views, rows, links)
    return {
        repositories: placement.repositories,
        other: otherRepositories(placement.other),
        notices: treeNotices(bitbucket, github),
    }
}
