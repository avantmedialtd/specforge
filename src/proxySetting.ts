// The words the proxy setting's row says about SpecForge's environment
// (`outbound-https-trust`: *A Proxy Is Honoured Only on Request*). Pure, and
// tested in `proxySetting.test.ts`.
//
// The setting only ever selects the proxy the environment already names, so
// the row says what that environment offers: without it a switch that does
// nothing (a desktop app launched from the Dock usually has no proxy variable
// at all) would look like one that works.

import type { ProxyConfigView } from "./types"

/// What the environment offers the setting, and what the setting does with
/// it. `enabled` is the switch as shown, which leads the stored value while a
/// write is in flight.
export function proxyStatusText(
    environment: Pick<ProxyConfigView, "variables" | "usable">,
    enabled: boolean,
): string {
    const names = environment.variables.join(", ")
    if (environment.variables.length === 0) {
        return "No proxy variable is set in SpecForge's environment, so requests go direct either way."
    }
    if (!environment.usable) {
        return `${names} is set, but not to an HTTP or HTTPS proxy SpecForge can use, so requests go direct either way.`
    }
    if (enabled) {
        return `Requests go through the proxy ${names} names.`
    }
    return `${names} is set and ignored: requests go direct.`
}
