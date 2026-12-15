import { useState } from "react"
import { sameReference, type PullRequestAddress } from "../routing/address"

// Only the current review can be expanded. Forget that choice on exit,
// but not when a refresh canonicalizes the same address. The persistent
// hide/show preference is independent of this compact presentation.
export function useSidebarVisibility(review: PullRequestAddress | null) {
    const [expandedFor, setExpandedFor] = useState<PullRequestAddress | null>(null)
    if (expandedFor && (!review || !sameReference(expandedFor, review))) {
        setExpandedFor(null)
    }

    if (!review) { return undefined }
    return {
        collapsed: expandedFor === null,
        toggle: () => setExpandedFor(expandedFor ? null : review),
    }
}
