import type { Meta, StoryObj } from "@storybook/react-vite"
import { DivergenceChip, TaskProgress } from "./changeMarks"

const meta = {
    title: "Components/ChangeMarks",
    component: TaskProgress,
    decorators: [
        (Story) => (
            <div style={{ width: 160 }}>
                <Story />
            </div>
        ),
    ],
} satisfies Meta<typeof TaskProgress>

export default meta
type Story = StoryObj<typeof meta>

export const NotStarted: Story = { args: { completed: 0, total: 12 } }
export const Underway: Story = { args: { completed: 5, total: 12 } }
export const Complete: Story = { args: { completed: 12, total: 12 } }

export const Diverged: Story = {
    args: { completed: 0, total: 0 },
    render: () => <DivergenceChip label="diverged" />,
}

export const StaleAgainstArchive: Story = {
    args: { completed: 0, total: 0 },
    render: () => <DivergenceChip label="staleVsArchived" />,
}
