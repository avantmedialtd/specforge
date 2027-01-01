import { expect, test } from "bun:test"
import { readdirSync, readFileSync } from "node:fs"

const text = readFileSync(`${import.meta.dir}/LICENCES.txt`, "utf8")

// `visual-identity`: *Every Bundled Font File Is Named in the Licence Text*.
// Every font file here ships in the bundle, and its licence must go with it.
test("the licence text names every bundled font file", () => {
    const named = new Set(text.split("\n").map((line) => line.trim()))
    const fonts = readdirSync(import.meta.dir).filter((file) => /\.(woff2?|ttf|otf)$/.test(file))
    expect(fonts.length).toBeGreaterThan(0)
    expect(fonts.filter((file) => !named.has(file))).toEqual([])
})

// The mathematics fonts come with the KaTeX stylesheet rather than this folder.
test("the licence text names every KaTeX font", () => {
    const named = new Set(text.split("\n").map((line) => line.trim()))
    const folder = `${import.meta.dir}/../../../node_modules/katex/dist/fonts`
    const fonts = new Set(readdirSync(folder).map((file) => file.replace(/\.[^.]+$/, "")))
    expect(fonts.size).toBeGreaterThan(0)
    expect([...fonts].filter((font) => !named.has(font))).toEqual([])
    for (const font of fonts) { expect(text).toMatch(new RegExp(`\\b${font.split("-")[0]}\\b[,. ]`)) }
    expect(text).toContain("Design Science, Inc.")
})

// `visual-identity`: *Bundled Typefaces Carry Their Licences*. The last words
// of each licence, so a text cut short fails.
test("the licence text holds each licence in full", () => {
    expect(text).toContain("SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007")
    expect(text).toContain("OTHER DEALINGS IN THE FONT SOFTWARE.")
    expect(text).toContain("TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION")
    expect(text).toContain("limitations under the License.")
    expect(text).toContain("Bitstream Vera Fonts Copyright")
    expect(text).toContain("from Tavmjong Bah. For further information")
})
