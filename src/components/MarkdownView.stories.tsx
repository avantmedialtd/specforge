import type { Meta, StoryObj } from "@storybook/react-vite"
import { MarkdownView } from "./MarkdownView"

/// One document that touches every engine the renderer loads on demand:
/// highlighting, mathematics and a diagram, beside the plain GFM structure.
/// The engines are worth a story because each is restyled per theme.
const DOCUMENT = `# Add a component workbench

## Why

Reviewing a component today means **running the whole application** and
steering it into the state that shows the component. A workbench renders one
component, in one state, in any theme.

> A story is a fixture you can look at.

## What changes

- [x] A Storybook configuration beside the Vite one
- [x] Stories for the props-only components
- [ ] Stories for the surfaces that read through the transport

| Surface  | Reads through the transport | Has a story |
| -------- | --------------------------- | ----------- |
| Markdown | no                          | yes         |
| Diff     | no                          | yes         |
| Tree     | yes                         | not yet     |

## A code fence

\`\`\`ts
export function derivePort(slot: number): number {
    return BASE_PORT + slot * SLOT_STRIDE
}
\`\`\`

## Mathematics

The elapsed fraction of a window of length $$L$$ that resets at $$r$$ is
$$f = 1 - \\frac{r - t}{L}$$, clamped to $$[0, 1]$$. A single dollar is
money here, never mathematics: $5 and $10 stay as written.

$$
\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}
$$

## A diagram

\`\`\`mermaid
flowchart LR
    story[Story] --> preview[Preview]
    preview --> stamp[Appearance stamp]
    stamp --> themes[Theme stylesheets]
\`\`\`
`

const meta = {
    title: "Surfaces/MarkdownView",
    component: MarkdownView,
    parameters: { layout: "fullscreen" },
} satisfies Meta<typeof MarkdownView>

export default meta
type Story = StoryObj<typeof meta>

/// A workspace's own document: raw HTML, diagrams and local links are its to
/// use.
export const WorkspaceDocument: Story = {
    args: {
        root: "/workbench",
        basePath: "openspec/changes/add-storybook/proposal.md",
        content: DOCUMENT,
    },
}

/// The same text as a pull request's: written by others, so rendered in the
/// guarded mode — the diagram stays source and nothing remote is fetched.
export const PullRequestContent: Story = {
    args: {
        pullRequest: { provider: "github", owner: "example", repo: "widgets", number: 482 },
        content: DOCUMENT,
    },
}
