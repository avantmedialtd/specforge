import { describe, expect, test } from "bun:test";
import {
  PLATFORMS,
  assertVersion,
  binaryNameFor,
  distTagFor,
  installSpecFor,
  platformManifest,
  platformPackageName,
  publishOrder,
  wrapperManifest,
  wrapperPackageName,
} from "./packaging.mjs";

describe("PLATFORMS", () => {
  test("covers exactly the five published targets", () => {
    expect(PLATFORMS.map((p: { key: string }) => p.key).sort()).toEqual([
      "darwin-arm64",
      "darwin-x64",
      "linux-arm64",
      "linux-x64",
      "win32-x64",
    ]);
  });

  test("every platform declares a single os and cpu to filter on", () => {
    for (const platform of PLATFORMS) {
      const manifest = platformManifest("0.19.0", platform);
      expect(manifest.os).toEqual([platform.os]);
      expect(manifest.cpu).toEqual([platform.cpu]);
    }
  });
});

describe("platform manifests", () => {
  // A static musl binary runs on glibc systems too. Declaring libc: ["musl"]
  // looks correct and would exclude most Linux users from the package that
  // serves them best, so its absence is asserted rather than assumed.
  test("Linux packages declare no libc constraint", () => {
    const linux = PLATFORMS.filter((p: { os: string }) => p.os === "linux");
    expect(linux.length).toBe(2);
    for (const platform of linux) {
      expect(platformManifest("0.19.0", platform)).not.toHaveProperty("libc");
    }
  });

  test("no platform package declares a libc constraint at all", () => {
    for (const platform of PLATFORMS) {
      expect(platformManifest("0.19.0", platform)).not.toHaveProperty("libc");
    }
  });

  test("names are scoped", () => {
    for (const platform of PLATFORMS) {
      expect(platformManifest("0.19.0", platform).name).toStartWith(
        "@avantmedia/",
      );
    }
  });

  // Leaving `exports` unset is what keeps the wrapper's require.resolve of this
  // package's package.json working.
  test("platform packages define no exports map", () => {
    for (const platform of PLATFORMS) {
      expect(platformManifest("0.19.0", platform)).not.toHaveProperty("exports");
    }
  });

  test("ships only the binary directory and its readme", () => {
    expect(platformManifest("0.19.0", PLATFORMS[0]).files).toEqual([
      "bin",
      "README.md",
    ]);
  });
});

describe("wrapperManifest", () => {
  test("pins every platform package to the exact version", () => {
    const manifest = wrapperManifest("0.19.0");
    const deps = manifest.optionalDependencies as Record<string, string>;
    expect(Object.keys(deps).sort()).toEqual(
      PLATFORMS.map((p: { key: string }) => platformPackageName(p.key)).sort(),
    );
    for (const range of Object.values(deps)) {
      expect(range).toBe("0.19.0");
    }
  });

  test("carries the product name inside the scope", () => {
    expect(wrapperManifest("0.19.0").name).toBe("@avantmedia/specforge");
    expect(wrapperPackageName()).toBe("@avantmedia/specforge");
  });

  test("exposes the specforge-serve bin", () => {
    expect(wrapperManifest("0.19.0").bin).toEqual({
      "specforge-serve": "bin/specforge-serve.mjs",
    });
  });

  test("declares platform packages as optional, never required", () => {
    const manifest = wrapperManifest("0.19.0");
    expect(manifest).not.toHaveProperty("dependencies");
    expect(manifest.optionalDependencies).toBeDefined();
  });

  // `product-identity`: *Positioning Is Consistent Across Product Surfaces*.
  // The wrapper serves the browser skin, which reads providers and can post a
  // confirmed review; the description must not call it read-only, and must
  // not imply that it merges.
  test("describes a browser that follows changes and reviews pull requests", () => {
    expect(wrapperManifest("0.19.0").description).toBe(
      "Run the SpecForge web server: follow OpenSpec changes from proposal to pull request, and review pull requests, in a browser.",
    );
    const description = wrapperManifest("0.19.0").description.toLowerCase();
    expect(description).not.toContain("read-only");
    expect(description).not.toContain("merge");
    expect(description).not.toContain("menu-bar viewer");
  });
});

describe("distTagFor", () => {
  test("stable versions publish to latest", () => {
    expect(distTagFor("0.19.0")).toBe("latest");
    expect(distTagFor("1.0.0")).toBe("latest");
  });

  // Publishing an RC to `latest` would hand every `npx` user a prerelease.
  test("prerelease versions publish to next", () => {
    expect(distTagFor("0.20.0-rc.1")).toBe("next");
    expect(distTagFor("1.0.0-beta.2")).toBe("next");
  });
});

describe("installSpecFor", () => {
  test("a stable version uses the bare package name", () => {
    expect(installSpecFor("0.19.0")).toBe("@avantmedia/specforge");
  });

  // A prerelease goes to `next`, so the bare name resolves to `latest` — some
  // other version. A README telling readers to install the wrong thing cannot
  // be corrected afterwards, because the version cannot be republished.
  test("a prerelease pins the exact version", () => {
    expect(installSpecFor("0.19.0-rc.1")).toBe(
      "@avantmedia/specforge@0.19.0-rc.1",
    );
    expect(installSpecFor("1.0.0-beta.2")).toBe(
      "@avantmedia/specforge@1.0.0-beta.2",
    );
  });

  test("agrees with the dist-tag it will actually be published under", () => {
    for (const v of ["0.19.0", "1.2.3", "0.19.0-rc.1", "2.0.0-alpha.1"]) {
      const pinned = installSpecFor(v) !== "@avantmedia/specforge";
      expect(pinned).toBe(distTagFor(v) !== "latest");
    }
  });
});

describe("publishOrder", () => {
  test("publishes the wrapper last, after every platform package", () => {
    const order = publishOrder();
    expect(order[order.length - 1]).toBe("wrapper");
    expect(order.length).toBe(PLATFORMS.length + 1);
  });

  test("includes every platform exactly once", () => {
    const order = publishOrder().filter((k: string) => k !== "wrapper");
    expect(order.sort()).toEqual(PLATFORMS.map((p: { key: string }) => p.key).sort());
  });
});

describe("assertVersion", () => {
  test("accepts plain and prerelease semver", () => {
    expect(assertVersion("0.19.0")).toBe("0.19.0");
    expect(assertVersion("1.2.3-rc.1")).toBe("1.2.3-rc.1");
  });

  test("rejects anything that would publish a wrong version", () => {
    expect(() => assertVersion("v0.19.0")).toThrow();
    expect(() => assertVersion("0.19")).toThrow();
    expect(() => assertVersion("")).toThrow();
    expect(() => assertVersion(undefined)).toThrow();
  });
});

describe("binaryNameFor", () => {
  test("only Windows carries an extension", () => {
    expect(binaryNameFor("win32")).toBe("specforge-serve.exe");
    expect(binaryNameFor("linux")).toBe("specforge-serve");
    expect(binaryNameFor("darwin")).toBe("specforge-serve");
  });
});
