## MODIFIED Requirements

### Requirement: The Root Set Is Reported Once

When the root set is first built, `specforge-serve` and the desktop application SHALL write one line to standard error stating how many bundled roots and how many system roots it holds, or that the system roots could not be loaded. The line SHALL be written at most once per process.

#### Scenario: The startup line counts system roots

- **WHEN** `specforge-serve` makes its first HTTPS request on a machine whose system store holds 151 roots
- **THEN** standard error receives one line reporting the bundled count and 151 system roots
- **AND** no later request repeats it

#### Scenario: A missing system store is visible

- **WHEN** the system roots cannot be loaded
- **THEN** the line says so, and the bundled Mozilla roots are used alone

### Requirement: The Proxy Posture Is Reported

When the service starts, and whenever the proxy setting changes, `specforge-serve` and the desktop application SHALL write at most one line to standard error, saying whether an exported proxy is ignored or used. The line SHALL name the proxy variables that are set and SHALL NOT contain the value of any of them.

#### Scenario: An ignored proxy is named

- **WHEN** `specforge-serve` starts with `HTTPS_PROXY=http://user:secret@proxy.corp:8080` set and the setting off
- **THEN** standard error receives one line naming `HTTPS_PROXY` and where the setting is
- **AND** the line contains neither `secret` nor `proxy.corp`

#### Scenario: A honoured proxy is reported

- **WHEN** the setting is turned on while `HTTPS_PROXY` is set
- **THEN** standard error receives one line saying provider requests go through the proxy

#### Scenario: A setting without a proxy is reported

- **WHEN** the service starts with the setting on and no proxy variable that can be read as a proxy
- **THEN** standard error receives one line saying requests go direct

#### Scenario: No proxy, no line

- **WHEN** no proxy variable is set and the setting is off
- **THEN** no proxy line is written
