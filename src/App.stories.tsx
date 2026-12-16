import type { Meta, StoryObj } from "@storybook/react-vite"
import { MINIMAL_VIEWPORTS } from "storybook/viewport"
import { WindowAt } from "../.storybook/WindowAt"
import {
    ATLAS_SYNC as ATLAS_SYNC_WORKTREE,
    bitbucketPullRequests,
    emptyDashboard,
    githubPullRequests,
    seenBeforeAPush,
    worldCommands,
} from "../.storybook/world/world"
import { emitServerEvent } from "../.storybook/transport"
import { shortHash } from "./routing/slug"
import {
    EVENT_BITBUCKET_PULL_REQUESTS_UPDATED,
    EVENT_GITHUB_PULL_REQUESTS_UPDATED,
    type BitbucketConfigView,
    type BitbucketPullRequestsState,
    type GithubConfigView,
    type GithubPullRequestsState,
} from "./types"

const ATLAS = { kind: "repo", repo: "atlas" } as const
/// The change's copy in its own worktree, where the work is happening: an
/// address names a copy by the short hash of its worktree's path.
const ATLAS_SYNC = { ...ATLAS, instance: shortHash(ATLAS_SYNC_WORKTREE) } as const

/// The toolbar's viewports, with a 390 × 844 phone.
const VIEWPORTS = {
    ...MINIMAL_VIEWPORTS,
    phone: { name: "Phone 390 × 844", styles: { width: "390px", height: "844px" }, type: "mobile" },
} as const

const meta = {
    title: "Application/Window",
    component: WindowAt,
    parameters: { layout: "fullscreen", commands: worldCommands(), viewport: { options: VIEWPORTS } },
} satisfies Meta<typeof WindowAt>

export default meta
type Story = StoryObj<typeof meta>

const GITHUB_OFF: GithubPullRequestsState = {
    status: "disabled",
    stale: false,
    fetchedAtUnix: null,
    authored: [],
    reviewRequested: [],
    withheld: 0,
}

const BITBUCKET_OFF: BitbucketPullRequestsState = {
    status: "disabled",
    stale: false,
    fetchedAtUnix: null,
    pullRequests: [],
    reviewRequested: [],
    skippedWorkspaces: [],
    reason: null,
}

/// The home surface. Its "Waiting on you" card lists all three groups:
/// Review requested (GitHub's #88 and #90, then BitBucket's #44), Changes
/// requested (GitHub's #219, whose checks also fail, then BitBucket's #46)
/// and Failing checks (#221) (`dashboard`: *Waiting on You*).
export const Dashboard: Story = {
    args: { at: { kind: "home" } },
}

/// The window on a 390 × 844 phone with both side panes put away, as a
/// phone's reader leaves them: the card's rows put their number, repository
/// and provider beneath the title.
export const DashboardPhone: Story = {
    ...Dashboard,
    globals: { viewport: { value: "phone", isRotated: false } },
    beforeEach: () => {
        const keys = ["specforge.sidebarHidden", "specforge.railHidden"]
        for (const key of keys) { localStorage.setItem(key, "true") }
        return () => {
            for (const key of keys) { localStorage.removeItem(key) }
        }
    },
}

/// Both providers on, and nothing needs the reader: no review requested, and
/// their own pull requests are neither sent back nor failing.
export const DashboardNothingWaiting: Story = {
    ...Dashboard,
    parameters: {
        commands: worldCommands({
            get_github_pull_requests: () => ({
                ...githubPullRequests,
                authored: githubPullRequests.authored.filter((row) => row.checks !== "failing"),
                reviewRequested: [],
            }),
            get_bitbucket_pull_requests: () => ({
                ...bitbucketPullRequests,
                pullRequests: bitbucketPullRequests.pullRequests.filter(
                    (row) => (row.review?.changesRequested ?? 0) === 0,
                ),
                reviewRequested: [],
            }),
        }),
    },
}

const PROVIDER_OFF_CONFIG: GithubConfigView & BitbucketConfigView = {
    enabled: false,
    credentialAvailable: true,
    activeSource: "secure",
    storedSource: "secure",
    refreshSecs: 300,
}

