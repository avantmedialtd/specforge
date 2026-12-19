// The workspace tree's filter: which of its rows a typed query keeps.
//
// A pure narrowing of what the tree was already going to render. It changes no
// order and no grouping: a repository's branch groups are built from all of
// its rows and narrowed afterwards (`filterGroups`), so the tree a query
// leaves is the unfiltered tree with rows missing, and clearing the query puts
// every row back where it was.

import { defaultInstanceFor } from "./changeNavigation"
import { stripInlineMarkdown } from "./markdown"
import { authorLabel, type BranchGroup, type OtherRepository, type TreePullRequest } from "./pullRequestTree"
import type { ChangeData, LogicalChange, WorkspaceView } from "./types"

/// A query as it is matched: trimmed, in lower case. Empty means no filter.
export function normalizeQuery(query: string): string {
    return query.trim().toLowerCase()
}

function has(text: string | null | undefined, needle: string): boolean {
    return text != null && text.toLowerCase().includes(needle)
}

/// A change matches by its name or its title, as the row shows the title:
/// with its inline markdown stripped.
export function changeMatches(name: string, change: ChangeData | undefined, needle: string): boolean {
    return has(name, needle) || (change?.title != null && has(stripInlineMarkdown(change.title), needle))
}

export function logicalChangeMatches(logical: LogicalChange, needle: string): boolean {
    return changeMatches(logical.name, defaultInstanceFor(logical.instances)?.change, needle)
}

/// A pull request matches by its title, its number (with or without the `#`),
/// its author (as the row writes it, or bare) or its head branch.
export function pullRequestMatches(pr: TreePullRequest, needle: string): boolean {
    const { row } = pr
    return (
        has(row.title, needle) ||
        has(`#${row.id}`, needle) ||
        has(row.author, needle) ||
        has(authorLabel(pr), needle) ||
        has(row.sourceBranch, needle)
    )
}

/// Branch groups narrowed to the rows that match, in the order they had. A
/// group left with nothing is dropped. A merged group that loses its change
/// or its pull request is no longer one piece of work in one row: the row
/// that is left is drawn as itself.
export function filterGroups(groups: BranchGroup[], needle: string): BranchGroup[] {
    const kept: BranchGroup[] = []
    for (const group of groups) {
        const changes = group.changes.filter((logical) => logicalChangeMatches(logical, needle))
        const pullRequests = group.pullRequests.filter((pr) => pullRequestMatches(pr, needle))
        if (changes.length === 0 && pullRequests.length === 0) { continue }
        kept.push({
            ...group,
            changes,
            pullRequests,
            merged: group.merged && changes.length === 1 && pullRequests.length === 1,
        })
    }
    return kept
}

/// What a top-level row is called, as the tree labels it.
function viewName(view: WorkspaceView): string {
    return view.displayName ?? (view.kind === "repo" ? view.name : view.workspace.name)
}

/// One top-level row a query keeps. `needle` is what narrows the rows beneath
/// it; `null` when the row's own name matched, which keeps them all.
export interface FilteredView {
    view: WorkspaceView
    needle: string | null
}

export interface FilteredTree {
    views: FilteredView[]
    other: OtherRepository[]
}

/// The tree under `needle` (a `normalizeQuery` result, not empty).
///
/// A top-level row whose name matches keeps every row beneath it: the reader
/// asked for the repository. Otherwise it is kept only while a change or a
/// pull request beneath it matches, and narrows its rows by the needle. The
/// views are handed back as they came, so a memoized node keeps its props.
export function filterTree(
    views: WorkspaceView[],
    pullRequests: ReadonlyMap<string, TreePullRequest[]>,
    other: OtherRepository[],
    needle: string,
): FilteredTree {
    const kept: FilteredTree = { views: [], other: [] }
    for (const view of views) {
        if (has(viewName(view), needle)) {
            kept.views.push({ view, needle: null })
        } else if (
            view.kind === "flat"
                ? view.changes.some((change) => changeMatches(change.changeId, change, needle))
                : view.active.some((logical) => logicalChangeMatches(logical, needle)) ||
                  (pullRequests.get(view.repoId) ?? []).some((pr) => pullRequestMatches(pr, needle))
        ) {
            kept.views.push({ view, needle })
        }
    }
    for (const repository of other) {
        if (has(repository.name, needle)) {
            kept.other.push(repository)
            continue
        }
        const groups = filterGroups(repository.groups, needle)
        if (groups.length > 0) {
            kept.other.push({
                ...repository,
                groups,
                count: groups.reduce((sum, group) => sum + group.pullRequests.length, 0),
            })
        }
    }
    return kept
}
