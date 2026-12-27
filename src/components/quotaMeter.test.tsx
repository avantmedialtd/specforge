import { describe, expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import { QuotaGauge, QuotaNotice, windowSummary, type MeterRow } from "./quotaMeter"

// `spec-browser`: *Side-Pane Visibility Toggles* — the compact gauge of the
// collapsed sidebar, as `react-dom/server` renders it.

const NOW_MS = Date.UTC(2026, 0, 15, 12, 0, 0)
const NOW_UNIX = NOW_MS / 1000
const WEEK = 7 * 86400

const ROWS: MeterRow[] = [
    { label: "5h", win: { utilization: 42, resetsAtUnix: NOW_UNIX + 2.5 * 3600 }, segments: 5, lengthSecs: 5 * 3600 },
    { label: "wk", win: { utilization: 71, resetsAtUnix: null }, segments: 7, lengthSecs: WEEK },
    { label: "Fable", win: { utilization: 100, resetsAtUnix: NOW_UNIX + 50 * 60 }, segments: 7, lengthSecs: WEEK },
]

describe("windowSummary", () => {
    test("a window with budget left reads as its percentage", () => {
        expect(windowSummary("5h", { utilization: 99, resetsAtUnix: NOW_UNIX + 60 }, NOW_MS)).toBe("5h 99%")
    })

    test("a spent window reads as its reset countdown", () => {
        expect(windowSummary("wk", { utilization: 100, resetsAtUnix: NOW_UNIX + 50 * 60 }, NOW_MS)).toBe(
            "wk full, resets in 0:50",
        )
    })

    test("a spent window with no reset time just reads as full", () => {
        expect(windowSummary("wk", { utilization: 100, resetsAtUnix: null }, NOW_MS)).toBe("wk full")
    })
})

describe("QuotaGauge", () => {
    const html = renderToStaticMarkup(
        <QuotaGauge provider="Claude" compact rows={ROWS} stale={false} nowMs={NOW_MS} />,
    )

    test("names every window's figure for assistive technology and the tooltip", () => {
        expect(html).toContain('aria-label="Claude usage: 5h 42%; wk 71%; Fable full, resets in 0:50"')
        expect(html).toContain('title="Claude usage\n5h 42%\nwk 71%\nFable full, resets in 0:50"')
        expect(html).not.toContain("tabindex")
    })

    test("shows labels, percentages and an exhausted window's countdown without hover", () => {
        expect(html).toContain('data-compact="true"')
        for (const label of ["5h", "wk", "Fable"]) {
            expect(html).toContain(`<span class="quota-ring-label">${label}</span>`)
        }
        for (const value of ["42%", "71%", "0:50"]) {
            expect(html).toContain(`<span class="quota-ring-value">${value}</span>`)
        }
        expect(html).not.toContain(">100%<")
    })

    test("draws one clockwise ring per window with the expanded bar's threshold colour", () => {
        expect(html.match(/class="quota-ring"/g)).toHaveLength(3)
        expect(html.match(/rotate\(-90 20 20\)/g)).toHaveLength(3)
        expect(html).toMatch(/quota-meter-fill--green[^>]+stroke-dasharray="42 100"/)
        expect(html).toMatch(/quota-meter-fill--orange[^>]+stroke-dasharray="71 100"/)
        expect(html).toMatch(/quota-meter-fill--red[^>]+stroke-dasharray="100 100"/)
    })

    test("zero usage has no coloured cap and an unknown reset has no tick", () => {
        const row = { ...ROWS[0]!, win: { utilization: 0, resetsAtUnix: null } }
        const empty = renderToStaticMarkup(
            <QuotaGauge provider="Claude" compact rows={[row]} stale={false} nowMs={NOW_MS} />,
        )
        expect(empty).toContain(">0%</span>")
        expect(empty).not.toContain("stroke-dasharray")
        expect(empty).not.toContain("<path")
    })

    test("marks elapsed time only on a window whose reset is known", () => {
        expect(html.match(/<path /g)).toHaveLength(2)
        expect(html).toContain('transform="rotate(180 20 20)"')
    })

    test("expanded gauges still show segmented bars", () => {
        const expanded = renderToStaticMarkup(
            <QuotaGauge provider="Claude" compact={false} rows={ROWS} stale={false} nowMs={NOW_MS} />,
        )
        expect(expanded).not.toContain("quota-ring")
        expect(expanded.match(/class="quota-meter"/g)).toHaveLength(3)
        expect(expanded).toContain('quota-meter-fill--green" style="width:42%"')
        expect(expanded).toContain('class="quota-meter-now" style="left:50%"')
        expect(expanded.match(/quota-meter-tick/g)).toHaveLength(10)
    })

    test("only the compact presentation abbreviates ChatGPT and moves updating to the tooltip", () => {
        const gauge = (compact: boolean) => renderToStaticMarkup(
            <QuotaGauge provider="ChatGPT" compact={compact} rows={ROWS.slice(0, 1)} stale nowMs={NOW_MS} />,
        )
        const small = gauge(true)
        expect(small).toContain("quota-strip--stale")
        expect(small).toContain('aria-label="ChatGPT usage (updating): 5h 42%"')
        expect(small).toContain(">GPT</span>")
        expect(gauge(false)).toContain(">ChatGPT · updating…</span>")
        expect(gauge(false)).not.toContain("data-compact")
    })
})

test("the compact notice gives the reason for a missing reading", () => {
    const html = renderToStaticMarkup(<QuotaNotice provider="ChatGPT" compact status="unavailable" />)
    expect(html).toContain('aria-label="ChatGPT usage could not be read right now"')
    expect(html).toContain('title="ChatGPT usage could not be read right now"')
    expect(html).toContain("quota-strip--muted")
    expect(html).toContain("<span>–</span>")
    expect(html).not.toContain("quota-ring")
    const signedOut = renderToStaticMarkup(<QuotaNotice provider="Claude" compact status="unauthenticated" />)
    expect(signedOut).toContain('aria-label="Sign in with the Claude Code CLI')
})
