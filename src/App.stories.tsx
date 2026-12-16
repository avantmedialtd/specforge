import type { Meta, StoryObj } from "@storybook/react-vite"
import { WindowAt } from "../.storybook/WindowAt"
import {
    ATLAS_SYNC as ATLAS_SYNC_WORKTREE,
    emptyDashboard,
    githubPullRequests,
    seenBeforeAPush,
    worldCommands,
} from "../.storybook/world/world"
import { shortHash } from "./routing/slug"

const ATLAS = { kind: "repo", repo: "atlas" } as const
/// The change's copy in its own worktree, where the work is happening: an
/// address names a copy by the short hash of its worktree's path.
const ATLAS_SYNC = { ...ATLAS, instance: shortHash(ATLAS_SYNC_WORKTREE) } as const

const meta = {
    title: "Application/Window",
    component: WindowAt,
    parameters: { layout: "fullscreen", commands: worldCommands() },
} satisfies Meta<typeof WindowAt>

export default meta
type Story = StoryObj<typeof meta>

export const Dashboard: Story = {
    args: { at: { kind: "home" } },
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
/// technology, and BitBucket's #41 "New commits", its listing carrying no
/// commit count (`spec-browser`: *Pull-Request Update Badges*).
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
            get_pull_request_links: () => ({ worktrees: [], pullRequests: [], repositories: [] }),
            get_github_pull_requests: () => ({
                status: "disabled",
                stale: false,
                fetchedAtUnix: null,
                authored: [],
                reviewRequested: [],
                withheld: 0,
            }),
            get_bitbucket_pull_requests: () => ({
                status: "disabled",
                stale: false,
                fetchedAtUnix: null,
                pullRequests: [],
                skippedWorkspaces: [],
                reason: null,
            }),
            get_claude_quota: () => ({ status: "disabled", stale: false, fiveHour: null, sevenDay: null, scoped: [] }),
            get_chatgpt_quota: () => ({ status: "disabled", stale: false, primary: null, secondary: null }),
        }),
    },
}