/// Both providers switched off in Settings, so their snapshots list nothing.
const PROVIDERS_OFF = {
    get_pull_request_links: () => ({ worktrees: [], pullRequests: [], repositories: [] }),
    get_github_pull_requests: () => GITHUB_OFF,
    get_bitbucket_pull_requests: () => BITBUCKET_OFF,
    get_github_config: () => PROVIDER_OFF_CONFIG,
    get_bitbucket_config: () => PROVIDER_OFF_CONFIG,
}

/// Both providers off: the Dashboard has no "Waiting on you" card at all.
export const DashboardProvidersOff: Story = {
    ...Dashboard,
    parameters: { commands: worldCommands(PROVIDERS_OFF) },
}

/// Nothing registered, but both providers on and listing: the card stands
/// above the empty state, its rows opening as anywhere else.
export const DashboardNoWorkspaces: Story = {
    ...Dashboard,
    parameters: {
        commands: worldCommands({
            list_workspaces: () => [],
            get_dashboard: () => emptyDashboard,
            get_workspace_views: () => [],
            get_commit_garden: () => [],
            get_pull_request_links: () => ({
                worktrees: [],
                pullRequests: [],
                repositories: [
                    ...githubPullRequests.authored,
                    ...githubPullRequests.reviewRequested,
                    ...bitbucketPullRequests.pullRequests,
                    ...bitbucketPullRequests.reviewRequested,
                ].map((row) => ({ url: row.url, repoIds: [] })),
            }),
        }),
    },
}

/// A cold start: both flags are on before either poll has landed, so the card
/// is there at once, checking both providers; 1.5 seconds in, both lists land
/// and the groups take the lines' place.
const coldStart = { landed: false }
export const DashboardColdStart: Story = {
    ...Dashboard,
    beforeEach: () => {
        coldStart.landed = false
        const timer = setTimeout(() => {
            coldStart.landed = true
            emitServerEvent(EVENT_GITHUB_PULL_REQUESTS_UPDATED)
            emitServerEvent(EVENT_BITBUCKET_PULL_REQUESTS_UPDATED)
        }, 1500)
        return () => clearTimeout(timer)
    },
    parameters: {
        commands: worldCommands({
            get_github_pull_requests: () => (coldStart.landed ? githubPullRequests : GITHUB_OFF),
            get_bitbucket_pull_requests: () => (coldStart.landed ? bitbucketPullRequests : BITBUCKET_OFF),
        }),
    },
}

/// A poll that moves rows: three seconds in, GitHub lists its two review
/// requests the other way round, and #219's requested changes are resolved,
/// so it moves to Failing checks. A row the keyboard was on keeps focus.
const pollMoves = { polled: false }
export const DashboardPollMovesRows: Story = {
    ...Dashboard,
    beforeEach: () => {
        pollMoves.polled = false
        const timer = setTimeout(() => {
            pollMoves.polled = true
            emitServerEvent(EVENT_GITHUB_PULL_REQUESTS_UPDATED)
        }, 3000)
        return () => clearTimeout(timer)
    },
    parameters: {
        commands: worldCommands({
            get_github_pull_requests: () =>
                pollMoves.polled
                    ? {
                          ...githubPullRequests,
                          authored: githubPullRequests.authored.map((row) =>
                              row.id === 219 ? { ...row, review: { approvals: 1, changesRequested: 0, pending: 0 } } : row,
                          ),
                          reviewRequested: [...githubPullRequests.reviewRequested].reverse(),
                      }
                    : githubPullRequests,
        }),
    },
}

export const Proposal: Story = {
    args: { at: { kind: "artifact", scope: ATLAS_SYNC, changeId: "offline-sync", artifactKind: "proposal" } },
}

export const Design: Story = {
    args: { at: { kind: "artifact", scope: ATLAS_SYNC, changeId: "offline-sync", artifactKind: "design" } },
}

export const Tasks: Story = {
    args: { at: { kind: "artifact", scope: ATLAS_SYNC, changeId: "offline-sync", artifactKind: "tasks" } },
}

export const Spec: Story = {
    args: {
        at: {
            kind: "artifact",
            scope: ATLAS_SYNC,
            changeId: "offline-sync",
            artifactKind: "spec",
            capability: "offline-queue",
        },
    },
}

