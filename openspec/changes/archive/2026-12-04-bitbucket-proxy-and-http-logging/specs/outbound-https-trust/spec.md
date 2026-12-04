## ADDED Requirements

### Requirement: A Proxy Is Honoured Only on Request

The authenticated provider transport for BitBucket, GitHub and the usage-quota pollers SHALL send its requests directly to the provider unless the **Use the environment's proxy** setting is on. The setting SHALL be off by default and for a settings file written before it existed, and while it is off an exported proxy variable SHALL have no effect on any request.

While it is on, the provider transport SHALL send its requests through the proxy SpecForge's environment names: the first usable value of `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY`, each read in upper and then lower case, and a host that `NO_PROXY` names SHALL still be reached directly. When no such value can be read as a proxy, requests SHALL go directly. Only HTTP and HTTPS proxies are supported. The environment SHALL be read at most once per process.

A change to the setting SHALL apply to the next request, without a restart, on every frontend of the service. A request SHALL NOT be sent on a connection that was opened under the other posture.

The proxy SHALL change nothing else about a request. The server's certificate chain and hostname SHALL still be verified against the root set of the *HTTPS Clients Trust Bundled and System Roots* requirement, each provider's redirect rule SHALL still hold, and the credential SHALL still be sent only in the request's own `Authorization` header, inside the TLS session with the provider.

The credentialless embedded-image transport SHALL NOT use a proxy, whatever the setting or the environment says (see the *Embedded Image Transport Cannot Reach Private Networks or Carry Credentials* requirement in the `pr-content-loading` capability).

#### Scenario: An exported proxy alone changes nothing

- **WHEN** `HTTPS_PROXY` is set and the setting is off
- **THEN** the BitBucket poller's requests go directly to `api.bitbucket.org` and the proxy receives nothing

#### Scenario: The setting sends requests through the proxy

- **WHEN** the setting is on and `HTTPS_PROXY` names an HTTP proxy
- **THEN** the BitBucket poller's requests reach `api.bitbucket.org` through a tunnel that proxy opens
- **AND** the chain presented inside the tunnel is verified against the same root set
- **AND** the proxy is sent no `Authorization` header

#### Scenario: The setting without a proxy goes direct

- **WHEN** the setting is on and no proxy variable is set
- **THEN** requests go directly to the provider

#### Scenario: Turning the setting on applies without a restart

- **WHEN** the user turns the setting on while `specforge-serve` is running with `HTTPS_PROXY` set
- **THEN** the poller's next refresh goes through the proxy

#### Scenario: The image transport stays direct

- **WHEN** the setting is on, `HTTPS_PROXY` is set and an embedded image is read
- **THEN** the image request goes directly to its checked address and the proxy receives nothing

### Requirement: The Proxy Setting Is Offered in Settings

The desktop application and the browser skin SHALL offer the proxy setting as one switch, **Use the environment's proxy**, in the Integrations group of the Settings view (see the *Settings Are Organised Into Groups* requirement in the `settings-view` capability). The switch SHALL persist on change and report a failed write on its row, as every switch does.

The row SHALL say what the serving machine's environment offers the setting: that no proxy variable is set, so requests go direct either way; that a variable is set but names no proxy SpecForge can use; that a variable is set and ignored, while the setting is off; or that requests go through the proxy the variable names, while it is on. It SHALL name the variables that are set and SHALL NOT show the value of any of them. No command SHALL return a proxy variable's value.

#### Scenario: The row names an ignored proxy

- **WHEN** Settings shows Integrations on a machine where `HTTPS_PROXY=http://user:secret@proxy.corp:8080` is set and the setting is off
- **THEN** the row says `HTTPS_PROXY` is set and ignored
- **AND** neither `secret` nor `proxy.corp` appears anywhere in the view

#### Scenario: The row says when the switch can do nothing

- **WHEN** no proxy variable is set in SpecForge's environment
- **THEN** the row says so, and that requests go direct either way

#### Scenario: The browser skin offers the switch

- **WHEN** a browser tab served by `specforge-serve` turns the switch on
- **THEN** the setting is stored and the server's next provider request follows it

### Requirement: The Proxy Posture Is Reported

When the service starts, and whenever the proxy setting changes, `specforge-serve` and the desktop application SHALL write at most one line to standard error, saying whether an exported proxy is ignored or used. The line SHALL name the proxy variables that are set and SHALL NOT contain the value of any of them. The terminal frontend SHALL NOT write it.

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
