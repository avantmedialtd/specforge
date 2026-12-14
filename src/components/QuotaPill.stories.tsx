import type { Meta, StoryObj } from "@storybook/react-vite"
import type { ClaudeQuotaState } from "../types"
import { QuotaPill } from "./QuotaPill"

/// The pill takes no props: it reads `get_claude_quota` itself. Each story
/// answers that command (`.storybook/transport.ts`), which is how any
/// component that reads through the transport gets a story.
function answering(quota: ClaudeQuotaState) {
    return { commands: { get_claude_quota: () => quota } }
}

/// Reset times are relative to when the story opens, because the pill counts
/// down against the real clock.
function fromNow(seconds: number): number {
    return Math.floor(Date.now() / 1000) + seconds
}

const meta = {
    title: "Components/QuotaPill",
    component: QuotaPill,
    decorators: [
        (Story) => (
            <div style={{ maxWidth: 280 }}>
                <Story />
            </div>
        ),
    ],
} satisfies Meta<typeof QuotaPill>

export default meta
type Story = StoryObj<typeof meta>

export const Reading: Story = {
    parameters: answering({
        status: "ok",
        stale: false,
        fiveHour: { utilization: 42, resetsAtUnix: fromNow(2 * 3600) },
        sevenDay: { utilization: 71, resetsAtUnix: fromNow(3 * 86400) },
        scoped: [{ model: "Fable", utilization: 93, resetsAtUnix: fromNow(3 * 86400) }],
    }),
}

/// A snapshot kept from before a failed read.
export const Stale: Story = {
    parameters: answering({
        status: "ok",
        stale: true,
        fiveHour: { utilization: 100, resetsAtUnix: fromNow(50 * 60) },
        sevenDay: { utilization: 38, resetsAtUnix: fromNow(5 * 86400) },
        scoped: [],
    }),
}

export const SignedOut: Story = {
    parameters: answering({
        status: "unauthenticated",
        stale: false,
        fiveHour: null,
        sevenDay: null,
        scoped: [],
    }),
}

export const Unavailable: Story = {
    parameters: answering({
        status: "unavailable",
        stale: false,
        fiveHour: null,
        sevenDay: null,
        scoped: [],
    }),
}
