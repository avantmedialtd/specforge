/// How the Settings view edits the review file groups (`pull-request-viewer`:
/// *Review File Groups*): per repository, one name field per group, a pattern list under it
/// edited as the skip patterns are (`skipPatterns.ts`), controls that move a
/// group up or down its list, and an empty field that adds a group. Every commit and removal stores the whole list. Whether
/// a list is accepted is the service's to say, never this module's: names and
/// patterns are validated and matched in Rust alone. Kept pure for the reason
/// `settingsFields.ts` gives.

import type { GroupError, PullRequestProvider, RepositoryFileGroups, ReviewFileGroup } from "./types"

/// The name the groups of a pull request's repository are stored under:
/// `provider/owner/repo` in lower case, as the service folds it.
export function repositoryKey(provider: PullRequestProvider, repoFullName: string): string {
    return `${provider}/${repoFullName}`.toLowerCase()
}

/// A repository's name as Settings shows it: `owner/repo`, then its host.
export function repositoryLabel(repository: string): string {
    const [provider, ...rest] = repository.split("/")
    return `${rest.join("/")} · ${hostName(provider)}`
}

/// A provider's name as its host spells it, or the name as given.
function hostName(provider: string): string {
    if (provider.toLowerCase() === "github") { return "GitHub" }
    if (provider.toLowerCase() === "bitbucket") { return "BitBucket" }
    return provider
}

const sameRepository = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()

/// `held` with `repository`'s groups replaced by a list just stored, which
/// holds nothing in error. A repository already listed keeps its place, and
/// its block even when left with no groups, so the reader can add one
/// again; one not listed is added last, unless it has no groups to show.
export function withRepositoryGroups(
    held: readonly RepositoryFileGroups[],
    repository: string,
    groups: ReviewFileGroup[],
): RepositoryFileGroups[] {
    if (held.some((entry) => sameRepository(entry.repository, repository))) {
        return held.map((entry) =>
            sameRepository(entry.repository, repository) ? { repository, groups, errors: [] } : entry)
    }
    return groups.length === 0 ? [...held] : [...held, { repository, groups, errors: [] }]
}

/// The repositories Settings offers to add groups for: those of the listed
/// pull requests that `held` does not list yet, each once, by name.
export function offeredRepositories(
    listed: readonly string[],
    held: readonly RepositoryFileGroups[],
): string[] {
    const offered = new Set(listed.map((repository) => repository.toLowerCase()))
    for (const entry of held) { offered.delete(entry.repository.toLowerCase()) }
    return [...offered].sort()
}

/// `groups` with the group at `index` renamed, or removed when `name` is
/// empty: committing a name field emptied of its name removes its group.
export function withGroupName(
    groups: readonly ReviewFileGroup[],
    index: number,
    name: string,
): ReviewFileGroup[] {
    if (name === "") { return withoutGroup(groups, index) }
    return groups.map((group, at) => (at === index ? { ...group, name } : group))
}

/// `groups` without the group at `index`.
export function withoutGroup(groups: readonly ReviewFileGroup[], index: number): ReviewFileGroup[] {
    return groups.filter((_, at) => at !== index)
}

/// `groups` with the group at `index` moved one place up the list, or one
/// down: it changes places with its neighbour. The first group moved up, the
/// last moved down, and an index that names no group leave the order as it
/// is.
export function withMovedGroup(
    groups: readonly ReviewFileGroup[],
    index: number,
    direction: MoveDirection,
): ReviewFileGroup[] {
    const to = movedPlace(groups.length, index, direction)
    const moved = [...groups]
    if (to !== index) { [moved[index], moved[to]] = [moved[to]!, moved[index]!] }
    return moved
}

/// Which way a group moves in its list.
export type MoveDirection = "up" | "down"

/// Where the group at `index` of a list of `count` is after a move: one
/// place along, or `index` itself when there is no place to move to.
export function movedPlace(count: number, index: number, direction: MoveDirection): number {
    if (!Number.isInteger(index) || index < 0 || index >= count) { return index }
    const to = direction === "up" ? index - 1 : index + 1
    return to < 0 || to >= count ? index : to
}

/// `groups` with a group named `name` added after its last, holding no
/// pattern yet.
export function withAddedGroup(groups: readonly ReviewFileGroup[], name: string): ReviewFileGroup[] {
    return [...groups, { name, patterns: [] }]
}

/// `groups` with the patterns of the group at `index` replaced.
export function withGroupPatterns(
    groups: readonly ReviewFileGroup[],
    index: number,
    patterns: string[],
): ReviewFileGroup[] {
    return groups.map((group, at) => (at === index ? { ...group, patterns } : group))
}

/// Where a refused name or pattern sits, in words, counted from one.
function place(error: GroupError): string {
    return error.pattern === null
        ? `group ${error.group + 1}`
        : `group ${error.group + 1}, pattern ${error.pattern + 1}`
}

/// What a field says when the list holding its change was refused: why its
/// own name or pattern was refused, when the one it sent at `group` and
/// `pattern` was (a name's `pattern` is null), and then everything else
/// refused, by its place, which its change cannot be stored beside. `group`
/// is null for a removal, which sends nothing of its own.
export function groupRefusalText(
    refused: readonly GroupError[],
    group: number | null,
    pattern: number | null,
): string {
    const own = group === null
        ? undefined
        : refused.find((error) => error.group === group && error.pattern === pattern)
    const others = refused
        .filter((error) => error !== own)
        .map((error) => `${place(error)}: ${error.reason}`)
    return (own ? [own.reason, ...others] : others).join("; ")
}

/// The stored error of a group's name (`pattern` null) or of one of its
/// patterns: why something a hand-edited settings file holds is left out of
/// grouping, for its own field to report.
export function groupErrorAt(
    errors: readonly GroupError[],
    group: number,
    pattern: number | null,
): string | undefined {
    return errors.find((error) => error.group === group && error.pattern === pattern)?.reason
}
