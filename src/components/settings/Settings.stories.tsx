import { useMemo } from "react"
import type { Meta, StoryObj } from "@storybook/react-vite"
import { worldCommands } from "../../../.storybook/world/world"
import App from "../../App"
import { encodeAddress } from "../../routing/codec"
import { createMemoryHistory } from "../../routing/history"
import type { SettingsGroup } from "../../settingsGroups"

/// Settings is a surface of the window, with the window's own navigation
/// beside it, so each group is shown where it lives: in the window, at its
/// address. The Desktop app group has no story — the browser skin omits it,
/// and a workbench page is a browser.
function SettingsAt({ group }: { group: SettingsGroup }) {
    const path = encodeAddress({ kind: "settings", group })
    const history = useMemo(() => createMemoryHistory(path), [path])
    return <App key={path} history={history} />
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
