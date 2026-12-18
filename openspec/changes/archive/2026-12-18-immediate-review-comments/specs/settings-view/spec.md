## MODIFIED Requirements

### Requirement: Provider Credential Editing Is Desktop-Only

GitHub and BitBucket credential fields, active/stored source state, save actions, clear actions and legacy re-save prompts SHALL render only in the native desktop Settings view. The browser skin SHALL keep the integrations' enabled switches and descriptions, but SHALL render no credential value, source state, field or mutation control. It SHALL state that provider credentials are managed in the desktop app when guidance is needed. The terminal frontend SHALL retain only its existing provider enabled toggles and SHALL expose no credential source, field, save or clear operation.

This host boundary SHALL apply whether the active credential comes from the environment, the operating-system credential store or legacy plaintext settings. Hiding the controls SHALL be backed by absent web-dispatch operations and native-only API guards (see the *Command Transport Mirrors the Desktop Command Surface* requirement in the `web-ui` capability), not by CSS alone.

#### Scenario: Browser integrations have no credential editor

- **WHEN** the Integrations group renders in the browser skin with GitHub enabled
- **THEN** it shows the enabled switch and applicable non-secret integration information
- **AND** it shows no token field, save action, clear action or legacy re-save control

#### Scenario: Native Settings can replace a legacy credential

- **WHEN** native Settings reports that a GitHub or BitBucket credential comes from legacy plaintext settings
- **THEN** it offers an explicit re-save path to the operating-system credential store
- **AND** it never fills the credential field with the old secret

#### Scenario: Hiding a control is not the boundary

- **WHEN** browser code attempts to call a provider credential setter directly
- **THEN** the frontend refuses the native-only call and the web server has no matching dispatch operation

#### Scenario: Terminal settings cannot edit a credential

- **WHEN** the terminal Settings screen shows the GitHub and BitBucket integrations
- **THEN** it offers their enabled toggles but no credential value, source, field, save action or clear action
