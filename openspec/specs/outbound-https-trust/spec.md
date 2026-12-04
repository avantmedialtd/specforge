# outbound-https-trust Specification

## Purpose
Define which root certificates SpecForge's outbound HTTPS clients trust — the bundled Mozilla set together with the operating system's trust store and `SSL_CERT_FILE` / `SSL_CERT_DIR` — so they connect wherever the machine itself trusts the presented chain, including behind TLS-inspecting corporate networks, without ever relaxing verification; and how the size of that root set is reported.

## Requirements

### Requirement: HTTPS Clients Trust Bundled and System Roots

Every outbound HTTPS client SpecForge uses SHALL verify the server's certificate chain and hostname against one root set: the bundled Mozilla roots together with the operating system's trusted roots. This covers the authenticated provider transport for BitBucket, GitHub and the usage-quota pollers, and the credentialless embedded-image transport (see the *Embedded Image Transport Cannot Reach Private Networks or Carry Credentials* requirement in the `pr-content-loading` capability). The system roots SHALL include the certificates named by the `SSL_CERT_FILE` and `SSL_CERT_DIR` environment variables when they are set.

$$\text{trusted} = \text{Mozilla} \cup \text{OS}$$

The root set SHALL be built at most once per process, on first use. A system certificate that cannot be parsed SHALL be skipped. When the system roots cannot be loaded at all, the root set SHALL be the bundled Mozilla roots alone. No setting, environment variable or failure SHALL disable or relax certificate or hostname verification.

#### Scenario: A corporate root in the system store is trusted

- **WHEN** a TLS-inspecting network presents `api.bitbucket.org` signed by a root CA installed in the system trust store, and not in the Mozilla set
- **THEN** the poller's requests complete and the snapshot is ok

#### Scenario: SSL_CERT_FILE adds a root

- **WHEN** `SSL_CERT_FILE` names a PEM file holding the root CA that signed the presented chain
- **THEN** the connection is trusted

#### Scenario: Public servers still work without system roots

- **WHEN** the system trust store is empty or unreadable and the server presents a chain to a Mozilla root
- **THEN** the connection is trusted

#### Scenario: An untrusted chain is still refused

- **WHEN** the server presents a self-signed certificate that is in neither the Mozilla set nor the system roots
- **THEN** the connection is refused and no request is sent over it

#### Scenario: The image transport uses the same roots

- **WHEN** an embedded image is read from a host whose chain ends at a root found only in the system store
- **THEN** the image transport trusts it, and every other rule of that transport still applies

### Requirement: The Root Set Is Reported Once

When the root set is first built, `specforge-serve` and the desktop application SHALL write one line to standard error stating how many bundled roots and how many system roots it holds, or that the system roots could not be loaded. The line SHALL be written at most once per process. The terminal frontend SHALL NOT write it.

#### Scenario: The startup line counts system roots

- **WHEN** `specforge-serve` makes its first HTTPS request on a machine whose system store holds 151 roots
- **THEN** standard error receives one line reporting the bundled count and 151 system roots
- **AND** no later request repeats it

#### Scenario: A missing system store is visible

- **WHEN** the system roots cannot be loaded
- **THEN** the line says so, and the bundled Mozilla roots are used alone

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
