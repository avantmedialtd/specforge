## ADDED Requirements

### Requirement: Bundled Typefaces Carry Their Licences

SpecForge SHALL ship, with the typefaces it bundles, one text that names every bundled font file and gives its family's copyright notice and the full text of its licence. Where a licence asks for changes to be stated, the text SHALL state them. The text SHALL be readable inside the product (see the *The Appearance Group Shows the Font Licences* requirement in the `settings-view` capability).

#### Scenario: Every bundled font is covered

- **WHEN** the licence text is compared with the `woff2` files under `src/assets/fonts/`
- **THEN** every file is named in the text
- **AND** each family has its copyright notice and the full text of its licence

#### Scenario: A modified font says so

- **WHEN** the entry for Meslo is read
- **THEN** it states that the files were subset and converted from the upstream release
- **AND** it includes the notices Meslo inherits from the fonts it derives from

### Requirement: Every Bundled Font File Is Named in the Licence Text

An automated test SHALL fail when a font file under `src/assets/fonts/` is not named in the licence text.

#### Scenario: A font added without a licence fails the tests

- **WHEN** a `woff2` file is added under `src/assets/fonts/` and the licence text does not name it
- **THEN** the frontend test suite fails and names the file
