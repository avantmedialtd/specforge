import { afterEach, describe, expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import type { PullRequestSnapshot } from "../pullRequestSnapshot"
import type {
    ChangeInstance,
    LogicalChange,
    PullRequestLinks,
    PullRequestSummary,
    WorkspaceView,
} from "../types"
import { WorkspaceTree } from "./WorkspaceTree"

// `spec-browser`: *Branch Groups in a Repo Group*, *Pull-Request Rows in the
// Workspace Tree*, *Other Repositories Section*, *Provider Notices Beneath the
// Tree*. What the tree decides is `pullRequestTree.ts`'s and is tested there;
// these render the markup those decisions become, through `react-dom/server`:
// the groups and their names, which elements are rows and which are not, and
// what a pull-request row carries. With no `window`, the bundle takes itself
// for the browser skin, so a title is a link unless a test says otherwise.

const API = "/code/api/.git"
const API_MAIN = "/code/api"
const API_WT = "/code/api-wt"

function summary(overrides: Partial<PullRequestSummary> = {}): PullRequestSummary {
    const id = overrides.id ?? 42
    const repoFullName = overrides.repoFullName ?? "acme/api"
    return {
        id,
        title: `Pull request ${id}`,
        repoFullName,
        sourceRepoFullName: repoFullName,
        sourceBranch: "feature",
        destinationBranch: "main",
        url: `https://github.com/${repoFullName}/pull/${id}`,
        draft: false,
        updatedAtUnix: 0,
        review: { approvals: 2, changesRequested: 0, pending: 1 },
        openTasks: 0,
        author: null,
        checks: null,
        conflicting: false,
        unresolvedThreads: 0,
        headCommit: null,
        commits: null,
        comments: null,
        ...overrides,
    }
}

function github(
    authored: PullRequestSummary[],
    reviewRequested: PullRequestSummary[] = [],
    overrides: Partial<Extract<PullRequestSnapshot, { provider: "github" }>["snapshot"]> = {},
): PullRequestSnapshot {
    return {
        provider: "github",
        snapshot: {
            status: "ok",
            stale: false,
            fetchedAtUnix: 1,
            authored,
            reviewRequested,
            withheld: 0,
            ...overrides,
        },
    }
}

function instance(worktreePath: string, branch: string | null, isMainWorktree = false): ChangeInstance {
    return {
        worktreePath,
        branch,
        isMainWorktree,
        isDefaultBranch: false,
        isArchivedHere: false,
        change: {
            changeId: "c",
            title: null,
            sections: [],
            totalTasks: 0,
            completedTasks: 0,
            artifacts: { proposal: true, design: false, tasks: false, specs: [] },
            workspace: { uri: worktreePath, name: "c" },
        },
        modifiedAt: 0,
        divergence: null,
        specCommitState: "committed",
    }
}

function repoView(active: LogicalChange[]): WorkspaceView {
    return {
        kind: "repo",
        repoId: API,
        mainWorktree: API_MAIN,
        name: "api",
        defaultBranch: "main",
        active,
        displayName: null,
        color: null,
        dirty: false,
        dirtyWorktrees: [],
        hasUncommittedSpecs: false,
        worktrees: [API_MAIN, API_WT],
        hasOpenSpec: true,
    }
}

const ON_MAIN: LogicalChange = { name: "fix-cache", instances: [instance(API_MAIN, "main", true)] }
const ON_FEATURE: LogicalChange = { name: "add-rate-limits", instances: [instance(API_WT, "feature")] }

/// The links as the service answers them: every listed pull request named,
/// `repositories` under the one registered repository, `elsewhere` under none.
function links(
    repositories: PullRequestSummary[],
    linked: PullRequestSummary[] = [],
    elsewhere: PullRequestSummary[] = [],
): PullRequestLinks {
    return {
        worktrees: [],
        pullRequests: linked.map((pr) => ({
            url: pr.url,
            worktrees: [{ repoId: API, worktreePath: API_WT, branch: "feature" }],
        })),
        repositories: [
            ...repositories.map((pr) => ({ url: pr.url, repoIds: [API] })),
            ...elsewhere.map((pr) => ({ url: pr.url, repoIds: [] })),
        ],
    }
}

/// Every pull request the given snapshots list.
function listedBy(props: {
    github?: PullRequestSnapshot | null
    bitbucket?: PullRequestSnapshot | null
}): PullRequestSummary[] {
    const rows: PullRequestSummary[] = []
    if (props.bitbucket?.provider === "bitbucket") { rows.push(...props.bitbucket.snapshot.pullRequests) }
    if (props.github?.provider === "github") {
        rows.push(...props.github.snapshot.authored, ...props.github.snapshot.reviewRequested)
    }
    return rows
}

function render(props: {
    views: WorkspaceView[]
    github?: PullRequestSnapshot | null
    bitbucket?: PullRequestSnapshot | null
    links?: PullRequestLinks | null
}): string {
    return renderToStaticMarkup(
        <WorkspaceTree
            views={props.views}
            selectedNodeId={null}
            onSelect={() => {}}
            bitbucket={props.bitbucket ?? null}
            github={props.github ?? null}
            seen={new Map()}
            links={props.links === undefined ? links([], [], listedBy(props)) : props.links}
            onOpenPullRequest={() => {}}
            onOpenSettings={() => {}}
        />,
    )
}

/// Every element's opening tag that carries `fragment`, in document order.
function tags(html: string, fragment: string): string[] {
    return [...html.matchAll(/<[a-z][^>]*>/g)].map((m) => m[0]).filter((tag) => tag.includes(fragment))
}

const g = globalThis as unknown as { window?: unknown }
afterEach(() => {
    delete g.window
})

describe("branch groups", () => {
    const linked = summary({ id: 42, title: "Add rate limits" })
    const spike = summary({ id: 51, title: "Fix login", sourceBranch: "fix/login" })
    const html = render({
        views: [repoView([ON_MAIN, ON_FEATURE])],
        github: github([linked, spike]),
        links: links([linked, spike], [linked]),
    })

    test("branches keep accessible names without visible headings", () => {
        expect(tags(html, 'role="group"')).toEqual([
            '<div class="tree-branch" role="group" aria-label="main">',
            // One change and its one pull request: a merged row, no heading.
            '<div class="tree-branch tree-branch--merged" role="group" aria-label="feature">',
            '<div class="tree-branch" role="group" aria-label="fix/login, not checked out">',
        ])
        expect(html).not.toContain("tree-branch-heading")
        expect(html).not.toContain("tree-branch-note")
    })

    test("the tree stays two levels: every row is level 1 or 2, and a heading is not a row", () => {
        const rows = tags(html, 'role="treeitem"')
        expect(rows.map((row) => /aria-level="(\d)"/.exec(row)?.[1])).toEqual(["1", "2", "2", "2"])
        expect(rows.every((row) => !row.includes("tree-branch-heading"))).toBe(true)
    })

    test("a change and two pull requests share a group, the change first", () => {
        const second = summary({ id: 44, title: "Rate limits, part two" })
        const both = render({
            views: [repoView([ON_MAIN, ON_FEATURE])],
            github: github([linked, second]),
            links: links([linked, second], [linked, second]),
        })
        const order = [...both.matchAll(/data-node-id="([^"]+)"/g)].map((m) => m[1])
        expect(order).toEqual([
            `repo:${API}`,
            `repo:${API}/lc:fix-cache`,
            `repo:${API}/lc:add-rate-limits`,
            `repo:${API}/pr:github:acme/api#42`,
            `repo:${API}/pr:github:acme/api#44`,
        ])
        expect(both).toContain('<div class="tree-branch" role="group" aria-label="feature">')
        expect(both).not.toContain("tree-branch-heading")
    })

    test("a single-instance change row names no branch on its line", () => {
        expect(html).not.toContain("row-worktree")
    })

    test("a change row leads with a glyph, as a pull-request row does, and keeps its own line-2 alignment", () => {
        const [row] = tags(render({ views: [repoView([ON_MAIN])] }), '/lc:fix-cache"')
        expect(row).toContain("tree-row--glyph")
        expect(row).toContain("tree-row--change")
        const [pr] = tags(
            render({ views: [repoView([])], github: github([spike]), links: links([spike]) }),
            '/pr:github:',
        )
        expect(pr).toContain("tree-row--glyph")
        expect(pr).not.toContain("tree-row--change")
    })

    test("a single-worktree change row is one line, and no second-level row is indented", () => {
        const one = render({ views: [repoView([ON_MAIN])] })
        const [row] = tags(one, '/lc:fix-cache"')
        expect(row).not.toContain("tree-row--two-line")
        expect(one).not.toContain("row-line--detail")
        // Its status ends the line the title starts, after the star.
        expect(one).toMatch(/<span class="row-label" id="[^"]*">fix-cache<\/span><button[^>]*class="row-favorite"[^>]*>.*?<\/button><span class="row-meta">/)
        // A spec state is worth a second line.
        const untracked: LogicalChange = {
            name: "fix-cache",
            instances: [{ ...instance(API_MAIN, "main", true), specCommitState: "untracked" }],
        }
        expect(tags(render({ views: [repoView([untracked])] }), '/lc:fix-cache"')[0]).toContain("tree-row--two-line")
        // A row with an instance count to show keeps its second line.
        const twice: LogicalChange = {
            name: "fix-cache",
            instances: [instance(API_MAIN, "main", true), instance(API_WT, "feature")],
        }
        const two = render({ views: [repoView([twice])] })
        expect(tags(two, '/lc:fix-cache"')[0]).toContain("tree-row--two-line")
        expect(two).toContain("2 worktrees")
        for (const tag of [...tags(one, 'role="treeitem"'), ...tags(two, 'role="treeitem"')]) {
            expect(tag).not.toContain("padding-left")
        }
    })

    test("what a change row flags leads line 2, and its time ends the line", () => {
        const flagged: LogicalChange = {
            name: "fix-cache",
            instances: [
                { ...instance(API_WT, "feature"), specCommitState: "untracked", divergence: "diverged" },
            ],
        }
        const [, line2] = render({ views: [repoView([flagged])] }).split("row-line--detail")
        const at = ["chip--warn", "row-spec-state", "row-meta", "row-mtime"].map((name) => line2!.indexOf(name))
        expect(at.every((index) => index >= 0)).toBe(true)
        expect([...at].sort((a, b) => a - b)).toEqual(at)
        // Nothing follows the time.
        expect(line2).toMatch(/<span class="row-mtime[^>]*>[^<]*<\/span><\/span><\/span><\/span>/)
    })

    test("a row is named by its label and its status in words, not by its controls", () => {
        const flagged: LogicalChange = {
            name: "fix-cache",
            instances: [{ ...instance(API_MAIN, "main", true), specCommitState: "untracked" }],
        }
        const out = render({ views: [repoView([flagged])], github: github([spike]), links: links([spike]) })
        const [row] = tags(out, '/lc:fix-cache"')
        const [, label, status] = /aria-labelledby="(\S+) (\S+)"/.exec(row!)!
        expect(out).toContain(`<span class="row-label" id="${label}">fix-cache</span>`)
        expect(out).toContain(`<span id="${status}" class="sr-only">spec files not yet committed</span>`)
        // The top-level row says both counts, and not its default branch.
        expect(out).toContain('class="sr-only">1 active change, 1 pull request</span>')
        expect(out).not.toContain("row-branch")
        // A pull-request row says its signals.
        expect(out).toMatch(/class="sr-only">pull request 51, 2 approved · 1 pending[^<]*<\/span>/)
        // A quiet change row is named by its label alone.
        const [quiet] = tags(render({ views: [repoView([ON_MAIN])] }), '/lc:fix-cache"')
        expect(quiet).toMatch(/aria-labelledby="[^" ]+"/)
    })

    test("a top-level row starts its workspace's rail, neutral when it has no colour", () => {
        const [view] = [repoView([ON_MAIN])]
        const plain = render({ views: [view!] })
        expect(tags(plain, "tree-row--top-level")[0]).toContain("tree-row--head tree-row--head-none")
        const tinted = render({ views: [{ ...view!, color: "teal" }] })
        expect(tags(tinted, "tree-row--top-level")[0]).toContain("tree-row--head tree-row--head-teal")
        // One head a workspace; the rows beneath continue it as their rail.
        expect(tags(tinted, "tree-row--head-teal")).toHaveLength(1)
        expect(tags(tinted, '/lc:fix-cache"')[0]).toContain("tree-row--rail-teal")
        // No icon and no dot leads the row.
        expect(tags(tinted, "tree-row--top-level")[0]).not.toContain("tree-row--glyph")
        expect(tinted).not.toContain("row-swatch")
    })

    test("a second-level row of a workspace with no colour takes the neutral rail", () => {
        const out = render({ views: [repoView([ON_MAIN])], github: github([spike]), links: links([spike]) })
        expect(tags(out, '/lc:fix-cache"')[0]).toContain("tree-row--rail-none")
        expect(tags(out, "/pr:github:")[0]).toContain("tree-row--rail-none")
        // The top-level row starts that rail.
        expect(tags(out, 'aria-level="1"')[0]).toContain("tree-row--head-none")
    })

    test("a time within the last hour is marked recent, an older one is not", () => {
        const now = Math.floor(Date.now() / 1000)
        const at = (modifiedAt: number): LogicalChange => ({
            name: "fix-cache",
            instances: [{ ...instance(API_MAIN, "main", true), modifiedAt }],
        })
        expect(render({ views: [repoView([at(now - 60)])] })).toContain('class="row-mtime row-mtime--recent"')
        expect(render({ views: [repoView([at(now - 2 * 3600)])] })).not.toContain("row-mtime--recent")
        expect(render({ views: [repoView([ON_MAIN])] })).toContain('<span class="row-mtime">—</span>')
    })

    test("a favoritable row announces its chord, and the filter field leads the tree", () => {
        const out = render({ views: [repoView([ON_MAIN])] })
        expect(tags(out, '/lc:fix-cache"')[0]).toContain('aria-keyshortcuts="Meta+D Control+D"')
        expect(tags(out, 'aria-level="1"')[0]).not.toContain("aria-keyshortcuts")
        expect(out.indexOf('class="tree-filter-input"')).toBeLessThan(out.indexOf('role="tree"'))
        expect(out).toContain('aria-label="Filter the tree"')
        // The live regions are mounted empty, ahead of having anything to say.
        expect(out).toContain('<p class="tree-filter-empty" role="status"></p>')
        expect(out).toContain('<div class="tree-hide-line" role="alert"></div>')
        // Nothing to filter: no field.
        expect(render({ views: [] })).not.toContain("tree-filter")
    })

    test("the top-level row counts its changes and, beside them, its pull requests", () => {
        expect(html).toContain('<span class="sr-only">2 active changes</span>')
        expect(html).toContain('title="2 pull requests"')
        expect(html).toContain('<span class="sr-only">2 pull requests</span>')
    })

    test("a lone default-branch group renders no heading and is still a named group", () => {
        const lone = render({ views: [repoView([ON_MAIN])], github: github([]) })
        expect(lone).not.toContain("tree-branch-heading")
        expect(tags(lone, 'role="group"')).toEqual(['<div class="tree-branch" role="group" aria-label="main">'])
        expect(lone).not.toContain("pull request")
    })

    test("a repository with pull requests and no change lists them, and no row has a disclosure", () => {
        const only = render({
            views: [repoView([])],
            github: github([spike]),
            links: links([spike]),
        })
        const [top] = tags(only, 'role="treeitem"')
        expect(top).not.toContain("aria-expanded")
        expect(only).not.toContain("chevron")
        expect(only).toContain('<span class="sr-only">0 active changes</span>')
        expect(only).toContain('<span class="sr-only">1 pull request</span>')
        expect(only).toContain("pr:github:acme/api#51")
        // A repository with neither looks the same, with no row beneath it.
        expect(tags(render({ views: [repoView([])] }), 'role="treeitem"')[0]).not.toContain("aria-expanded")
    })
})

describe("merged row", () => {
    const linked = summary({ id: 42, title: "Add rate limits", updatedAtUnix: 1_700_000_000 })
    const done: LogicalChange = {
        name: "add-rate-limits",
        instances: [
            {
                ...instance(API_WT, "feature"),
                modifiedAt: 1_700_000_500,
                specCommitState: "modified",
                change: {
                    ...instance(API_WT, "feature").change,
                    title: "Add rate limits to the API",
                    totalTasks: 3,
                    completedTasks: 3,
                    artifacts: { proposal: true, design: false, tasks: true, specs: [] },
                },
            },
        ],
    }
    const html = render({
        views: [repoView([ON_MAIN, done])],
        github: github([linked]),
        links: links([linked], [linked]),
    })
    const group = html.slice(html.indexOf('aria-label="feature"'))
    const [row] = tags(group, 'role="treeitem"')

    test("one row takes the place of the heading, the change row and the pull-request row", () => {
        expect(tags(group, 'role="treeitem"')).toHaveLength(1)
        expect(group).not.toContain("tree-branch-heading")
        expect(html).not.toContain(`data-node-id="repo:${API}/lc:add-rate-limits"`)
        // Keyed on the pull request, and answering to the change's id too.
        expect(row).toContain(`data-node-id="repo:${API}/pr:github:acme/api#42"`)
        expect(row).toContain(`data-alias-id="repo:${API}/lc:add-rate-limits"`)
        expect(row).toContain('aria-level="2"')
        // The other branch keeps its change row.
        expect(html).not.toContain("tree-branch-heading")
        expect(html).toContain(`data-node-id="repo:${API}/lc:fix-cache"`)
    })

    test("the top-level row still counts one change and one pull request for it", () => {
        expect(html).toContain('<span class="sr-only">2 active changes</span>')
        expect(html).toContain('<span class="sr-only">1 pull request</span>')
    })

    test("line 1 is the pull request's; line 2 its signals, then the change's status", () => {
        expect(group).toMatch(/<span class="row-glyph" aria-hidden="true"><svg/)
        expect(group).toContain('tabindex="-1">Add rate limits</a></span>')
        expect(group).not.toContain("Add rate limits to the API")
        expect(group).toContain('<span class="row-pr-number">#42</span>')
        // A zero count is left out: two approvals, one pending.
        expect(group).toContain(
            '<span class="pull-request-review-count"><span aria-hidden="true">✓</span>2</span><span class="pull-request-review-count"><span aria-hidden="true">○</span>1</span>',
        )
        expect(group).not.toContain("✗")
        expect(group).toContain('<span class="row-spec-state" title="uncommitted spec changes">modified</span>')
        // The time of whichever moved last: here the change, after the pull request.
        expect(group).toContain(`title="${new Date(1_700_000_500 * 1000).toISOString()}"`)
        expect(group).not.toContain(new Date(1_700_000_000 * 1000).toISOString())
        // The time ends the line, after the spec-state label.
        const order = ["row-glyph", "row-label", "row-favorite", "row-pr-number", "pull-request-review", "row-spec-state", "row-mtime"]
        const at = order.map((name) => group.indexOf(name))
        expect(at.every((index) => index !== -1)).toBe(true)
        expect(at).toEqual([...at].sort((a, b) => a - b))
    })

    test("the time is the pull request's when it moved last", () => {
        const later = summary({ id: 42, title: "Add rate limits", updatedAtUnix: 1_700_009_000 })
        const out = render({
            views: [repoView([ON_MAIN, done])],
            github: github([later]),
            links: links([later], [later]),
        })
        expect(out).toContain(`title="${new Date(1_700_009_000 * 1000).toISOString()}"`)
    })

    test("it opens as a pull-request row does and keeps the change's star and completion rail", () => {
        expect(row).toContain('data-follow-focus="false"')
        expect(row).toContain("tree-row--glyph")
        expect(row).toContain("tree-row--complete")
        expect(row).not.toContain("aria-expanded")
        expect(group).toContain('class="row-favorite"')
    })

    test("its tooltip names the pull request, the branch and the change", () => {
        expect(row).toContain(
            'title="Add rate limits\nGitHub pull request acme/api#42\nInto main\nBranch feature\nChange add-rate-limits"',
        )
    })

    test("its title links to the pull request's SpecForge address in the browser skin only", () => {
        expect(group).toContain('<a class="row-link" href="/pr/github/acme/api/42" tabindex="-1">Add rate limits</a>')
        g.window = { __TAURI__: {} }
        const desktop = render({
            views: [repoView([ON_MAIN, done])],
            github: github([linked]),
            links: links([linked], [linked]),
        })
        expect(desktop).not.toContain("<a ")
        expect(desktop).toMatch(/<span class="row-label" id="[^"]*">Add rate limits<\/span>/)
    })

    test("a stale snapshot dims the pull request's signals, not the row", () => {
        const stale = render({
            views: [repoView([ON_MAIN, done])],
            github: github([linked], [], { stale: true }),
            links: links([linked], [linked]),
        })
        expect(stale).toContain('<span class="row-pr-signals row-pr-signals--stale">')
        expect(stale).not.toContain("tree-row--stale")
    })

    test("a change living in two worktrees keeps its own row beside the pull request's", () => {
        const twice: LogicalChange = {
            name: "add-rate-limits",
            instances: [instance(API_WT, "feature"), instance("/code/api-2", "other")],
        }
        const out = render({
            views: [repoView([twice])],
            github: github([linked]),
            links: links([linked], [linked]),
        })
        expect(out).not.toContain("tree-branch--merged")
        expect(out).not.toContain("data-alias-id")
        expect(tags(out, 'role="treeitem"')).toHaveLength(3)
        expect(out).not.toContain("tree-branch-heading")
    })
})

describe("a pull-request row whose checks pass or are pending", () => {
    const passing = summary({ id: 42, title: "Add rate limits", checks: "passing" })
    const pending = summary({ id: 43, title: "Review me", checks: "pending" })
    const html = render({
        views: [repoView([])],
        github: github([passing, pending], []),
        links: links([passing, pending]),
    })
    const [passingRow, pendingRow] = tags(html, "/pr:github")

    test("is washed and draws no build mark, keeping no empty cell on line 1", () => {
        expect(passingRow).toContain("tree-row--checks-passing")
        const body = html.slice(html.indexOf(passingRow), html.indexOf(pendingRow))
        expect(body).not.toContain("pull-request-checks")
        expect(body).toMatch(/<\/a><\/span><\/span><span class="row-line row-line--detail">/)
    })

    test("still says so in words: in its accessible name and in its tooltip", () => {
        const body = html.slice(html.indexOf(passingRow), html.indexOf(pendingRow))
        expect(body.slice(passingRow.length)).toContain("Checks passing")
        expect(passingRow).toContain("Into main\nChecks passing")
    })

    test("a pending row takes its own wash, draws no mark and says so in words", () => {
        expect(pendingRow).toContain("tree-row--checks-pending")
        expect(pendingRow).not.toContain("tree-row--checks-passing")
        expect(pendingRow).toContain("Into main\nChecks pending")
        const body = html.slice(html.indexOf(pendingRow))
        expect(body).not.toContain("pull-request-checks")
        expect(body).toMatch(/<\/a><\/span><\/span><span class="row-line row-line--detail">/)
        expect(body).toContain("Checks pending</span>")
    })
})

describe("pull-request rows", () => {
    const mine = summary({ id: 42, title: "Add rate limits", checks: "failing", draft: true })
    const theirs = summary({ id: 43, title: "Review me", author: "ada", destinationBranch: "release/2" })
    const html = render({
        views: [repoView([])],
        github: github([mine], [theirs]),
        links: links([mine, theirs]),
    })
    /// One pull-request row's markup: from its opening tag to the next row's.
    const rowOf = (source: string, id: number) => {
        const start = source.lastIndexOf('<div class="tree-row', source.indexOf(`acme/api#${id}"`))
        const next = source.indexOf('<div class="tree-row', start + 1)
        return source.slice(start, next === -1 ? undefined : next)
    }

    test("are level-2 rows that resting focus does not open, with no favorite toggle", () => {
        const rows = tags(html, "/pr:github")
        expect(rows).toHaveLength(2)
        for (const row of rows) {
            expect(row).toContain('role="treeitem"')
            expect(row).toContain('aria-level="2"')
            expect(row).toContain('data-follow-focus="false"')
            expect(row).toContain("tree-row--two-line")
            expect(row).toContain("tree-row--glyph")
            expect(row).not.toContain("aria-disabled")
            expect(row).not.toContain("aria-expanded")
        }
        expect(html).not.toContain("row-favorite")
        // A change row follows focus: it carries no opt-out.
        expect(tags(render({ views: [repoView([ON_MAIN])] }), "/lc:")[0]).not.toContain("data-follow-focus")
    })

    test("line 1 is the glyph and the title; line 2 the number, target, markers, signals and time", () => {
        const row = rowOf(html, 42)
        expect(row).toMatch(/<span class="row-glyph" aria-hidden="true"><svg/)
        expect(row).toContain('<span class="row-pr-number">#42</span>')
        // Into the repository's default branch, the expected target:
        // line 2 leaves the target out, and the tooltip still says it.
        expect(row).not.toContain("row-pr-target")
        expect(rowOf(html, 43)).toContain(
            '<span class="row-pr-target" title="Into release/2">→ release/2</span>',
        )
        // The signal cells wrap as one unit.
        expect(row).toMatch(/<span class="row-pr-cells"><span class="pull-request-review/)
        expect(row).toContain('<span class="pull-request-draft">Draft</span>')
        expect(row).toContain(
            '<span class="pull-request-review-count"><span aria-hidden="true">✓</span>2</span><span class="pull-request-review-count"><span aria-hidden="true">○</span>1</span>',
        )
        expect(row).not.toContain("✗")
        // The build mark ends line 1, a glyph named for assistive technology,
        // and is not repeated among line 2's cells.
        expect(row).toMatch(/<span class="row-meta"><span class="pull-request-checks pull-request-checks--failing" title="Checks failing" aria-label="Checks failing" role="img"><svg[^>]*><path d="M3 3l6 6M9 3l-6 6"><\/path><\/svg><\/span><\/span><\/span><span class="row-line row-line--detail">/)
        expect(row.match(/pull-request-checks--/g)).toHaveLength(1)
        expect(row).not.toContain(">Failing<")
        // A pull request with no checks state keeps no empty cell on line 1.
        expect(rowOf(html, 43)).toMatch(/<\/a><\/span><\/span><span class="row-line row-line--detail">/)
        expect(row).toContain('<span class="row-mtime">—</span>')
        // In that order.
        const order = ["row-glyph", "row-label", "pull-request-checks", "row-pr-number", "pull-request-draft", "pull-request-review", "row-mtime"]
        const at = order.map((name) => row.indexOf(name))
        expect(at.every((index) => index >= 0)).toBe(true)
        expect([...at].sort((a, b) => a - b)).toEqual(at)
        // Failing checks do not wash the row, and neither does no checks state.
        expect(row).not.toContain("tree-row--checks-")
        expect(rowOf(html, 43)).not.toContain("tree-row--checks-")
        // The target, where a row names it, follows the number.
        const other = rowOf(html, 43)
        const targetAt = ["row-pr-number", "row-pr-target", "row-pr-review-tag", "pull-request-review"].map((name) => other.indexOf(name))
        expect(targetAt.every((index) => index >= 0)).toBe(true)
        expect([...targetAt].sort((a, b) => a - b)).toEqual(targetAt)
        // Neither its head branch nor its repository is repeated on its lines.
        expect(row).not.toContain(">feature<")
        expect(row).not.toContain(">acme/api")
    })

    test("its tooltip names the provider and owner/repo#number, never the provider's URL", () => {
        const [row] = tags(html, "acme/api#42")
        expect(row).toContain('title="Add rate limits\nGitHub pull request acme/api#42\nInto main"')
        expect(html).not.toContain("https://github.com")
    })

    test("only a row awaiting review carries the Review tag and its author", () => {
        expect(rowOf(html, 43)).toContain('<span class="row-pr-review-tag" title="Awaiting your review">Review</span>')
        expect(rowOf(html, 43)).toContain(">@ada</span>")
        // The author is the last cell of the signals: the one that gives up width.
        expect(rowOf(html, 43)).toMatch(/row-pr-cells.*row-pr-author[^<]*>@ada<\/span><\/span><span class="row-meta">/)
        expect(rowOf(html, 42)).not.toContain("row-pr-review-tag")
        expect(rowOf(html, 42)).not.toContain("row-pr-author")
    })

    test("in the browser skin the title links to SpecForge's address, outside the Tab order", () => {
        expect(html).toContain('<a class="row-link" href="/pr/github/acme/api/42" tabindex="-1">Add rate limits</a>')
        expect(html.match(/<a /g)).toHaveLength(2)
    })

    test("on the desktop the row carries no link", () => {
        g.window = { __TAURI__: {} }
        const desktop = render({ views: [repoView([])], github: github([mine]), links: links([mine]) })
        expect(desktop).not.toContain("<a ")
        expect(desktop).toMatch(/<span class="row-label" id="[^"]*">Add rate limits<\/span>/)
    })

    test("a stale snapshot's rows are de-emphasised, and still rows", () => {
        const stale = render({
            views: [repoView([])],
            github: github([mine], [], { stale: true }),
            links: links([mine]),
        })
        const [row] = tags(stale, "/pr:github")
        expect(row).toContain("tree-row--stale")
        expect(row).not.toContain("aria-disabled")
        expect(tags(html, "/pr:github")[0]).not.toContain("tree-row--stale")
    })

    test("before the links are read no pull request is listed", () => {
        const unread = render({ views: [repoView([ON_MAIN])], github: github([mine]), links: null })
        expect(unread).not.toContain("/pr:")
        expect(unread).not.toContain("Other repositories")
        expect(unread).not.toContain("pull request")
    })
})

describe("status marks", () => {
    const failing = summary({ id: 42, title: "Add rate limits", checks: "failing" })
    const alsoFailing = summary({ id: 44, title: "Drop the cache", checks: "failing" })
    const passing = summary({ id: 43, title: "Review me", checks: "passing" })
    const repoRow = (html: string) => tags(html, 'data-grouping="true"')[0]!
    const topRow = (html: string) => html.slice(html.indexOf(repoRow(html)), html.indexOf('<div class="tree-branch'))

    test("a repository row counts its failing builds before its counts, and says so", () => {
        const html = render({
            views: [repoView([])],
            github: github([failing, alsoFailing, passing], []),
            links: links([failing, alsoFailing, passing]),
        })
        const top = topRow(html)
        expect(top).toContain('<span class="row-count row-count--failing" title="2 failing builds">')
        expect(top.indexOf("row-count--failing")).toBeLessThan(top.indexOf("row-count--changes"))
        expect(top).toContain("2 failing builds, 0 active changes, 3 pull requests")
    })

    test("passing and pending builds are not rolled up", () => {
        const html = render({
            views: [repoView([])],
            github: github([passing, summary({ id: 45, checks: "pending" })], []),
            links: links([passing]),
        })
        expect(topRow(html)).not.toContain("row-count--failing")
    })

    test("a count of no changes steps back; a count of some does not", () => {
        expect(topRow(render({ views: [repoView([])] }))).toContain("row-count--changes row-count--zero")
    })
})

describe("other repositories", () => {
    const docs = summary({ id: 3, repoFullName: "acme/docs", sourceBranch: "spike", title: "Docs" })
    const urlLess = summary({ id: 9, title: "No address", url: "" })

    test("an unregistered repository's pull requests sit in a labelled section after the workspaces", () => {
        const html = render({ views: [repoView([ON_MAIN])], github: github([docs]) })
        expect(html).toContain('<div class="tree-section" role="group" aria-label="Other repositories">')
        expect(html).toContain('<div class="tree-section-label" aria-hidden="true">Other repositories</div>')
        expect(html.indexOf("tree-section")).toBeGreaterThan(html.indexOf("lc:fix-cache"))
        const [row] = tags(html, 'data-node-id="other:github:acme/docs"')
        expect(row).toContain('aria-level="1"')
        expect(row).not.toContain("aria-expanded")
        expect(row).toContain('data-grouping="true"')
        expect(row).toContain("acme/docs on GitHub")
        expect(html).toContain('<span class="row-provider">GitHub</span>')
        // No colour, no change count: the provider's mark, its name and the pull requests.
        const other = html.slice(html.indexOf("tree-section"))
        expect(other).toMatch(/<span class="row-glyph" aria-hidden="true"><svg/)
        expect(other).not.toMatch(/row-glyph--\w/)
        expect(other).not.toContain("row-count--changes")
        // The shortcut is announced with the row, which holds the focus.
        expect(row).toContain('aria-keyshortcuts="Delete Backspace"')
        expect(other).toContain('<span class="sr-only">1 pull request</span>')
        expect(html.slice(0, html.indexOf("tree-section"))).not.toContain("row-hide-repository")
        const [hide] = tags(other, "row-hide-repository")
        expect(hide).toContain('aria-label="Hide acme/docs on GitHub"')
        expect(hide).toContain('tabindex="-1"')
        // Inside the tree, so the keyboard walks its rows.
        expect(html.indexOf("tree-section")).toBeLessThan(html.lastIndexOf('role="treeitem"'))
    })

    test("other repositories omit branch headings too", () => {
        const html = render({ views: [repoView([ON_MAIN])], github: github([docs]) })
        const other = html.slice(html.indexOf("tree-section"))
        expect(tags(other, "tree-branch")[0]).toBe('<div class="tree-branch" role="group" aria-label="spike">')
        expect(other).not.toContain("tree-branch-heading")
        expect(other).not.toContain("not checked out")
    })

    test("a row without a web URL is listed there, inert, and says so", () => {
        // Its repository is registered, and it still belongs nowhere.
        const html = render({ views: [repoView([ON_MAIN])], github: github([urlLess]), links: links([urlLess]) })
        const [row] = tags(html, "/pr:github:acme/api#9")
        expect(row).toContain('data-node-id="other:github:acme/api/pr:github:acme/api#9"')
        expect(row).toContain('aria-disabled="true"')
        expect(row).toContain("tree-row--inert")
        expect(row).toContain("It cannot be opened")
        expect(html).not.toContain("<a ")
    })

    test("with no workspace registered the empty state is shown and the section follows it", () => {
        const html = render({ views: [], github: github([docs]) })
        expect(html).toContain("No workspaces registered")
        expect(html.indexOf("No workspaces registered")).toBeLessThan(html.indexOf('role="tree"'))
        expect(html).toContain('data-node-id="other:github:acme/docs"')
    })

    test("with nothing to list there is no section, and no empty tree", () => {
        const html = render({ views: [], github: github([]) })
        expect(html).toContain("No workspaces registered")
        expect(html).not.toContain('role="tree"')
        expect(html).not.toContain("Other repositories")
        expect(render({ views: [repoView([ON_MAIN])], github: github([]) })).not.toContain("tree-section")
    })
})

describe("provider notices", () => {
    test("are a list beneath the tree, outside it, one line per condition", () => {
        const html = render({
            views: [repoView([ON_MAIN])],
            github: github([], [], { withheld: 3 }),
            bitbucket: {
                provider: "bitbucket",
                snapshot: {
                    status: "unauthenticated",
                    stale: false,
                    fetchedAtUnix: null,
                    pullRequests: [],
                    reviewRequested: [],
                    skippedWorkspaces: [],
                    reason: null,
                },
            },
        })
        const tree = html.slice(html.indexOf('role="tree"'), html.indexOf("<ul"))
        expect(html.indexOf("<ul")).toBeGreaterThan(html.lastIndexOf('role="treeitem"'))
        expect(tree).not.toContain("tree-notice")
        const notices = html.slice(html.indexOf("<ul"))
        expect(notices).not.toContain("role=")
        expect(tags(notices, "<li")).toHaveLength(2)
        // BitBucket's line first, with the way to Settings: an ordinary button.
        expect(notices.indexOf("BitBucket")).toBeLessThan(notices.indexOf("GitHub"))
        expect(notices).toContain('<button type="button" class="tree-notice-action">Open Settings</button>')
        expect(notices.match(/<button/g)).toHaveLength(1)
        expect(notices).toContain("3 results withheld by GitHub")
        expect(tags(notices, "tree-notice--withheld")[0]).toContain("single sign-on")
    })

    test("with nothing to say the list is not rendered at all", () => {
        for (const html of [
            render({ views: [repoView([ON_MAIN])] }),
            render({ views: [repoView([ON_MAIN])], github: github([summary()]), links: links([summary()]) }),
            render({ views: [], github: github([]) }),
        ]) {
            expect(html).not.toContain("tree-notice")
            expect(html).not.toContain("<ul")
        }
    })

    test("a provider's notice shows before the links are read", () => {
        const html = render({
            views: [repoView([ON_MAIN])],
            github: github([], [], { withheld: 1 }),
            links: null,
        })
        expect(html).toContain("1 result withheld by GitHub")
    })
})
