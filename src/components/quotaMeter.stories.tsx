import type { Meta, StoryObj } from "@storybook/react-vite"
import { WindowRow } from "./quotaMeter"

/// A fixed "now", so the elapsed marker and the countdown never move between
/// two looks at the same story.
const NOW_MS = Date.UTC(2026, 0, 15, 12, 0, 0)
const NOW_UNIX = NOW_MS / 1000
const FIVE_HOURS = 5 * 3600
const WEEK = 7 * 86400

const meta = {
    title: "Components/QuotaMeter",
    component: WindowRow,
    // A row is laid out by the strip it sits in.
    decorators: [
        (Story) => (
            <div className="quota-strip" style={{ maxWidth: 280 }}>
                <span className="quota-strip-label">Claude</span>
                <Story />
            </div>
        ),
    ],
    args: { nowMs: NOW_MS, label: "5h", segments: 5, lengthSecs: FIVE_HOURS },
} satisfies Meta<typeof WindowRow>

export default meta
type Story = StoryObj<typeof meta>

export const Comfortable: Story = {
    args: { win: { utilization: 32, resetsAtUnix: NOW_UNIX + 3 * 3600 } },
}

export const Warning: Story = {
    args: { win: { utilization: 78, resetsAtUnix: NOW_UNIX + 2 * 3600 } },
}

export const NearlySpent: Story = {
    args: { win: { utilization: 94, resetsAtUnix: NOW_UNIX + 40 * 60 } },
}

/// At 100% the value becomes the time until the window resets.
export const Exhausted: Story = {
    args: { win: { utilization: 100, resetsAtUnix: NOW_UNIX + 95 * 60 } },
}

/// A window nothing has been spent from has no reset, so it draws no ticks
/// and no elapsed marker.
export const Untouched: Story = {
    args: { win: { utilization: 0, resetsAtUnix: null } },
}

export const Weekly: Story = {
    args: {
        label: "wk",
        segments: 7,
        lengthSecs: WEEK,
        win: { utilization: 61, resetsAtUnix: NOW_UNIX + 3 * 86400 },
    },
}
