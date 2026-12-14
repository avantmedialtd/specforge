# component-workbench Specification

## Purpose

A development-only workbench in which a contributor looks at one component of the application in one state, in any theme and scheme, without starting the application or a backend.

## Requirements

### Requirement: Workbench Commands

The repository SHALL provide `bun run storybook`, which serves the workbench for development, and `bun run storybook:build`, which writes it as a static site to `storybook-static/`. That directory SHALL be ignored by git and by the frontend linter.

#### Scenario: The workbench starts

- **WHEN** a contributor runs `bun run storybook` in a checkout with dependencies installed
- **THEN** the workbench is served on port 6006 and lists every story in the repository

#### Scenario: The static build leaves the tree clean

- **WHEN** `bun run storybook:build` completes
- **THEN** `git status` reports no new or changed file
- **AND** `bun run lint` reports nothing from the built output

### Requirement: Stories Sit Beside Their Component

A story file SHALL be named `<Name>.stories.tsx` and live in the directory of the component it shows. `bun run build` SHALL exclude stories and `.storybook/` from its type check and bundle. `bun run storybook:build` SHALL type-check both before bundling the workbench. Frontend lint SHALL continue to cover stories.

#### Scenario: A new story is discovered

- **WHEN** a file matching `src/**/*.stories.tsx` is added
- **THEN** its stories appear in the workbench with no change to the workbench's configuration

#### Scenario: A story with a type error fails the build

- **WHEN** the only type error is a story passing its component a prop of the wrong type
- **THEN** `bun run build` succeeds
- **AND** `bun run storybook:build` exits non-zero

#### Scenario: The application bundle carries no story

- **WHEN** `bun run build` completes
- **THEN** no file under `dist/` contains story or workbench code

### Requirement: Stories Render in the Application's Themes

The workbench SHALL style every story with the application's own stylesheets, and SHALL offer a Theme control listing every theme the application offers and a Scheme control offering System, Light and Dark. Choosing either SHALL restyle the current story as the same choice restyles an application window (see the *The Theme Is a Selectable Preference* requirement in the `theme-system` capability). With nothing chosen, a story SHALL render in Forge under System.

#### Scenario: A theme is chosen

- **WHEN** a contributor picks Blueprint and Dark from the toolbar
- **THEN** the story's root carries `data-theme="blueprint"` and `data-scheme="dark"`
- **AND** the canvas background is Blueprint's dark background

#### Scenario: A diagram follows the toolbar

- **WHEN** a story showing a rendered diagram is open and the theme is changed from the toolbar
- **THEN** the diagram is redrawn in the new theme's colours

#### Scenario: A theme added to the application is offered

- **WHEN** a theme is added to the application's theme list
- **THEN** the Theme control lists it

#### Scenario: A tall story can be scrolled

- **WHEN** a story is taller than the canvas
- **THEN** the canvas scrolls to its end

### Requirement: Commands Are Answered by the Story

The workbench SHALL answer, inside the page, every command and every event subscription a component sends through the web transport, and SHALL NOT send any of them to a server. A story SHALL be able to declare the result of each command it relies on. A command the story does not answer SHALL fail as a refused request, with an error that names the command. The command that reads the stored appearance SHALL always answer the toolbar's theme and scheme.

#### Scenario: A component reads through a story's answer

- **WHEN** a story declares a result for `get_claude_quota` and shows the quota pill
- **THEN** the pill renders that result

#### Scenario: An unanswered command names itself

- **WHEN** a component sends a command the story did not declare
- **THEN** the call rejects with `no story answers the command: <command>`
- **AND** no request for it leaves the page

#### Scenario: No story reaches a server

- **WHEN** any story is open, with or without `specforge-serve` running
- **THEN** the page makes no request to `/api/invoke` or `/api/events`

#### Scenario: The stored appearance cannot override the toolbar

- **WHEN** a story's component reads the stored appearance on mount
- **THEN** it receives the theme and scheme chosen in the toolbar

### Requirement: Whole Screens Have Stories

The workbench SHALL show the application's whole window, with its navigation, at any address, over one fixed set of made-up data that names no real person, repository or path. Navigation inside such a story SHALL work as it does in the application and SHALL NOT change the workbench page's own URL. A story SHALL be able to replace the answer to any single command, to show a state the fixed data is not in.

#### Scenario: A screen opens at its address

- **WHEN** the story for a change's proposal is opened
- **THEN** the window shows that proposal, with the workspace tree beside it and the repository's commit history in the rail

#### Scenario: Navigation works inside the story

- **WHEN** a contributor clicks another change in the story's workspace tree
- **THEN** the story shows that change
- **AND** the workbench page's URL still names the story

#### Scenario: A state without an address has a story

- **WHEN** the story for a pull request's Files tab is opened
- **THEN** the pull request is shown with the Files tab chosen

#### Scenario: A story replaces one answer

- **WHEN** a story answers the workspace list with an empty list and leaves every other command to the fixed data
- **THEN** the window shows its nothing-registered state

#### Scenario: A screen reads a command the fixed data does not answer

- **WHEN** a screen sends a command that has no answer
- **THEN** the browser console names the command and its arguments

### Requirement: The Workbench Reports Nothing

The workbench SHALL NOT send usage telemetry or crash reports, from a contributor's machine or from CI.

#### Scenario: Telemetry is off without a flag

- **WHEN** `bun run storybook` or `bun run storybook:build` runs with no extra flag or environment variable
- **THEN** no telemetry or crash report is sent

### Requirement: The Workbench Is Built on Every Push

The continuous-integration pipeline's `frontend` job SHALL run `bun run storybook:build` and fail if it exits non-zero; see the *Frontend Type Check and Build* requirement in the `continuous-integration` capability.

#### Scenario: A story with an unresolvable import fails the pipeline

- **WHEN** a story imports a module that does not exist
- **THEN** the `frontend` job exits non-zero and the pipeline is marked failed
