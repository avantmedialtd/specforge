import { useLayoutEffect, type ReactNode } from "react"
import type { Decorator, Preview } from "@storybook/react-vite"
import { applyAppearance, DEFAULT_APPEARANCE, SCHEMES, THEMES } from "../src/appearance"
import { DEFAULT_DOCUMENT_WIDTH } from "../src/docWidth"
import type { Appearance } from "../src/types"

// The application's own stylesheets, in `src/main.tsx`'s order: structure
// first, then every theme. A theme added there is added here, and to nothing
// else — the toolbar below reads the theme list from `src/appearance.ts`.
import "../src/fonts.css"
import "../src/styles/base.css"
import "../src/styles/themes/forge.css"
import "../src/styles/themes/blueprint.css"
import "../src/styles/themes/folio.css"
import "../src/styles/themes/mycelium.css"
import "../src/styles/themes/avant.css"
import "../src/styles/themes/caribbean.css"
import "./preview.css"
import { installWorkbenchTransport, setStoryCommands, type StoryCommands } from "./transport"

// Commands and events are answered in the page; see `transport.ts`.
installWorkbenchTransport()

// What `src/main.tsx` stamps on <body> before React mounts. The reading width
// decides the markdown column's geometry, so a story of a document needs it.
document.body.dataset.docWidth = DEFAULT_DOCUMENT_WIDTH

/// Stamps the toolbar's appearance on <html> through the application's own
/// `applyAppearance`, so a story is themed by the very path a window is, and
/// everything that subscribes to the stamp (a diagram, an embedded SVG)
/// redraws with it. In a layout effect, not during render: the stamp notifies
/// those subscribers, and a component may not be updated while another
/// renders. `store: null` keeps the workbench from writing the first-paint
/// mirror — the toolbar is the only memory it needs.
function AppearanceStamp({ appearance, children }: { appearance: Appearance; children: ReactNode }) {
    const { theme, scheme } = appearance
    useLayoutEffect(() => {
        applyAppearance({ theme, scheme }, { store: null })
    }, [theme, scheme])
    return <>{children}</>
}

const withAppearance: Decorator = (Story, context) => (
    <AppearanceStamp
        appearance={{
            theme: context.globals.theme as Appearance["theme"],
            scheme: context.globals.scheme as Appearance["scheme"],
        }}
    >
        <Story />
    </AppearanceStamp>
)

function title(id: string): string {
    return id.charAt(0).toUpperCase() + id.slice(1)
}

const preview: Preview = {
    decorators: [withAppearance],
    // Before each story renders: the commands it answers, over the one every
    // story needs. Anything that follows the stored appearance (a diagram
    // does) reads it through `get_appearance`, and in a workbench the stored
    // appearance is the toolbar's.
    beforeEach: ({ globals, parameters }) => {
        setStoryCommands({
            get_appearance: () => ({ theme: globals.theme as string, scheme: globals.scheme as string }),
            ...(parameters.commands as StoryCommands | undefined),
        })
    },
    globalTypes: {
        theme: {
            description: "The theme every story renders in",
            toolbar: {
                title: "Theme",
                icon: "paintbrush",
                items: THEMES.map((id) => ({ value: id, title: title(id) })),
                dynamicTitle: true,
            },
        },
        scheme: {
            description: "The colour scheme every story renders in",
            toolbar: {
                title: "Scheme",
                icon: "mirror",
                items: SCHEMES.map((id) => ({ value: id, title: title(id) })),
                dynamicTitle: true,
            },
        },
    },
    initialGlobals: {
        theme: DEFAULT_APPEARANCE.theme,
        scheme: DEFAULT_APPEARANCE.scheme,
    },
    parameters: {
        layout: "padded",
    },
}

export default preview
