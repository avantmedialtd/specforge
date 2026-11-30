# application-menu Specification

## Purpose

Defines the macOS application menu SpecForge installs in the system menu bar in place of Tauri's auto-generated default: the SpecForge submenu whose About item opens the native About panel from an `AboutMetadata` value (product name, runtime-read package version, copyright, and a credits block carrying the OpenSpec tagline, the canonical repository URL, and the MIT license line), the rebuilt Edit and Window submenus that keep the standard editing shortcuts, Minimize, and the system Windows-menu role working once the default is discarded, and a View submenu whose Cmd+B and Cmd+Alt+B items emit pane-toggle events to the webview. The menu is macOS-only; Windows and Linux install none, so those platforms have no View submenu. It does not own the tray icon's own context menu, nor the pane-visibility behaviour the View items trigger.

## Requirements

### Requirement: Custom macOS Application Menu

On macOS, the application SHALL install its own application menu rather than relying on Tauri's auto-generated default menu, so that the About item can carry enriched metadata. The custom menu SHALL be installed only on macOS; on other platforms the application SHALL NOT install a custom menu (a custom `Menu` would render as a window menu bar, which is inappropriate for a tray-resident application).

The custom menu SHALL contain at least three submenus: an application ("SpecForge") submenu, an Edit submenu, and a Window submenu.

#### Scenario: macOS installs a custom application menu

- **WHEN** the application launches on macOS
- **THEN** the menu bar's application submenu is the application's own menu, not Tauri's unmodified auto-default
- **AND** the application submenu's first item is "About SpecForge"

#### Scenario: Non-macOS platforms install no custom menu

- **WHEN** the application launches on Windows or Linux
- **THEN** the application installs no custom menu
- **AND** no application-provided window menu bar appears

### Requirement: Enriched About Panel

The "About SpecForge" application-menu item SHALL open the native macOS About panel populated from an `AboutMetadata` value. Because the native macOS panel renders only `name`, `version`, `short_version`, `copyright`, `icon`, and `credits`, the metadata SHALL set the product name "SpecForge", the application version, a copyright line, and a `credits` block. The `credits` block SHALL contain a tagline naming the OpenSpec format the application reads, the canonical repository URL, and an MIT license indication. The version SHALL be read at runtime from the application's package version so it cannot drift from the shipped bundle version. The `AboutMetadata` fields the native macOS panel does not render (`comments`, `website`, `website_label`, `license`, `authors`) SHALL NOT be relied upon to surface content on macOS.

#### Scenario: About panel shows enriched metadata

- **WHEN** the user selects "About SpecForge" from the application menu on macOS
- **THEN** the native About panel opens
- **AND** it displays the name "SpecForge", the application version, and the copyright line
- **AND** its credits text contains the OpenSpec tagline, the repository URL, and the MIT license line

#### Scenario: Version is read at runtime

- **WHEN** the About panel renders the version
- **THEN** the value equals the application's package version (e.g. `0.1.0`) read at runtime, not a separately hardcoded string

#### Scenario: Repository URL is canonical

- **WHEN** the About panel's credits text is shown
- **THEN** it contains the canonical SpecForge repository URL as text (the native panel does not render it as a clickable link)
- **AND** that URL agrees with `bundle.homepage` in the Tauri configuration

### Requirement: Standard Edit and Window Items Preserved

Because installing a custom menu replaces Tauri's auto-default menu, the custom menu SHALL reconstruct the standard editing and window items so that system shortcuts continue to work. The Edit submenu SHALL include Undo, Redo, Cut, Copy, Paste, and Select All. The Window submenu SHALL include Minimize and Close, and SHALL be registered as the macOS Windows menu (via the framework's window-submenu id) so the system attaches the standard Windows-menu role.

The Close item SHALL be the framework's predefined close-window action, which issues a close request to the focused window. It SHALL NOT branch on which window is focused. Each window kind's response to a close request is already decided by that window's own event handling: the main window intercepts the request and hides, so that the tray indicator and the filesystem watcher keep running (see the *Window State Persistence* requirement in the `spec-browser` capability and the tray behaviour in the `tray-indicator` capability), while a reader window installs no such interception and is destroyed (see the *Dismissing a Reader Window Destroys It* requirement in the `reader-window` capability). Placing that decision in the menu as well would duplicate it in a second location, where it could silently disagree with the first.

#### Scenario: Text-editing shortcuts work in app inputs

- **WHEN** a text input is focused in the application (for example the workspace-rename field in Settings) on macOS
- **THEN** Cut, Copy, Paste, and Select All operate via their standard keyboard shortcuts
- **AND** Undo and Redo are available

#### Scenario: Minimize shortcut works

- **WHEN** the main window is focused on macOS
- **THEN** the standard Minimize shortcut minimizes the window

#### Scenario: Close hides the main window rather than destroying it

- **WHEN** the main window is focused on macOS and the user invokes Close
- **THEN** the main window is hidden
- **AND** SpecForge continues running, with its tray indicator and filesystem watcher intact

#### Scenario: Close destroys a focused reader window

