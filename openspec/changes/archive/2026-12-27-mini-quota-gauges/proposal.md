# Compact Usage Gauges in the Collapsed Sidebar

## Why

Entering a pull request collapses the sidebar to an icon strip, and the strip drops the Claude and ChatGPT usage gauges. A review is exactly when an agent is likely to be spending quota, so the reading disappears when it is most wanted, and getting it back means expanding the sidebar.

## What Changes

- Below Settings, each enabled provider shows one usage ring per window. The window label and percentage sit inside the ring. A full window shows its reset countdown.
- Each ring fills clockwise from the top, using the expanded bar's threshold colour. A tick marks elapsed time. The tooltip and accessible name include full labels, figures and status.

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="96" height="244" viewBox="0 0 48 122">
  <rect width="48" height="122" fill="#211f1d"/>
  <g fill="none" stroke="#504d49" stroke-width="3">
    <circle cx="24" cy="42" r="18"/><circle cx="24" cy="90" r="18"/>
    <circle cx="24" cy="42" r="18" stroke="#8cd9ab" stroke-dasharray="47.5 114" transform="rotate(-90 24 42)"/>
    <circle cx="24" cy="90" r="18" stroke="#ee827e" stroke-dasharray="105 114" transform="rotate(-90 24 90)"/>
  </g>
  <g font-family="sans-serif" font-size="11" text-anchor="middle" fill="#faf9f7">
    <text x="24" y="15" font-weight="bold">Claude</text>
    <text x="24" y="41">5h</text><text x="24" y="52">42%</text>
    <text x="24" y="89">wk</text><text x="24" y="100">93%</text>
  </g>
</svg>
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `spec-browser`: the collapsed sidebar keeps a compact form of the quota gauges instead of dropping them.

## Impact

Frontend only: `src/components/quotaMeter.tsx` (the compact gauge), the two quota pills, one prop from `App.tsx`, and styles. Both hosts (desktop and browser) share it. No new command, setting or request: the pills stay mounted and read as before.
