import type { Meta, StoryObj } from "@storybook/react-vite"
import type { LinkedPullRequest } from "../types"
import { PullRequestChip, PullRequestOverflowChip } from "./PullRequestChip"

const base: LinkedPullRequest = {
    provider: "github",
    role: "authored",
    id: 482,
    title: "Redraw Discussion as a timeline with thread cards",
    url: "https://github.com/example/widgets/pull/482",
    repoFullName: "example/widgets",
    draft: false,
    checks: "passing",
    conflicting: false,
    review: { approvals: 1, changesRequested: 0, pending: 1 },
}

const meta = {
    title: "Components/PullRequestChip",
    component: PullRequestChip,
    args: { pr: base },
} satisfies Meta<typeof PullRequestChip>

export default meta
type Story = StoryObj<typeof meta>

export const Passing: Story = {}

export const Failing: Story = {
    args: { pr: { ...base, checks: "failing" } },
}

export const Pending: Story = {
    args: { pr: { ...base, checks: "pending" } },
}

export const Draft: Story = {
    args: { pr: { ...base, draft: true, checks: null, review: null } },
}

export const Conflicting: Story = {
    args: { pr: { ...base, conflicting: true } },
}

/// With a way to open it the chip is a control; without, it is plain text.
export const Openable: Story = {
    args: { onOpen: () => {} },
}

export const Overflow: Story = {
    render: () => (
        <PullRequestOverflowChip
            pullRequests={[
                { ...base, id: 483, title: "Show draft pull requests" },
                { ...base, id: 77, provider: "bitbucket", title: "Page the pull-request list" },
            ]}
        />
    ),
}
