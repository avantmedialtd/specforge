## MODIFIED Requirements

### Requirement: Desktop-Only Settings Are Hidden in the Web UI

Settings that have no meaning for a browser skin or carry native security authority SHALL be hidden when the UI is served over HTTP. These are launch-on-login, OS-level notifications, the embedded web server and its Tailscale options, tray behaviour, and every GitHub or BitBucket credential source state, field, save action, clear action and legacy-migration control. Hiding them SHALL reuse the existing convention of omitting a control when its backing operation is not applicable.

Provider enabled switches, review skip patterns and other non-secret integration settings SHALL remain available in their existing browser groups. When credential guidance is needed, a provider card SHALL state that credentials are managed in the desktop app, but SHALL NOT reveal a credential value or offer a mutation. A settings group that this rule leaves with no applicable setting SHALL itself be omitted from the settings view's group navigation (see the *Groups With Nothing to Offer Are Omitted* requirement in the `settings-view` capability), so the browser skin never offers an empty group.

#### Scenario: Launch-on-login is absent in the browser

- **WHEN** the Settings view renders in the web UI
- **THEN** the launch-on-login control is not shown
- **AND** the remaining applicable settings render and function normally

#### Scenario: Provider credential controls are absent in the browser

- **WHEN** the Integrations group renders in the web UI
- **THEN** it shows no GitHub token or BitBucket username/token field, active/stored source state, save action, clear action or legacy re-save control
- **AND** provider enabled switches and applicable non-secret settings remain

#### Scenario: The Desktop app group is absent in the browser

- **WHEN** the Settings view renders in the web UI
- **THEN** its group navigation offers no Desktop app group
- **AND** the launch-on-login, notifications and web-server settings appear in no other group
