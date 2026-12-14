import { useState } from "react"
import type { Meta, StoryObj } from "@storybook/react-vite"
import { ChoiceGroup, type ChoiceOption } from "./ChoiceGroup"

/// The group is controlled, so a story holds the value the way a host does:
/// without this a click would report the choice and change nothing.
function HeldChoiceGroup({
    options,
    initial,
    label,
}: {
    options: readonly ChoiceOption<string>[]
    initial: string
    label: string
}) {
    const [value, setValue] = useState(initial)
    return <ChoiceGroup options={options} value={value} onChange={setValue} label={label} />
}

const meta = {
    title: "Components/ChoiceGroup",
    component: HeldChoiceGroup,
} satisfies Meta<typeof HeldChoiceGroup>

export default meta
type Story = StoryObj<typeof meta>

export const Scheme: Story = {
    args: {
        label: "Colour scheme",
        initial: "system",
        options: [
            { value: "system", label: "System" },
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
        ],
    },
}

export const DiffLayout: Story = {
    args: {
        label: "Diff layout",
        initial: "split",
        options: [
            { value: "unified", label: "Unified" },
            { value: "split", label: "Side by side" },
        ],
    },
}
