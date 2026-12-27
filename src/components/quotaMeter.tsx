import type { QuotaWindow } from "../types"

/// Provider-neutral pieces of a quota-window meter row, shared by every
/// provider's sidebar-footer pill (`QuotaPill` for Claude, `ChatGptQuotaPill`
/// for ChatGPT) so the visual grammar — and the `quota-*` CSS — stays
/// identical across providers. Extracted from `QuotaPill.tsx`, which
/// originally defined these only for itself.

/// Threshold colour class, matching the TUI gauge: green < 70, orange ≥ 70,
/// red ≥ 90.
export function fillClass(util: number): string {
    if (util >= 90) { return "quota-meter-fill--red" }
    if (util >= 70) { return "quota-meter-fill--orange" }
    return "quota-meter-fill--green"
}

/// `h:mm` (or `Nd` beyond 48h) until the window resets, computed live so an
/// exhausted-window countdown ticks down between polls.
export function countdown(resetsAtUnix: number | null, nowMs: number): string {
    if (resetsAtUnix == null) { return "full" }
    const mins = Math.max(0, Math.floor((resetsAtUnix * 1000 - nowMs) / 60000))
    if (mins >= 48 * 60) { return `${Math.floor(mins / 1440)}d` }
    return `${Math.floor(mins / 60)}:${String(mins % 60).padStart(2, "0")}`
}

/// Fraction (0..1) of a fixed-length window that has elapsed, or `null` when the
/// reset time is unknown (→ no segments, no marker). Computed live off `nowMs` so
/// the marker glides between polls, like the countdown.
export function elapsedFraction(
    resetsAtUnix: number | null,
    nowMs: number,
    lengthSecs: number,
): number | null {
    if (resetsAtUnix == null) { return null }
    const frac = 1 - (resetsAtUnix * 1000 - nowMs) / (lengthSecs * 1000)
    return Math.min(1, Math.max(0, frac))
}

/// Each provider supplies its windows in display order, with their time axes.
export interface MeterRow {
    label: string
    win: QuotaWindow
    segments: number
    lengthSecs: number
}

/// Include the full label and explain what a countdown means on a spent row.
export function windowSummary(label: string, win: QuotaWindow, nowMs: number): string {
    if (win.utilization < 100) { return `${label} ${win.utilization}%` }
    if (win.resetsAtUnix == null) { return `${label} full` }
    return `${label} full, resets in ${countdown(win.resetsAtUnix, nowMs)}`
}

interface GaugeProps {
    provider: "Claude" | "ChatGPT"
    compact: boolean
}

function providerLabel(provider: GaugeProps["provider"], compact: boolean) {
    return compact && provider === "ChatGPT" ? "GPT" : provider
}

/// Both sidebar widths use the same rows. In the icon strip the full reading
/// also travels with the gauge, including model names that may be ellipsized.
export function QuotaGauge({
    provider,
    compact,
    rows,
    stale,
    nowMs,
}: GaugeProps & {
    rows: MeterRow[]
    stale: boolean
    nowMs: number
}) {
    const heading = `${provider} usage${stale ? " (updating)" : ""}`
    const figures = compact ? rows.map((r) => windowSummary(r.label, r.win, nowMs)) : []
    return (
        <div
            className={`quota-strip${stale ? " quota-strip--stale" : ""}`}
            data-compact={compact || undefined}
            role={compact ? "img" : undefined}
            aria-label={compact ? [heading, figures.join("; ")].filter(Boolean).join(": ") : undefined}
            title={compact ? [heading, ...figures].join("\n") : undefined}
        >
            <span className="quota-strip-label">
                {providerLabel(provider, compact)}{stale && !compact ? " · updating…" : ""}
            </span>
            {rows.map((row, i) => (
                // Two ChatGPT windows can have the same duration and label.
                <WindowRow key={i} {...row} nowMs={nowMs} compact={compact} />
            ))}
        </div>
    )
}

export function QuotaNotice({ provider, compact, status }: GaugeProps & {
    status: "unauthenticated" | "unavailable"
}) {
    const message = status === "unauthenticated" ? "sign in" : "unavailable"
    const cli = provider === "Claude" ? "Claude Code" : "Codex"
    const description = status === "unauthenticated"
        ? `Sign in with the ${cli} CLI to show your ${provider} usage quota`
        : `${provider} usage could not be read right now`
    return (
        <div
            className="quota-strip quota-strip--muted"
            data-compact={compact || undefined}
            role={compact ? "img" : undefined}
            aria-label={compact ? description : undefined}
            title={description}
        >
            {compact ? (
                <>
                    <span className="quota-strip-label">{providerLabel(provider, compact)}</span>
                    <span>–</span>
                </>
            ) : `${provider} quota · ${message}`}
        </div>
    )
}

/// A window uses the same reading, colour and time axis at both widths.
export function WindowRow({
    label,
    win,
    nowMs,
    segments,
    lengthSecs,
    compact = false,
}: MeterRow & { nowMs: number; compact?: boolean }) {
    const value =
        win.utilization >= 100
            ? countdown(win.resetsAtUnix, nowMs)
            : `${win.utilization}%`
    const used = Math.min(100, Math.max(0, win.utilization))
    const marker = elapsedFraction(win.resetsAtUnix, nowMs, lengthSecs)
    if (compact) {
        // Normalize the circumference to 100 and start both readings at noon.
        // Omit a zero-length dash: its round cap would look like usage.
        return (
            <div className="quota-ring">
                <svg viewBox="0 0 40 40" fill="none" strokeWidth="3" aria-hidden="true">
                    <circle cx="20" cy="20" r="18" stroke="var(--border)" />
                    {used > 0 && (
                        <circle
                            className={fillClass(used)}
                            cx="20" cy="20" r="18"
                            pathLength="100"
                            stroke="var(--quota-fill)"
                            strokeDasharray={`${used} 100`}
                            strokeLinecap="round"
                            transform="rotate(-90 20 20)"
                        />
                    )}
                    {marker != null && (
                        <path
                            d="M20 0v5"
                            stroke="var(--text)"
                            strokeWidth="1.5"
                            transform={`rotate(${marker * 360} 20 20)`}
                        />
                    )}
                </svg>
                <span className="quota-ring-label">{label}</span>
                <span className="quota-ring-value" data-long={value.length > 4 || undefined}>{value}</span>
            </div>
        )
    }
    return (
        <div className="quota-row">
            <span className="quota-row-label">{label}</span>
            <div className="quota-meter">
                <div
                    className={`quota-meter-fill ${fillClass(win.utilization)}`}
                    style={{ width: `${used}%` }}
                />
                {marker != null && (
                    <>
                        {Array.from({ length: segments - 1 }, (_, i) => (
                            <span
                                key={i}
                                className="quota-meter-tick"
                                style={{ left: `${((i + 1) / segments) * 100}%` }}
                            />
                        ))}
                        <span
                            className="quota-meter-now"
                            style={{ left: `${marker * 100}%` }}
                            title={`${Math.round(marker * 100)}% through the window`}
                        />
                    </>
                )}
            </div>
            <span className="quota-row-value">{value}</span>
        </div>
    )
}
