## MODIFIED Requirements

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
