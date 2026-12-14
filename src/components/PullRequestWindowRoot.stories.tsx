import { useLayoutEffect } from "react"
import type { Meta, StoryObj } from "@storybook/react-vite"
import { awkwardDetail, pullRequestCommands, reviewDraft } from "../../.storybook/world/pullRequests"
import { PULL_REQUEST, worldCommands } from "../../.storybook/world/world"
import { encodeAddress } from "../routing/codec"
import { PullRequestWindowRoot } from "./PullRequestWindowRoot"

/// The pull request in a window of its own: no tree and no rail, the whole
/// window given to the one view. `src/main.tsx` marks such a window on
/// <body> before React mounts; the story marks it for as long as it shows,
/// and hands the root the address the window's query would carry.
function DetachedWindow() {
    useLayoutEffect(() => {
        document.body.dataset.surface = "pull-request"
        return () => {
            delete document.body.dataset.surface
        }
    }, [])
    return <PullRequestWindowRoot at={encodeAddress({ kind: "pullRequest", ...PULL_REQUEST })} />
}

const meta = {
    title: "Application/Pull request window",
    component: DetachedWindow,
    parameters: { layout: "fullscreen", commands: worldCommands(pullRequestCommands()) },
} satisfies Meta<typeof DetachedWindow>

export default meta
type Story = StoryObj<typeof meta>

export const Overview: Story = {}

export const Reviewing: Story = {
    parameters: {
        commands: worldCommands(pullRequestCommands({ detail: awkwardDetail, draft: reviewDraft })),
    },
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("tab", { name: /Files/ }))
    },
}
