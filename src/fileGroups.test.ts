import { describe, expect, test } from "bun:test"
import {
    groupErrorAt,
    groupRefusalText,
    movedPlace,
    offeredRepositories,
    repositoryKey,
    repositoryLabel,
    withRepositoryGroups,
    withAddedGroup,
    withGroupName,
    withGroupPatterns,
    withMovedGroup,
    withoutGroup,
} from "./fileGroups"
import type { GroupError, ReviewFileGroup } from "./types"

const groups: ReviewFileGroup[] = [
    { name: "Tests", patterns: ["*.test.ts"] },
    { name: "Docs", patterns: ["*.md", "docs/**"] },
]

describe("editing the file groups", () => {
    test("a committed name renames its group, and an emptied one removes it", () => {
        expect(withGroupName(groups, 1, "Guides")).toEqual([groups[0], { name: "Guides", patterns: ["*.md", "docs/**"] }])
        expect(withGroupName(groups, 0, "")).toEqual([groups[1]])
        expect(groups).toHaveLength(2)
    })

    test("a group is added last without patterns, and removed by its place", () => {
        expect(withAddedGroup(groups, "Generated")).toEqual([...groups, { name: "Generated", patterns: [] }])
        expect(withoutGroup(groups, 0)).toEqual([groups[1]])
    })

    test("a group moves one place by changing places with its neighbour", () => {
        const three = [...groups, { name: "Generated", patterns: [] }]
        expect(withMovedGroup(three, 2, "up")).toEqual([three[0], three[2], three[1]])
        expect(withMovedGroup(three, 0, "down")).toEqual([three[1], three[0], three[2]])
        expect(withMovedGroup(three, 1, "down")).toEqual([three[0], three[2], three[1]])
        expect(three.map((group) => group.name)).toEqual(["Tests", "Docs", "Generated"])
    })

    test("the ends of the list, and a place that names no group, move nothing", () => {
        expect(withMovedGroup(groups, 0, "up")).toEqual(groups)
        expect(withMovedGroup(groups, 1, "down")).toEqual(groups)
        expect(withMovedGroup(groups, 2, "up")).toEqual(groups)
        expect(withMovedGroup(groups, -1, "down")).toEqual(groups)
        expect(withMovedGroup(groups, 0.5, "down")).toEqual(groups)
        expect(withMovedGroup(groups, 0, "up")).not.toBe(groups)
        expect(movedPlace(3, 1, "up")).toBe(0)
        expect(movedPlace(3, 1, "down")).toBe(2)
        expect(movedPlace(3, 0, "up")).toBe(0)
        expect(movedPlace(3, 2, "down")).toBe(2)
        expect(movedPlace(3, 3, "up")).toBe(3)
        expect(movedPlace(0, 0, "down")).toBe(0)
    })

    test("a group's patterns are replaced, the others kept", () => {
        expect(withGroupPatterns(groups, 0, ["*.spec.ts"])).toEqual([{ name: "Tests", patterns: ["*.spec.ts"] }, groups[1]])
    })
})

describe("what a refused list says", () => {
    const refused: GroupError[] = [
        { group: 0, pattern: null, reason: "another group has this name" },
        { group: 1, pattern: 1, reason: "the pattern is empty" },
    ]

    test("a field reports its own refusal first, then the others by their place", () => {
        expect(groupRefusalText(refused, 0, null))
            .toBe("another group has this name; group 2, pattern 2: the pattern is empty")
        expect(groupRefusalText(refused, 1, 1))
            .toBe("the pattern is empty; group 1: another group has this name")
    })

    test("a removal, or a field that was not refused, reports every refusal by its place", () => {
        const all = "group 1: another group has this name; group 2, pattern 2: the pattern is empty"
        expect(groupRefusalText(refused, null, null)).toBe(all)
        expect(groupRefusalText(refused, 1, null)).toBe(all)
        expect(groupRefusalText(refused, 0, 1)).toBe(all)
    })

    test("a stored error is found by its group and its pattern", () => {
        expect(groupErrorAt(refused, 0, null)).toBe("another group has this name")
        expect(groupErrorAt(refused, 1, 1)).toBe("the pattern is empty")
        expect(groupErrorAt(refused, 1, null)).toBeUndefined()
        expect(groupErrorAt(refused, 0, 1)).toBeUndefined()
    })
})

describe("repositories", () => {
    const held = [
        { repository: "github/acme/api", groups, errors: [{ group: 0, pattern: null, reason: "x" }] },
        { repository: "bitbucket/acme/web", groups: [], errors: [] },
    ]

    test("a repository is named by provider, owner and name in lower case", () => {
        expect(repositoryKey("github", "Acme/API")).toBe("github/acme/api")
        expect(repositoryKey("bitbucket", "acme/web")).toBe("bitbucket/acme/web")
        expect(repositoryLabel("github/acme/api")).toBe("acme/api · GitHub")
        expect(repositoryLabel("BitBucket/acme/web")).toBe("acme/web · BitBucket")
        expect(repositoryLabel("gitlab/acme/web")).toBe("acme/web · gitlab")
    })

    test("a stored list replaces its repository's in place, clearing its errors", () => {
        const next = withRepositoryGroups(held, "GitHub/Acme/API", [groups[1]])
        expect(next).toEqual([{ repository: "GitHub/Acme/API", groups: [groups[1]], errors: [] }, held[1]])
        // Left with no groups, a listed repository keeps its block.
        expect(withRepositoryGroups(held, "github/acme/api", [])[0])
            .toEqual({ repository: "github/acme/api", groups: [], errors: [] })
    })

    test("a repository not listed is added last, unless it has nothing to show", () => {
        expect(withRepositoryGroups(held, "github/acme/cli", [groups[0]]))
            .toEqual([...held, { repository: "github/acme/cli", groups: [groups[0]], errors: [] }])
        expect(withRepositoryGroups(held, "github/acme/cli", [])).toEqual(held)
    })

    test("the listed pull requests' repositories are offered once each, without those held", () => {
        expect(offeredRepositories(
            ["github/acme/cli", "GitHub/Acme/API", "github/acme/cli", "bitbucket/acme/docs"], held,
        )).toEqual(["bitbucket/acme/docs", "github/acme/cli"])
        expect(offeredRepositories([], held)).toEqual([])
    })
})
