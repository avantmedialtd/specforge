## 1. Website

- [x] 1.1 Update `site/pages/index`, `site/pages/docs/+Page.tsx`, `site/pages/docs/dashboard`, and `site/src/site-config.ts` with the queue and local versus provider actions (`marketing-site`: *Readers can find work awaiting review*, *Read-only is framed as a design choice*).
- [x] 1.2 Update `site/pages/docs/{pull-requests,web-ui,workspaces,settings,commit-graph}` and metadata for current review controls, navigation, provider access and preview availability (`marketing-site`: *Pull-request review is documented*, *Both usage-quota gauges are documented accurately*, *Documentation distinguishes features awaiting release*).
- [x] 1.3 Recapture `site/public/shots/` and update `site/CAPTURES.md` and `site/src/site-config.ts` (`marketing-site`: *The landing page shows the application itself*).

## 2. Verification

- [x] 2.1 Update `site/e2e/tests/{landing,routes}.spec.ts` to pin the current review and network behaviour.
- [x] 2.2 Run site type, spelling, build and Playwright checks; inspect desktop and mobile previews and both schemes. Run `bun run build` and `cargo test` for the app used to capture the site.
