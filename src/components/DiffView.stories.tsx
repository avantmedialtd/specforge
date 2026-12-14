import type { Meta, StoryObj } from "@storybook/react-vite"
import {
    added,
    binary,
    deleted,
    modified,
    renamed,
    tooLarge,
    withheld,
} from "../../.storybook/world/diff"
import type { DiffFile } from "../types"
import { DiffView } from "./DiffView"

const meta = {
    title: "Surfaces/DiffView",
    component: DiffView,
    parameters: { layout: "fullscreen" },
    args: {
        sideNames: { old: "Parent", new: "Commit" },
        // A withheld file "loads" as the modified file's text under its own
        // path, after a beat, so the loading state is visible too.
        loadFile: (file: DiffFile) =>
            new Promise<DiffFile>((resolve) => {
                setTimeout(() => resolve({ ...file, content: modified.content }), 600)
            }),
    },
} satisfies Meta<typeof DiffView>

export default meta
type Story = StoryObj<typeof meta>

export const OneFile: Story = {
    args: { files: [modified] },
}

/// Every status and every kind of content a file can arrive with.
export const EveryKindOfFile: Story = {
    args: { files: [modified, added, deleted, renamed, binary, tooLarge, withheld] },
}
