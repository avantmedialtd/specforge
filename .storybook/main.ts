import type { StorybookConfig } from "@storybook/react-vite"

// The component workbench (`component-workbench` spec). Stories sit beside
// the component they show, as `src/**/<Name>.stories.tsx`; nothing the
// application imports reaches one, so no story is ever part of `dist/`.
//
// The builder merges the root `vite.config.ts`, which is deliberate: the same
// React plugin and the same pinned `build.target` (and so the same CSS
// downlevelling) that produce the application produce the workbench. Its
// `server` block does not apply — Storybook mounts Vite as middleware on its
// own port — so neither does the `/api` proxy: commands and events are
// answered in the page, by `transport.ts`, from what each story declares.
const config: StorybookConfig = {
    stories: ["../src/**/*.stories.@(ts|tsx)"],
    addons: [],
    framework: {
        name: "@storybook/react-vite",
        options: {},
    },
    features: {
        // The canvas colour is the active theme's `--bg`, from base.css; a
        // background picker would paint over it with a colour no theme owns.
        backgrounds: false,
        // Storybook reads prop types through the TypeScript compiler API,
        // which TypeScript 7 does not ship, and this repository compiles with
        // nothing older. Declared off rather than left to fail: Controls are
        // built from each story's `args`, which every story here supplies.
        docgenServer: false,
    },
    typescript: {
        // The builder-side fallback for the same job; it would need
        // `react-docgen` installed for no more than the args already give.
        reactDocgen: false,
    },
    core: {
        // Nothing about this repository, or the machine it is built on, is
        // reported to anyone: not from a developer's shell and not from CI.
        disableTelemetry: true,
        enableCrashReports: false,
        disableWhatsNewNotifications: true,
    },
}

export default config
