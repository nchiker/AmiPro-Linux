# Session Handoff

**Updated:** 2026-11-29, after pasting a spreadsheet, AutoCorrect, the
Preferences work, the measurement unit, the test cleanup,
release 0.1.4, and the release-step changes.
`PROJECT_PLAN.md` is authoritative for sequencing. The previous handoff (UI
work) is in `docs/HANDOFF_ARCHIVE.md`.

## What was built (`07ccabb` onward)

- Pasting a spreadsheet (`UI_SPEC.md` §51): HTML that is one table makes a
  table or fills cells, with its look. Fixed: rich text pasted in a table went
  into one cell; tabbed text pasted in a table removed the cells' lines.
- AutoCorrect (§52), set up in Preferences > AutoCorrect.
- Preferences (§53): Proofing page; note, glossary, outline-style, paper, and
  measurement-unit settings. Fixed: Ctrl+N ignored the default style sheet;
  other new documents missed the default language; Save as a Style Sheet
  ignored the style folders; the save error named the toolbar.
- Measurement unit: inches or centimetres.
- Tests: routine app checks are the normal build only (user, 2026-11-28); the
  text editor and all features were left to the release check (changed
  2026-11-29, below). Seven
  duplicates removed, nine empty screenshot tests ignored, dependencies at
  opt-level 2 in dev builds, faster click sweeps, no spelling pause, one shared
  grammar checker, `main.rs`'s tests moved to modules, `tools/bench-ab.sh`
  times the page editor. The five ideas of 2026-11-25 are done.

## Release (2026-11-29)

- 0.1.4 is published (GitHub Releases); the public package's checksum was
  checked. The agent did not install it (0.1.3 was installed at the release):
  updating with Help > Check for Updates… is also its first install test.
- Since then (`6abb780`, not in 0.1.4): `tools/verify.sh --release` checks only
  what ships (it passed: core 831, default 858, release build); the text editor
  and all features are `--all-builds` (not run since the change). Releases are
  built with `tools/build-release.sh` (about 25 minutes from nothing at `-j1`),
  which keeps local folder paths out of the program; `tools/release.sh` refuses
  a binary holding them. Releases up to 0.1.4 hold them; the package's
  maintainer field is unchanged.

## Checked (code at `172fb91`, `AMIPRO_STYLES` unset)

- Core 831 pass (30 ignored; last run at `32b8424`, core unchanged since).
- App default 858 pass (97 ignored), test phase about 63-70 s (about 480 s
  before). A rebuild after touching `main.rs` went from 10 s to 16 s (one
  measurement); the first full rebuild took about 14 minutes.
- Text editor 138 pass (9 ignored), its Clippy passes (four unused-dependency
  warnings from Cargo). The measurement unit commit had broken this build;
  fixed in `172fb91`.
- App Clippy (default) and fmt pass.
- 0.1.4 release: `tools/verify.sh --release` passed all steps (core 831,
  default 858, text editor 138, all features 865, both release builds).
- AutoCorrect typing (release, README31): letters unchanged; keys ending a
  word about 0.1 ms slower at the median.
- Corpus audit and VM comparison were not run.
- Layer 3: nothing newly accepted.

## Physical checks pending (most important first)

Update to 0.1.4 first.

1. Copy cells in Gridcraft; paste in the text and in a table.
2. AutoCorrect while typing: "teh ", Ctrl+Z; anything it changes that it
   should not.
3. Preferences: all five pages fit and read well; Ctrl+N with your default
   style sheet.
4. Centimetres: the rulers, Page Layout, and one frame's properties; then back
   to inches.
5. Still pending from before: crash recovery (kill -9), runs C and D.

## Open

- AutoCorrect: an address without "www" (`teh.com`) is checked at the full stop.
- Centimetres: ruler drags snap to the inch steps (`KNOWN_LIMITATIONS.md`).
- The user leans to removing the text editor: first check what depends on it
  (it is unmaintained). Not decided.
- Word Pro comparison (thin sources): AutoCorrect was the pick, now built;
  revision marking stays not planned.
