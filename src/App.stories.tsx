import { useMemo } from "react"
import type { Meta, StoryObj } from "@storybook/react-vite"
import {
    ATLAS_SYNC as ATLAS_SYNC_WORKTREE,
    emptyDashboard,
    PULL_REQUEST,
    worldCommands,
} from "../.storybook/world/world"
import App from "./App"
import type { Address } from "./routing/address"
import { encodeAddress } from "./routing/codec"
import { createMemoryHistory } from "./routing/history"
import { shortHash } from "./routing/slug"

/// The whole window, opened at an address, over the workbench's world
/// (`.storybook/world/world.ts`). The page's URL is Storybook's, so the
/// window is given a history of its own: every link, tab and back gesture
/// inside the story navigates for real, and nothing reaches the address bar.
/// Keyed on the address, so choosing another story is a fresh window rather
/// than a navigation within the last one.
function WindowAt({ at }: { at: Address }) {
    const path = encodeAddress(at)
    const history = useMemo(() => createMemoryHistory(path), [path])
    return <App key={path} history={history} />
}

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

export const PullRequest: Story = {
    args: { at: { kind: "pullRequest", ...PULL_REQUEST } },
}

/// The Discussion tab. A tab is view state, not part of the address, so the
/// story opens the pull request and chooses it.
export const PullRequestDiscussion: Story = {
    ...PullRequest,
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Discussion/ }))
    },
}

export const PullRequestFiles: Story = {
    ...PullRequest,
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
    },
}

/// A commit chosen from the rail. A commit has no address either: it is a
/// selection within the repository the window is showing.
export const Commit: Story = {
    ...Tasks,
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByText("Route send through the queue when offline"))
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
