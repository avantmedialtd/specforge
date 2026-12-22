import { expect, test } from "bun:test"
import { renderToStaticMarkup } from "react-dom/server"
import { FilePreview } from "./FilePreview"

function source(path: string, body: string) {
    return renderToStaticMarkup(<FilePreview path={path} preview={{ kind: "text", body }} />)
}

test("source is highlighted, preserving whitespace and escaping markup", () => {
    const html = source("src/file.ts", 'const value = "<script>alert(1)</script>"\n  // **note**')
    expect(html).toContain("hljs-keyword")
    expect(html).toContain("&lt;script&gt;")
    expect(html).toContain("\n  ")
    expect(html).toContain("**note**")
    expect(html).not.toContain("<script>")
    expect(html).not.toContain("<strong>")
})

test("extensionless and large files render as literal text", () => {
    expect(source("LICENSE", "a\n\nb")).toContain("a\n\nb")
    expect(source("big.js", "const a = 1;\n".repeat(9000))).not.toContain("hljs-keyword")
    expect(source("empty", "")).toContain("Empty file")
})

test("a checked image reserves its dimensions without a host URL", () => {
    const html = renderToStaticMarkup(
        <FilePreview path="photo.png" preview={{
            kind: "image", image: { kind: "image", mime: "image/png", data: "YWJj", width: 3, height: 2 },
        }} />,
    )
    expect(html).toContain('alt="photo.png"')
    expect(html).toContain('width="3"')
    expect(html).toContain("3 × 2")
    expect(html).not.toContain("src=")
})

test("unsupported content has an explanation", () => {
    const html = renderToStaticMarkup(
        <FilePreview path="file.bin" preview={{ kind: "unsupported", reason: "Binary data" }} />,
    )
    expect(html).toContain("Preview unavailable")
    expect(html).toContain("Binary data")
})
