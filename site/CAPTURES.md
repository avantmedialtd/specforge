# Captures

Every image in `public/shots/` is a capture of the running application, not a mock-up. The
landing page shows them through `src/components/Shot.tsx` and
`src/components/ThemeGallery.tsx`; `src/site-config.ts` (`SHOTS`, `THEME_SHOTS`)
names each file and declares its dimensions and alternative text.

| File | View | Viewport |
|---|---|---|
| `hero-{light,dark}.webp` | Proposal with a rendered diagram | 1320 × 830 |
| `read-{light,dark}.webp` | The same change’s task list | 1320 × 760 |
| `trace-{light,dark}.webp` | A commit opened from the graph, with its diff | 1320 × 760 |
| `review-{light,dark}.webp` | Files with wrap enabled, viewing progress and the Review control | 1320 × 760 |
| `track-{light,dark}.webp` | The Dashboard with Recently updated and Waiting on you | 1320 × 760 |
| `theme-<id>.webp` | The task list in each theme, one scheme each | 1320 × 760 |

## Retaking them

A capture goes stale when the interface it shows changes. Retake the set rather
than one file, so the five views keep telling the story of one change.

1. Run the application from the commit you are capturing, with the SpecForge
   repository registered as a workspace and one change in flight.
2. Drive the browser skin with a headless browser at the viewport above and a
   device scale factor of 2, once with `prefers-color-scheme: light` and once
   with `dark`. Set the theme through Settings, or by answering the
   `get_appearance` command.
3. **Show only this repository.** A developer's machine has other workspaces
   registered, and their names must not reach a public page. Filter the
   responses of `list_workspaces`, `get_workspace_views`, `get_dashboard`,
   `get_commit_garden` and the pull-request lists down to SpecForge before the
   page renders them.
4. Convert with `cwebp -q 80 -m 6`. The whole directory should stay under about
   3 MB; the hero is the only image loaded eagerly.
5. Update the dimensions in `site-config.ts` if the viewport changed. The
   declared size reserves the layout before the file arrives.

This set uses the v0.30.1 browser bundle and a local server with an isolated
home. In a disposable clone at `c14e957` (PR #55), move the archived
`dashboard-pr-updates` change back to the active directory and leave the two
verification tasks open. The graph shows `src/App.tsx`; Files shows
`src/components/WorkspaceTree.tsx` from the same commit.

For a repeatable review, intercept the browser's provider reads with public
PR data (here #50, #51, #52 and #55), using the commit detail as the diff.
Stage the open requests, checks, timestamps, Dashboard counts and viewed marks
for the example. Omit personal identities. Keep real integrations off and
block provider writes.

The 1200 × 630 link preview in `public/og-specforge.png` uses the upper
portion of `review-dark.webp` under the product mark and headline. Update
`defaultOgImage.alt` in `src/render-config.ts` when changing its subject.