/// An address that names a change two worktrees hold, and neither of them.
export const WhichCopy: Story = {
    args: { at: { kind: "artifact", scope: ATLAS, changeId: "offline-sync", artifactKind: "proposal" } },
}

export const Files: Story = {
    args: { at: { kind: "files", scope: ATLAS } },
}

export const File: Story = {
    args: { at: { kind: "file", scope: ATLAS, path: "docs/sync.md" } },
}

export const Archive: Story = {
    args: { at: { kind: "archive", selection: null } },
}

/// A commit chosen from the rail. A commit has no address either: it is a
/// selection within the repository the window is showing.
export const Commit: Story = {
    ...Tasks,
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByText("Route send through the queue when offline"))
    },
}

/// A commit's file with its context expanded (`diff-view`: *Hidden Context
/// Can Be Expanded*): the lines above `src/sync/client.ts`'s first hunk and
/// below its last, its new version read once from the commit.
export const CommitWithExpandedContext: Story = {
    ...Tasks,
    play: async (context) => {
        await Commit.play!(context)
        const { canvas, userEvent } = context
        const control = (name: RegExp) => canvas.findByRole("button", { name })
        await userEvent.click(await control(/^Show 11 hidden lines: src\/sync\/client\.ts, before hunk 1$/))
        await userEvent.click(await control(/^Show 20 lines below: src\/sync\/client\.ts, after hunk 2$/))
    },
}

/// Both providers on with no credential: the tree says so where the pull
/// requests would be.
export const ProvidersSignedOut: Story = {
    args: { at: { kind: "home" } },
    parameters: {
        commands: worldCommands({
            get_pull_request_links: () => ({ worktrees: [], pullRequests: [], repositories: [] }),
            get_github_pull_requests: () => ({
                status: "unauthenticated",
                stale: false,
                fetchedAtUnix: null,
                authored: [],
                reviewRequested: [],
                withheld: 0,
            }),
            get_bitbucket_pull_requests: () => ({
                status: "unauthenticated",
                stale: false,
                fetchedAtUnix: null,
                pullRequests: [],
                skippedWorkspaces: [],
                reason: null,
            }),
        }),
    },
}

/// A provider that stopped answering: the last list is kept and marked stale,
/// and the other says why it has nothing.
export const ProvidersUnreachable: Story = {
    args: { at: { kind: "home" } },
    parameters: {
        commands: worldCommands({
            get_github_pull_requests: () => ({ ...githubPullRequests, stale: true, withheld: 12 }),
            get_bitbucket_pull_requests: () => ({
                status: "unavailable",
                stale: false,
                fetchedAtUnix: null,
                pullRequests: [],
                skippedWorkspaces: ["northwind-archive"],
                reason: { kind: "certificateUntrusted" },
            }),
        }),
    },
}

/// Pull requests with news since the reader last saw them: #212 under atlas
/// reads Updated, "2 new commits · 3 new comments" on hover and to assistive
/// technology, BitBucket's #41 "New commits", its listing carrying no commit
/// count, and #88 "Build updated", in the tree and on the Dashboard's
/// "Waiting on you" card alike (`spec-browser`: *Pull-Request Update Badges*).
export const PullRequestsUpdated: Story = {
    args: { at: { kind: "home" } },
    beforeEach: () => {
        const [key, value] = seenBeforeAPush
        localStorage.setItem(key, value)
        return () => localStorage.removeItem(key)
    },
}

/// A first launch: nothing registered, every provider off.
export const NothingRegistered: Story = {
    args: { at: { kind: "home" } },
    parameters: {
        commands: worldCommands({
            list_workspaces: () => [],
            get_dashboard: () => emptyDashboard,
            get_identity_config: () => ({ displayName: null, aliases: [] }),
            get_workspace_views: () => [],
            get_commit_garden: () => [],
            ...PROVIDERS_OFF,
            get_claude_quota: () => ({ status: "disabled", stale: false, fiveHour: null, sevenDay: null, scoped: [] }),
            get_chatgpt_quota: () => ({ status: "disabled", stale: false, primary: null, secondary: null }),
        }),
    },
}
