## 1. Compact gauge

- [x] 1.1 Share `WindowRow` and the notice in `src/components/quotaMeter.tsx` between layouts, keeping full accessible names and tooltips (`spec-browser`: *Compact Quota Gauges in the Collapsed Sidebar*).
- [x] 1.2 Pass the review state from `src/App.tsx` to `QuotaPill.tsx` and `ChatGptQuotaPill.tsx` without restarting subscriptions (`spec-browser`: *Side-Pane Visibility Toggles*).
- [x] 1.3 Draw compact rings around each window label and figure in `src/components/quotaMeter.tsx` and `src/styles/base.css` for the 48px strip and short windows (`spec-browser`: *Compact Quota Gauges in the Collapsed Sidebar*).

## 2. Verification

- [x] 2.1 Cover rings, countdowns and unavailable states in `src/components/quotaMeter.test.tsx` and `src/components/QuotaPill.stories.tsx`.
- [x] 2.2 Run `bun run lint`, `bun test`, `bun run build` and validate the OpenSpec change. Check both providers, collapse and expansion in the running pull-request view.
