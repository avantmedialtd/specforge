// The workbench's transport. Outside the desktop shell the application sends
// every command as `POST /api/invoke` and hears every event on an
// `EventSource` at `/api/events` (`src/api.ts`, `src/eventStream.ts`). A
// workbench has no server behind those paths — Storybook does not apply
// Vite's `/api` proxy — and it must not have one: a live `get_appearance`
// would stamp the stored theme over the one the toolbar chose. So both are
// answered here, in the page, and a story says what its commands return:
//
//     parameters: { commands: { get_claude_quota: () => ({ status: "ok", … }) } }
//
// A command no story answers fails as a refused request does, naming itself,
// which is what the component under test must already survive.

/// Answers one command from its arguments: the result, or a promise of it. A
/// throw fails the request with the thrown error's message.
export type CommandHandler = (args: Record<string, unknown>) => unknown

/// The commands a story answers, by name.
export type StoryCommands = Record<string, CommandHandler>

const INVOKE_PATH = "/api/invoke"
const EVENTS_PATH = "/api/events"

let commands: StoryCommands = {}
const streams = new Set<WorkbenchEventSource>()

/// What the application's `EventSource` use needs, and nothing that connects.
class WorkbenchEventSource extends EventTarget {
    readonly readyState = 1 // OPEN
    constructor() {
        super()
        streams.add(this)
    }
    close(): void {
        streams.delete(this)
    }
}

/// Replace the commands the transport answers; a story's own, on top of the
/// workbench's defaults.
export function setStoryCommands(next: StoryCommands): void {
    commands = next
}

/// Deliver one server event to every open stream, as `/api/events` would:
/// `payload` as the frame's JSON data, or an empty frame without one.
export function emitServerEvent(event: string, payload?: unknown): void {
    const data = payload === undefined ? "" : JSON.stringify(payload)
    for (const stream of [...streams]) {
        stream.dispatchEvent(new MessageEvent(event, { data }))
    }
}

function pathOf(input: RequestInfo | URL): string {
    let url: string
    if (typeof input === "string") {
        url = input
    } else if (input instanceof URL) {
        url = input.href
    } else {
        url = input.url
    }
    return new URL(url, window.location.href).pathname
}

function json(status: number, body: unknown): Response {
    return new Response(JSON.stringify(body ?? null), {
        status,
        headers: { "Content-Type": "application/json" },
    })
}

async function answer(init: RequestInit | undefined): Promise<Response> {
    const { command, args } = JSON.parse(typeof init?.body === "string" ? init.body : "{}") as {
        command?: string
        args?: Record<string, unknown>
    }
    const handler = command === undefined ? undefined : commands[command]
    if (!handler) {
        // Said in the console too, with its arguments: a component usually
        // swallows a failed read, and the author of a story needs the list.
        console.warn("[workbench] no story answers the command:", command, args ?? {})
        return json(404, { error: `no story answers the command: ${String(command)}` })
    }
    try {
        return json(200, await handler(args ?? {}))
    } catch (err) {
        return json(500, { error: err instanceof Error ? err.message : String(err) })
    }
}

/// Put the transport in place, once, before any story renders. Every other
/// request, and every other `EventSource`, goes where it always went.
export function installWorkbenchTransport(): void {
    const realFetch = window.fetch.bind(window)
    const workbenchFetch = (input: RequestInfo | URL, init?: RequestInit): Promise<Response> =>
        pathOf(input) === INVOKE_PATH ? answer(init) : realFetch(input, init)
    // `typeof fetch` also carries static members a runtime adds to its own
    // (the test runner's types declare one); a page's `fetch` is only called.
    window.fetch = workbenchFetch as typeof fetch

    const RealEventSource = window.EventSource
    // A constructor that returns an object hands that object to `new`, so the
    // application's `new EventSource(…)` gets the inert stream for the events
    // path and the real thing for any other.
    function EventSourceForWorkbench(url: string | URL, init?: EventSourceInit): object {
        return pathOf(url) === EVENTS_PATH
            ? new WorkbenchEventSource()
            : new RealEventSource(url, init)
    }
    window.EventSource = EventSourceForWorkbench as unknown as typeof EventSource
}
