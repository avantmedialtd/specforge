## MODIFIED Requirements

### Requirement: Side-Pane Visibility Toggles

The tree-navigation pane (sidebar) and the commit-graph rail SHALL each be independently hideable and restorable, in both the desktop application and the served web UI; the rail is hideable while it exists (see the *Rail Exists Only While Commit History Is On* requirement). Any combination of hidden/shown SHALL be reachable. With both side panes hidden, or with the sidebar hidden and the rail absent, the detail pane SHALL occupy the full window width. The detail pane itself SHALL NOT be hideable.

Each visibility SHALL be togglable by keyboard: Cmd+B (macOS) / Ctrl+B (Windows, Linux) for the sidebar, and Cmd+Alt+B (macOS) / Ctrl+Alt+B (Windows, Linux) for the rail, with the same bindings active in the served web UI. While the rail is absent, its binding SHALL change nothing.

Each expanded side pane SHALL display a collapse affordance (a chevron control) at its top. While a side pane is hidden, a restore affordance SHALL be displayed in the corresponding top corner of the detail pane (top-left for the sidebar, top-right for the rail), so that restoring a pane never requires a keyboard shortcut, a menu, or an application restart. An absent rail is not hidden, since there is nothing to restore, and SHALL display no restore affordance.

On a device that reports no hover capability, these collapse and restore affordances SHALL be rendered visibly at rest rather than being revealed by pointer hover, so that pane visibility stays operable where neither hover nor a hardware keyboard is available (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability).

Each pane's visibility SHALL persist across sessions in frontend view state, consistent with how the rail width persists (see the *Commit-Graph Rail Pane* requirement in the `commit-graph` capability); visibility SHALL NOT be stored in application settings. Whether commit history is on is a separate application setting, not part of the rail's visibility (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability). A hidden pane's width SHALL be preserved: restoring the pane SHALL bring back the width it had when hidden, clamped to the window's current constraints. A hidden pane's divider SHALL NOT be rendered.

Pane visibility is ambient view state: it SHALL NOT be part of the Address, the URL, or navigation history (see the `view-routing` capability), and navigating — including Back/Forward — SHALL NOT change pane visibility.

On entering a pull request in the main pane, a visible sidebar SHALL start collapsed to an icon strip. The strip SHALL offer an expand control, Dashboard, Archive and Settings, with accessible names, without the tree or resize divider; each quota strip gives way to its compact gauge (see *Compact Quota Gauges in the Collapsed Sidebar*). During review the sidebar chevron SHALL return the expanded sidebar to the strip. Collapse SHALL NOT hide the sidebar, change the saved visibility or expanded width, or persist outside that review.

On macOS in the desktop application, while the sidebar is hidden the detail pane SHALL reserve the top clearance for the window controls (traffic lights) and the titlebar drag strip that the sidebar normally provides, so that detail-pane content is not obscured.

#### Scenario: Sidebar toggles independently

- **WHEN** the user presses Cmd/Ctrl+B with the sidebar visible or activates the sidebar's collapse chevron outside a pull request
- **THEN** the sidebar and its divider are hidden and the detail pane widens to absorb the space
- **AND** the commit-graph rail's visibility is unchanged
- **AND** a restore affordance appears in the detail pane's top-left corner

#### Scenario: Rail toggles independently

- **WHEN** the rail exists and the user presses Cmd/Ctrl+Alt+B or activates the rail's collapse chevron
- **THEN** the rail and its divider are hidden and the detail pane widens to absorb the space
- **AND** the sidebar's visibility is unchanged
- **AND** a restore affordance appears in the detail pane's top-right corner

#### Scenario: Both panes hidden yields full-width content

- **WHEN** the sidebar and the rail are both hidden
- **THEN** the detail pane occupies the full window width
- **AND** restore affordances for both panes remain visible in the detail pane's top corners
- **AND** both keyboard toggles remain active

#### Scenario: Pane affordances are visible at rest without hover

- **WHEN** the served web UI is loaded on a device that reports no hover capability
- **THEN** the visible side panes' collapse chevrons are visible at rest
- **AND** activating one hides its pane and reveals a restore affordance that is likewise visible at rest
- **AND** the pane can be restored without a keyboard

