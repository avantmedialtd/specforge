## MODIFIED Requirements

### Requirement: Embedded Image Reads Have Independent Resource and Privacy Guards

The service SHALL permit at most two embedded-image reads in flight and at most 120 outbound embedded-image GETs in a rolling hour, shared by its rich clients. Every checked redirect request SHALL count as one outbound GET. Waiting reads and every later hop SHALL recheck authority and budget before sending. These limits SHALL be independent of authenticated provider read budgets and SHALL not change provider poller deadlines. Preference/provider toggles and credential changes SHALL NOT reset the gate or its cooldowns during the service's lifetime.

A 429 SHALL set a per-origin cooldown from a valid Retry-After, capped at one hour, or 60 seconds when absent/invalid. During a cooldown or exhausted budget, the command SHALL answer deferred with a time and send nothing. No cooldown SHALL create an automatic retry timer.

The service SHALL keep no embedded-image bytes on disk or in a cross-read cache. Embedded-image request handling and its application/dev diagnostics SHALL NOT log raw source URLs/queries, request headers, image bytes or unfiltered transport errors; these SHALL likewise not appear in notices or journals. PR detail/image API logging SHALL use safe metadata rather than replies containing image sources or bytes. Read results SHALL distinguish stale/refused sources, unavailable/redirected/unsafe content, retryable failures and deferral without echoing the full source URL.

#### Scenario: Several windows share the public-image gate
- **WHEN** two service-side embedded-image reads are in flight and another window asks for one
- **THEN** the new read waits and rechecks its authority before it sends

#### Scenario: Exhaustion sends nothing and does not stall the poller
- **WHEN** 120 embedded-image GETs remain inside the rolling hour
- **THEN** a further read is deferred without network access
- **AND** provider pollers and authenticated reads retain their own unchanged budget rules

#### Scenario: An image-host cooldown is local to that origin
- **WHEN** an image host returns 429
- **THEN** that origin is held for its bounded cooldown
- **AND** another permitted host and the providers' polling are not held by that origin's deadline

#### Scenario: Toggling preferences does not reset admission limits
- **WHEN** the public-image budget or an origin cooldown is spent and a client toggles a preference/provider or saves a credential
- **THEN** that gate/cooldown still holds for its original lifetime and no request bypasses it

#### Scenario: Signed image URLs are not logged
- **WHEN** an image source contains a signed query and the read succeeds or fails in a development build
- **THEN** neither the source/query nor returned image bytes appear in API or transport logs

#### Scenario: Reading an image creates no persistent image cache
- **WHEN** a supported embedded image has been shown and its presentation closes
- **THEN** no image bytes remain in application settings, journals or a service image cache
