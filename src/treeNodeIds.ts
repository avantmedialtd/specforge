// The workspace tree's node ids: stable React keys, the rows' keyboard
// identity (`data-node-id`), and what a reveal path is made of. Each helper
// composes on the one above, so a second-level row's id embeds its container.
// Nothing is persisted under these ids (design D6): the tree has no
// disclosure state, and favorites key on the change row id in their own list.
//
// Kept apart from `WorkspaceTree.tsx` so the pure modules that name a row
// (`routing/nodeId.ts`, `pullRequestTree.ts`) use the very helpers the tree
// renders with, and an address-derived id can never drift from a rendered one,
// without importing the component.

export const flatWorkspaceId = (uri: string) => `flat:${uri}`
export const repoId = (id: string) => `repo:${id}`
/// A repo group's change row: one per LOGICAL change, whatever its rendered
/// instance count (`spec-browser`: *Workspace Tree Hierarchy*).
export const logicalChangeId = (rid: string, name: string) => `${repoId(rid)}/lc:${name}`
/// A flat workspace's change row. `containerId` is the flat-workspace id.
export const changeRowId = (containerId: string, changeId: string) =>
    `${containerId}/change:${changeId}`
