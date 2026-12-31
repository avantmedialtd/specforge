import type { Meta, StoryObj } from "@storybook/react-vite"
import { WindowAt } from "../../../.storybook/WindowAt"
import { worldCommands } from "../../../.storybook/world/world"
import type { SettingsGroup } from "../../settingsGroups"

/// Settings is a surface of the window, with the window's own navigation
/// beside it, so each group is shown where it lives: in the window, at its
/// address. The Desktop app group has no story — the browser skin omits it,
/// and a workbench page is a browser.
function SettingsAt({ group }: { group: SettingsGroup }) {
    return <WindowAt at={{ kind: "settings", group }} />
}

const meta = {
    title: "Application/Settings",
    component: SettingsAt,
    parameters: { layout: "fullscreen", commands: worldCommands() },
} satisfies Meta<typeof SettingsAt>

export default meta
type Story = StoryObj<typeof meta>

export const Workspaces: Story = { args: { group: "workspaces" } }
export const Appearance: Story = { args: { group: "appearance" } }

/// The font licences opened (`settings-view`: *The Appearance Group Shows the
/// Font Licences*).
export const FontLicences: Story = {
    args: { group: "appearance" },
    play: async ({ canvas, userEvent }) => {
        await userEvent.click(await canvas.findByRole("button", { name: "Show licences" }))
        await canvas.findByRole("region", { name: "Font licences" })
    },
}

export const Layout: Story = { args: { group: "layout" } }
export const Integrations: Story = { args: { group: "integrations" } }
export const Identity: Story = { args: { group: "identity" } }
