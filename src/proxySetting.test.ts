import { describe, expect, test } from "bun:test"
import { proxyStatusText } from "./proxySetting"

// `outbound-https-trust`: *A Proxy Is Honoured Only on Request* — the
// Settings row says what the environment offers.

describe("the proxy setting's status", () => {
    test("says the switch does nothing without a proxy variable", () => {
        const none = { variables: [], usable: false }
        const text = "No proxy variable is set in SpecForge's environment, so requests go direct either way."
        expect(proxyStatusText(none, false)).toBe(text)
        expect(proxyStatusText(none, true)).toBe(text)
    })

    test("names an ignored proxy while off and a used one while on", () => {
        const set = { variables: ["HTTPS_PROXY"], usable: true }
        expect(proxyStatusText(set, false)).toBe("HTTPS_PROXY is set and ignored: requests go direct.")
        expect(proxyStatusText(set, true)).toBe("Requests go through the proxy HTTPS_PROXY names.")
    })

    test("names every set variable", () => {
        expect(proxyStatusText({ variables: ["ALL_PROXY", "HTTP_PROXY"], usable: true }, true)).toBe(
            "Requests go through the proxy ALL_PROXY, HTTP_PROXY names.",
        )
    })

    test("says when the variable names no proxy SpecForge can use", () => {
        const socks = { variables: ["ALL_PROXY"], usable: false }
        const text =
            "ALL_PROXY is set, but not to an HTTP or HTTPS proxy SpecForge can use, so requests go direct either way."
        expect(proxyStatusText(socks, true)).toBe(text)
        expect(proxyStatusText(socks, false)).toBe(text)
    })
})
