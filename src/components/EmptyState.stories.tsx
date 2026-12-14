import type { Meta, StoryObj } from "@storybook/react-vite"
import { EmptyState } from "./EmptyState"

const meta = {
    title: "Components/EmptyState",
    component: EmptyState,
} satisfies Meta<typeof EmptyState>

export default meta
type Story = StoryObj<typeof meta>

export const TitleOnly: Story = {
    args: { title: "No active changes" },
}

export const WithBody: Story = {
    args: {
        title: "No workspace registered",
        body: "Add an OpenSpec workspace in Settings to see its changes here.",
    },
}
