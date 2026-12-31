## 1. Font Licences in the App

- [x] 1.1 Write `src/assets/fonts/LICENCES.txt`: each family with its file names and copyright notice, then the full OFL 1.1 and Apache 2.0 texts, taken from each font's upstream release. State the changes made to Meslo and include the Bitstream Vera and DejaVu notices (`visual-identity`: *Bundled Typefaces Carry Their Licences*)
- [x] 1.2 Add `src/assets/fonts/licences.test.ts`, which fails for any `woff2` file the text does not name. Confirm it fails when one name is removed (`visual-identity`: *Every Bundled Font File Is Named in the Licence Text*)
- [x] 1.3 Shorten the licence comment in `src/fonts.css` to point at the file, keeping the notes on where each font came from
- [x] 1.4 Add the Font licences row to `src/components/settings/AppearanceGroup.tsx`, loading the text with a lazy `?raw` import, and cover it in `AppearanceGroup.test.tsx` and a Settings story (`settings-view`: *The Appearance Group Shows the Font Licences*, *The Font Licences Control Is Accessible*)

## 2. Font Licence on the Website

- [x] 2.1 Add `site/public/licences/fonts.txt` from the `LICENSE` files of `@fontsource/geist` and `@fontsource/geist-mono`, link it from the site's footer, and cover the link in the site's e2e suite (`marketing-site`: *Self-Hosted Fonts Carry Their Licence*)

## 3. Dependency Updates

- [x] 3.1 Run `cargo update`, move the `webpki-root-certs` pin in `crates/openspec-app/Cargo.toml` to the version of `webpki-roots` now locked, and review the added crates
- [x] 3.2 Run `bun audit fix` at the root, and move the `@tauri-apps/*` packages in `package.json` to the minor versions that match the Tauri crates. Keep `katex` on 0.16
- [x] 3.3 Run `bun audit fix` in `site/`
- [x] 3.4 Repeat the audits: `bun audit` in both package roots, and `cargo audit` (install with `cargo install --locked cargo-audit`). Update the accepted list in `design.md` if anything differs from it, and fix whatever has a compatible fix

## 4. Verification

- [x] 4.1 Run `bun run build`, `cargo test`, `bun test`, `bun run lint`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` and `bun run coverage`
- [x] 4.2 Compile-check Windows: `cargo clippy --target x86_64-pc-windows-msvc -p openspec-core --all-targets -- -D warnings`
- [x] 4.3 Run the site's typecheck, unit tests, spelling check, build and e2e suite
- [x] 4.4 Compare the Storybook stories with Mermaid diagrams and maths before and after the updates
- [x] 4.5 Walk the Font licences scenarios in a browser against `specforge-serve`, including a narrow window
- [x] 4.6 Start the native app on macOS: its window renders, its menus and tray item are there, and the tray glyph is as wide as the released app's (18pt)
- [ ] 4.7 Walk the rest of the native shell: a notification, a folder picker, launch at login, window position after a restart and a reader window. Not done before merging; do it with the notarized app from the signing rehearsal
