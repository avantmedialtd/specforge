# Design

## Context

Both pollers already call `refresh_interval(settings.<provider>_refresh_secs())` on every two-second tick and floor the result at 60 seconds. The setting is persisted and served by each configuration getter; only a writer and a control are missing.

## Decisions

**D1. One setter per provider, in `SettingsStore`.** The validation and the write live in `openspec-app`, so both transports refuse the same values. The setters do not go through `AppService`: unlike the enabled flag or a credential, an interval changes no cache, no generation and no deadline, and the poller picks it up from the store on its next tick.

**D2. The setter refuses rather than clamps.** The accepted range starts at the pollers' own floor, so what the field shows is always what the poller does. A clamp would store 60 for a typed 30 and leave the field disagreeing with what was typed. The poller's floor stays, for a hand-edited file. The upper end, one day, keeps a typo from silently switching refreshes off.

**D3. Seconds, as stored.** The WSL poll interval is already edited in seconds, and the stored unit needs no migration.

**D4. No event.** Settings re-reads each provider's configuration on every mount, as it does for the rest of the card. Another open Settings view shows the new interval when it is next opened.

**D5. Both hosts.** The interval is a non-secret setting like the switch, so the browser card offers it. The terminal keeps only the toggle.

## Risks

A BitBucket account with many workspaces at a 60-second interval spends more of its hourly limit; that is already true of a hand-edited file, and the shared deadline backs the poller off when the limit is reached.
