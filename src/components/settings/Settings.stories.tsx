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

export const Layout: Story = { args: { group: "layout" } }
export const Integrations: Story = { args: { group: "integrations" } }
export const Identity: Story = { args: { group: "identity" } }
export const About: Story = { args: { group: "about" } }

/// The third-party notices opened (`settings-view`: *The About Group Shows the
/// Licences*). The font row beside it opens the same way.
export const ThirdPartyLicences: Story = {
    args: { group: "about" },
    play: async ({ canvas, userEvent }) => {
        const [first] = await canvas.findAllByRole("button", { name: "Show licences" })
        await userEvent.click(first!)
        await canvas.findByRole("region", { name: "Third-party licences" })
    },
}