#### Scenario: Restoring a pane recovers its previous width

- **WHEN** the user hides a side pane and later restores it
- **THEN** the pane returns at the width it had when hidden, clamped to fit the current window

#### Scenario: Visibility persists across sessions

- **WHEN** the user hides the rail and quits the application
- **AND** relaunches it
- **THEN** the rail is still hidden and the sidebar is still visible

#### Scenario: Navigation does not change visibility

- **WHEN** a side pane is hidden
- **AND** the user navigates to any address, including via Back/Forward
- **THEN** the pane remains hidden and the address is unaffected by pane visibility

#### Scenario: Opening a pull request makes room for review

- **WHEN** a tree row, header chip, direct link or history navigation opens a pull request in the main pane
- **THEN** a visible sidebar becomes a narrow strip with working icons for Expand sidebar, Dashboard, Archive and Settings
- **AND** the tree, expanded quota strips, resize divider and floating restore control are absent from view
- **AND** the rail's visibility is unchanged

#### Scenario: Expanding the sidebar during review

- **WHEN** the user expands the sidebar while reading a pull request
- **THEN** the sidebar returns at its previous width subject to window constraints and reveals the selected pull request if listed
- **AND** a refresh or canonical spelling of the same pull request keeps the sidebar open
- **AND** opening a different pull request collapses it again

#### Scenario: Automatic collapse lasts only for the visit

- **WHEN** the sidebar was visible before opening a pull request and the user goes Back to the Dashboard without toggling it
- **THEN** the sidebar is expanded again
- **AND** going Forward to the pull request collapses it again

#### Scenario: Opening a detached review

- **WHEN** the user opens a pull request in a separate window or tab
- **THEN** the original window's sidebar visibility is unchanged

#### Scenario: Hidden sidebar keeps macOS window controls clear

- **WHEN** the sidebar is hidden in the desktop application on macOS
- **THEN** the detail pane's content starts below the traffic-light / titlebar drag area rather than underneath it

#### Scenario: Hidden sidebar with no rail yields full-width content

- **WHEN** the sidebar is hidden and the rail is absent
- **THEN** the detail pane occupies the full window width
- **AND** only the sidebar's restore affordance is displayed
- **AND** pressing Cmd/Ctrl+Alt+B changes nothing

## ADDED Requirements

### Requirement: Compact Quota Gauges in the Collapsed Sidebar

Below Settings, the collapsed sidebar SHALL show each enabled provider's short name and one ring per window in expanded order. Each ring SHALL fill clockwise from the top using the bar's threshold colours, mark elapsed time when known and enclose its label and percentage or reset countdown. The tooltip and accessible name SHALL give full names and readings. The gauges SHALL NOT take keyboard focus or trigger extra requests.

#### Scenario: Usage stays visible in the collapsed sidebar
- **WHEN** Claude quota tracking is on with a 5-hour window at 42% and a weekly window at 93%, and the reader opens a pull request
- **THEN** the icon strip shows a "Claude" compact gauge below Settings with a green ring and a red ring
- **AND** "5h 42%" and "wk 93%" are visible inside the respective rings and included in the tooltip and accessible name

#### Scenario: A model has reached its weekly limit
- **WHEN** Claude reports a fully used model window that resets in 50 minutes
- **THEN** the model label and "0:50" appear inside its full red ring
- **AND** the tooltip and accessible name give the full model name and explain the countdown

#### Scenario: The reset time is unknown
- **WHEN** a window is fully consumed and has no known reset time
- **THEN** the gauge shows "full" and omits the time marker

#### Scenario: The latest read failed
- **WHEN** the provider has a stale snapshot
- **THEN** the gauge is dimmed and the tooltip and accessible name say it is updating

#### Scenario: A provider has no current reading
- **WHEN** a provider is signed out or unavailable
- **THEN** its label and a dash replace the rings and the tooltip and accessible name explain why

#### Scenario: Both providers in the collapsed sidebar
- **WHEN** both quota features are on and the sidebar is collapsed
- **THEN** the strip shows the Claude compact gauge above the ChatGPT one, each with its own label

#### Scenario: No gauge for a provider that is off
- **WHEN** neither quota feature is on and the sidebar is collapsed
- **THEN** the strip shows no compact gauge
