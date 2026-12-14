import { useMemo } from "react"
import App from "../src/App"
import type { Address } from "../src/routing/address"
import { encodeAddress } from "../src/routing/codec"
import { createMemoryHistory } from "../src/routing/history"

/// The whole window, opened at an address, over whatever the story answers
/// its commands with (usually `world/world.ts`). The page's URL is
/// Storybook's, so the window is given a history of its own: every link, tab
/// and back gesture inside the story navigates for real, and nothing reaches
/// the address bar. Keyed on the address, so choosing another story is a
/// fresh window rather than a navigation within the last one.
export function WindowAt({ at }: { at: Address }) {
    const path = encodeAddress(at)
    const history = useMemo(() => createMemoryHistory(path), [path])
    return <App key={path} history={history} />
}