- **WHEN** a reader window is focused on macOS and the user invokes Close
- **THEN** that reader window is destroyed
- **AND** the main window's visibility is unaffected

#### Scenario: The menu does not decide close behaviour per window

- **WHEN** the Close item is invoked
- **THEN** it issues a close request to the focused window without inspecting which window that is
- **AND** the differing outcomes follow from each window's own close-request handling

#### Scenario: Window submenu carries the macOS Windows-menu role

- **WHEN** the application menu is installed on macOS
- **THEN** the Window submenu is registered as the system Windows menu
- **AND** the system-managed Windows-menu behaviour (Zoom, Bring All to Front, the open-window list) is attached rather than lost by replacing the auto-default menu

#### Scenario: Open reader windows appear in the system window list

- **WHEN** one or more reader windows are open on macOS
- **THEN** each appears in the Window submenu's system-managed open-window list alongside the main window

### Requirement: View Submenu Pane Toggles

On macOS, the custom application menu SHALL include a View submenu containing two items: "Toggle Sidebar" with the Cmd+B accelerator, and "Toggle Commit Rail" with the Cmd+Alt+B accelerator. Activating an item SHALL toggle the visibility of the corresponding pane in the main window (see the *Side-Pane Visibility Toggles* requirement in the `spec-browser` capability), showing the main window first if it is hidden. While the main window has no rail (see the *Rail Exists Only While Commit History Is On* requirement in the `spec-browser` capability), activating "Toggle Commit Rail" SHALL still show the main window first if it is hidden, and SHALL change no pane's visibility.

The menu items SHALL reach the frontend by emitting an event to the webview; the event name SHALL be defined once on the Rust side and mirrored in the frontend's shared types, consistent with the existing cache-event bridge.

A single keypress of an accelerator SHALL produce exactly one toggle: the native menu accelerator and any in-webview handling of the same key combination SHALL NOT both fire for one keypress.

Because the custom menu is macOS-only (see the *Custom macOS Application Menu* requirement), no View submenu exists on Windows or Linux; those platforms rely on the keyboard bindings and on-screen affordances specified in the `spec-browser` capability.

#### Scenario: View menu toggles the sidebar

- **WHEN** the user selects View → Toggle Sidebar on macOS
- **THEN** the main window's sidebar visibility flips
- **AND** the commit rail's visibility is unchanged

#### Scenario: View menu toggles the commit rail

- **WHEN** the main window has a rail
- **AND** the user selects View → Toggle Commit Rail on macOS
- **THEN** the main window's commit-rail visibility flips
- **AND** the sidebar's visibility is unchanged

#### Scenario: Accelerator fires exactly one toggle

- **WHEN** the user presses Cmd+B once with the main window focused on macOS
- **THEN** the sidebar's visibility flips exactly once

#### Scenario: Toggle Commit Rail without a rail changes nothing

- **WHEN** the main window has no rail
- **AND** the user selects View → Toggle Commit Rail on macOS
- **THEN** no pane's visibility changes
- **AND** no rail, rail divider or rail restore affordance appears

### Requirement: Settings Menu Item

On macOS, the application submenu SHALL include a "Settings…" item with the Cmd+, accelerator. It SHALL sit between "About SpecForge" and the Services item, with a separator on either side, where macOS places an application's settings item.

Activating the item SHALL show and focus the main window, including when the main window is hidden or a reader window is focused, and SHALL show the Settings view there:

- When the main window is not already showing the Settings view, it SHALL open at the Workspaces group (see the *Entry Points Open the Workspaces Group* requirement in the `settings-view` capability).
- When the main window is already showing the Settings view, the group already shown SHALL remain shown.

The item SHALL reach the frontend by emitting an event to the webview. The event name SHALL be defined once on the Rust side and mirrored in the frontend's shared types, consistent with the View submenu's pane toggles (see the *View Submenu Pane Toggles* requirement). A single keypress of Cmd+, SHALL open the Settings view exactly once: no in-webview handling of the same key combination SHALL also act on it.

Because the custom menu is macOS-only (see the *Custom macOS Application Menu* requirement), no Settings… item exists on Windows or Linux. Those platforms reach Settings through the sidebar Settings entrypoint.

#### Scenario: Settings… opens the Workspaces group

- **WHEN** the main window is showing an artifact and the user selects SpecForge → Settings… on macOS
- **THEN** the main window shows the Settings view at its Workspaces group

#### Scenario: Settings… reaches a hidden main window

- **WHEN** the main window is hidden and a reader window is focused on macOS
- **AND** the user presses Cmd+,
- **THEN** the main window is shown and focused
- **AND** it shows the Settings view

#### Scenario: Settings… keeps the group already shown

- **WHEN** the main window is showing the Settings view's Integrations group and the user presses Cmd+, on macOS
- **THEN** the Integrations group remains shown

#### Scenario: One keypress opens Settings once

- **WHEN** the user presses Cmd+, once with the main window focused on macOS
- **THEN** the Settings view is opened by exactly one navigation

#### Scenario: The item sits after About

- **WHEN** the application menu is installed on macOS
- **THEN** the application submenu's first item is "About SpecForge"
- **AND** "Settings…" follows it, separated from it and from the Services item
