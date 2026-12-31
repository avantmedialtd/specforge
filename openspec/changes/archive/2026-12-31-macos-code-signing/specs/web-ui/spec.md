## ADDED Requirements

### Requirement: Tailscale Discovery Without A Shell Path

On macOS, discovery of the host's Tailscale name SHALL NOT depend on the `PATH` a login shell sets. When `PATH` holds no Tailscale CLI, discovery SHALL try the CLI's known install locations. The bound on discovery SHALL cover all attempts together, and a CLI that was found but failed SHALL NOT be followed by another.

#### Scenario: The app is started from the Dock

- **WHEN** Tailscale Serve support is enabled with no manual name, the app's `PATH` holds only the system directories, and the CLI is at `/usr/local/bin/tailscale`
- **THEN** the host's Tailscale name is resolved and trusted

#### Scenario: Tailscale is not installed

- **WHEN** no known location holds the CLI
- **THEN** discovery resolves no name and no tailnet authority is trusted
