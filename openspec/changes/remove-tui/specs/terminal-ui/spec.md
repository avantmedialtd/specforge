## REMOVED Requirements

### Requirement: Terminal Frontend Binary

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app. On a remote host, run `specforge-serve` and forward its port over SSH.

### Requirement: In-Process Shared Application Service

**Reason**: The terminal UI is removed.

**Migration**: None. The desktop app and the web server share one application service, as the `web-ui` capability requires.

### Requirement: Run Modes

**Reason**: The terminal UI is removed.

**Migration**: Nothing replaces `--status` and `--line`.

### Requirement: Master-Detail Browse and Screen Navigation

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Live Updates From the Watcher

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Terminal Dashboard Notes Disabled Workspaces

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Artifact Markdown Rendering

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Graceful Degradation

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Shared Configuration With Isolated Remote State

**Reason**: The terminal UI is removed.

**Migration**: None. Registered workspaces and settings stay in the shared configuration directory.

### Requirement: Read-Only Operation

**Reason**: The terminal UI is removed.

**Migration**: None. The desktop app and the browser skin never change a registered workspace either.

### Requirement: Workspace Management from the Terminal

**Reason**: The terminal UI is removed.

**Migration**: Manage workspaces in Settings, in the desktop app or the browser skin.

### Requirement: Colour Scheme Selection

**Reason**: The terminal UI is removed.

**Migration**: None. A stored `tui.json` is left in place and nothing reads it.

### Requirement: Progress Surfaces in the Terminal

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Terminal Settings Screen

**Reason**: The terminal UI is removed.

**Migration**: Change these settings in Settings, in the desktop app or the browser skin.

### Requirement: Rows Without OpenSpec in the Browse Tree

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Watcher Bursts Coalesce Into One Refresh

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Commit Graph Reloads Are Single-Flight and Current

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.

### Requirement: Rendering Work Is Reused Across Frames

**Reason**: The terminal UI is removed.

**Migration**: Use the desktop app, or `specforge-serve` in a browser.
