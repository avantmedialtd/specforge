## 1. Notices

- [x] 1.1 Survey what ships: crates per release target, npm packages, embedded native code, the released AppImage
- [x] 1.2 Write `scripts/third-party-notices.ts` with the supplied texts, and generate `THIRD-PARTY.txt`
- [x] 1.3 Test the licence rules, the grouping and that production source imports only listed packages
- [x] 1.4 Check the notices in CI's lint job

## 2. Showing them

- [x] 2.1 Add the About group with both rows, and move the font row out of Appearance
- [x] 2.2 Add `--licences` to `specforge-serve` and `specforge-tui`
- [x] 2.3 Update the stories, the website's settings guide and the contributor guides

## 3. Verification

- [x] 3.1 Compare the built bundle's modules with the listed packages
- [x] 3.2 Read both texts in a browser at wide and phone width, by keyboard
- [x] 3.3 Run both binaries with `--licences`, whole and piped to `head`
- [x] 3.4 Run tests, lints and the website suite; coverage and mutation testing run in CI

## 4. On archive

- [x] 4.1 In `settings-view`, name seven groups in the Purpose and retitle the scenario *The browser skin offers four groups*
