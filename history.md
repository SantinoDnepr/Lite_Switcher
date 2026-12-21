# History

Versions and changes, newest first. Every change to the project is recorded here.

## 0.16.3 - 2026-12-21

### Changed
- Dependencies (Dependabot PR #9): windows 0.62.2 -> 0.101.0, windows-registry 0.100.0 -> 0.101.0, tray-icon
  0.26.1 -> 0.28.0, tracing 0.1.45, tracing-subscriber 0.3.24, sha2 0.11.3. tray-icon 0.28 takes the handler of
  the tray menu as an `Arc`; nothing else in the code changed. Cargo.lock has fewer crates (204 instead of 215).

### Added
- The CI workflow: a pull request (Dependabot's too) is built, checked by clippy (`-D warnings`) and tested on
  Windows. The Security workflow does not compile the code, so a pull request that did not build had only green
  checks (PR #9 did not build as it was).

## 0.16.2 - 2026-12-21

### Fixed
- Dependencies: serde_json 1.0.154 -> 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659; it is used
  only by `dictgen` for the MCP dump, not by the program), and the yanked serde 1.0.229 and pin-project-lite
  0.2.17 replaced by 1.0.230 and 0.2.19. `cargo audit` finds no vulnerabilities; the two remaining warnings
  (glib, proc-macro-error) are Linux-only dependencies of tray-icon that are not built for Windows.

## 0.16.1 - 2026-12-21

### Fixed
- Pause (and Shift+Pause, Alt+Pause, Ctrl+Pause) could not be set as a hotkey in the settings while Lite Switcher
  or Punto Switcher was running: the running program took the key as its own hotkey before the settings saw it.
  While a hotkey is typed the settings window now has a keyboard hook of its own, which comes first, and the key
  goes to the settings only.
- Ctrl+Pause is taken as Pause with Ctrl: Windows reports it as the Break key, so the daemon did not recognize
  it as a hotkey and the settings could not record it.
- Shift+Pause (convert the selection) and Alt+Pause (invert the case) did nothing when the modifier was held a
  little longer: the held key repeats, came back down after the daemon released it, and Ctrl+C / Ctrl+V turned
  into Ctrl+Shift+C / Ctrl+Alt+V. The daemon now waits (up to a second) until the modifiers are let go.

## 0.16.0 - 2026-12-21

### Changed
- The settings and About windows are made of the standard Windows controls (user32, comctl32, comdlg32 through the
  `windows` crate) instead of egui/eframe: they need no graphics driver, OpenGL or DirectX. On a fresh Windows
  without a video driver (OpenGL 1.1 "GDI Generic"), in a virtual machine and over Remote Desktop the window opened
  only to exit with "egui_glow requires opengl 2.0+". The look is that of the system (Windows 10/11 controls, the
  font of the system, DPI aware); the tabs, the fields and what they save are the same. Ctrl+Tab switches the tabs.
- `lite-switcher-settings.exe` is 0.7 MB instead of 5.8 MB; the dependencies `eframe` and `rfd` are gone (the sound
  is chosen with the standard Open dialog of Windows).
- A second start of the settings or About brings the open window to the front.
- The form logic of the settings is apart from the window code (`crates/settings/src/model.rs`) and has tests.

## 0.15.0 - 2026-12-21

### Added
- The settings program writes its own log, `lite-switcher-settings.log` next to `lite-switcher.log`, with the same
  `log_enabled` and `log_level`: the start, the found data folders and packs, the statuses of the window, the
  messages of eframe (with `debug`: the OpenGL version and the errors of the window) and panics. The logging code
  is shared (`crates/core/src/log.rs`); the daemon logs panics too.
- When the settings or About window cannot be opened (for example, no OpenGL 2+ driver on a fresh Windows), a
  message tells the reason and where the log is (`app.start_error*` in the language files).
- Literary packs may allow an apostrophe between letters (`apostrophe = true` in `pack.ini`,
  `dictgen literary --apostrophe`); `’` and `ʼ` are read as `'`. Such a word is looked up in the dictionary as it
  is and scored by the trigrams without the apostrophe.

### Changed
- The Ukrainian pack is built from six open sources (FrequencyWords, wordfreq, Ukrainian Wikipedia, Wiktionary
  forms, Common Voice, Tatoeba) by `tools/dict/uk_merge.py`: 214 thousand words instead of 38 thousand, with words
  that have an apostrophe. Measured with `dictgen eval` on the words of the Ukrainian Wikipedia: correctly typed
  words with an apostrophe switched wrongly 42.3% -> 0.05%, false switches of frequent words 0.060% -> 0.027%,
  Ukrainian words restored from the Russian layout 47% -> 77% (`docs/data-sources.md`). Sources in `NOTICE`.

### Fixed
- `зв'язати` and other Ukrainian words with an apostrophe were changed into Russian text (`звёязати`) in the
  `Auto literary` mode: the Ukrainian list cut the words at the apostrophe, and a word with it was not a word.

## 0.14.2 - 2026-11-23

### Changed
- Dependencies updated (the Dependabot pull requests #1-#4): `png` 0.17 -> 0.18, `rfd` 0.15 -> 0.18,
  `criterion` 0.5 -> 0.8 (benchmarks only); in the workflows `actions/checkout` 4 -> 7,
  `actions/upload-artifact` 4 -> 7, `softprops/action-gh-release` 2 -> 3.
- The built-in icon is decoded through a `Cursor` (png 0.18 reads from `BufRead + Seek`); the benchmarks use
  `std::hint::black_box` (the one of criterion is deprecated).
- 0.14.1 was not published as a release (its tag points at a commit whose test failed on the GitHub runner); this is
  the first release built by GitHub Actions.

## 0.14.1 - 2026-11-23

### Added
- GitHub Actions, **Release** (`.github/workflows/release.yml`): a pushed tag `v<version>` builds the programs on a
  Windows runner, runs the tests, makes the zip with `tools/release.ps1` and publishes it on the Releases page with
  the notes of that version from this file. The tag must match the version in `Cargo.toml`. Run by hand, the
  workflow only keeps the zip as an artifact of the run. The programming packs are not in the zip (private data).
- GitHub Actions, **Security** (`.github/workflows/security.yml`): CodeQL analysis of the Rust code and of the
  workflows, and `cargo audit` of the dependencies (RustSec advisories), on every push to `main`, on pull requests
  and once a week. The results are on the Security tab.
- Dependabot (`.github/dependabot.yml`): weekly pull requests that update the crates and the actions.

### Fixed
- `tokio` 1.54.0 -> 1.54.1 (RUSTSEC-2026-0384, a race in `tokio::time::Interval`; it comes with `rfd` and `winit`)
  and `rustix` 1.1.5 -> 1.1.6 (RUSTSEC-2026-0486), found by `cargo audit`.
- The data folders (`Language`, the packs, `sounds`) are looked for up to 8 folders above the program instead of 5:
  a newer cargo runs the tests from `target\release\build\<crate>\<hash>\out`, and the test of the `sounds` folder
  failed there.
## 0.14.0 - 2026-10-29

### Changed
- The pack of 1C is called **`bsl`** (the name of the language, as `ru` or `en` are for the literary packs): the folder
  `ProgrammingLanguages\1c` is now `ProgrammingLanguages\bsl`, `code = bsl` in its `pack.ini`, the default
  pack of `dictgen eval-programming`, the tests, the benchmark, `tools/e2e/auto-programming.ps1`, `.gitignore`, README,
  NOTICE and the documents. The display name stays "1C:Enterprise".
- A config of an older version with `selected = 1c` is read as `bsl` (it is written as `bsl` on the next save).
- **To move an installed copy:** rename `ProgrammingLanguages\1c` to `ProgrammingLanguages\bsl` (the local
  lexicon `local` goes with it) and set `code = bsl` in `pack.ini` (a pack that is built again gets it itself).

## 0.13.0 - 2026-10-29

### Fixed
- Settings, Sounds: Ctrl+X, Ctrl+C and Ctrl+V did not work in the text fields (the `clipboard` feature of eframe was
  not enabled). They work in every field now.
- Settings, tabs: the `<` and `>` buttons took no notice of a click on a tab (they counted from a hidden counter).
  Now they look at the real position of the tabs: `>` brings the first tab that is cut off or hidden on the right,
  `<` the last one on the left, whatever the row was scrolled with and whichever tab was clicked.
- Automatic literary mode: a form of a dictionary word that is not itself in the dictionary is recognized
  (`учитывает` typed in the Ukrainian layout as `учитівает`, the dictionary has `учитывать`). A word of 8 letters or
  more counts as a form of a dictionary word if a word starts with it minus its last 3 letters. Such a candidate
  needs the margin of a dictionary word, it never beats a current word that is a form of a dictionary word itself.
  Measured with `dictgen eval` (FrequencyWords): false switches on rare words 0.187% -> 0.193% (limit 0.2%), on
  frequent words 0.000%; rare Russian words typed in the Ukrainian layout restored 6% -> 14%, Ukrainian words typed in
  Russian 29% -> 42%.
- Automatic literary mode: a word that is in the dictionaries of two layouts with different text (`формі` uk,
  `формы` ru) is converted when the previous word was in the other language (before, it was always kept).
- A punctuation key typed alone (`"` in the Russian or Ukrainian layout) was not remembered in the automatic modes, so
  the hotkey did nothing. It is a one-key word for the hotkey now; the next word does not join it.
- The hotkey on a word made only of punctuation skips the layout where the text would not change (`"` in ru is `"` in
  uk): ru `"` -> en `@` at once.

### Changed
- Settings, Sounds: the file field takes either a bare name, which is looked for in the `sounds` folder of the
  program (default; `switch2.wav`), or a full path. The **Browse...** button opens a file dialog in the `sounds`
  folder; a file from there is stored by its name only, a file from another folder with its full path. The **Play**
  button plays the sound of the field. An old setting such as `sounds\switch1.wav` still works.
- The search and playing of the sound moved to `lite-switcher-core` (`sound.rs`); the daemon and the settings use it.
- Texts in the three language files (`sounds.browse`, `sounds.play`, `sounds.dialog_filter`, `sounds.dialog_title`,
  new `sounds.path`), the Help pages and README.
- `tools/e2e/lone-key.ps1`: live check of a lone punctuation key and the hotkey (any mode).

## 0.12.0 - 2026-10-27

### Changed
- New icon: the old one is removed, the new one is made from the logo "blue-yellow LS" (`icons/source.png`, a picture
  whose transparent background is a drawn checkerboard). `tools/icons/make-icons.py` cuts the logo out by colour,
  makes a clean antialiased edge (colours are premultiplied when the picture is made smaller, so there is no fringe)
  and writes the PNG files (16, 32, 64, 256, 512 px) and `lite-switcher.ico` (16 to 256 px). From 128 px the icon is
  the picture with a soft shadow; up to 64 px it is redrawn flat with a thicker, continuous outline, so it stays
  readable in the tray and in Explorer.
- The `sounds` folder (`switch1.wav`, `switch2.wav`) is part of the distribution (`tools/release.ps1`).
- A relative path of a sound file in **Sounds** (for example `sounds\switch1.wav`) is looked for next to the program
  (and in the folders above it, like the other data folders). Before, it was relative to the working directory, which
  is not the folder of the program when it starts with Windows.

## 0.11.0 - 2026-10-27

### Added
- The icon of the program: `icons/` has the source picture, PNG files (16, 32, 64, 256, 512 px) and the multi-size
  `lite-switcher.ico`, made by `tools/icons/make-icons.py` (rounded corners, cropped to a square).
- The icon is used everywhere: the three executables carry the `.ico` (file icon in Explorer and the taskbar), the
  tray icon, the title bar and taskbar icon of the settings and About windows, and the picture in the About window.
  The PNG files are built into the executables (`lite_switcher_core::icon`), nothing is read from disk.

### Changed
- The help pages have no elements of the page generator any more (credit line with links, update notice, Reply,
  Remark and Copy source buttons); the theme and mode switches stay and are translated for Russian and Ukrainian.
  `tools/help/clean-help.py` does this after the pages are made with the skill.

## 0.10.0 - 2026-10-27

### Added
- Tray menu items **Help** and **About...** (texts in the three language files: `tray.help`, `tray.about`,
  section `[about]`, `buttons.close`).
- **About...** starts `lite-switcher-settings.exe --about`: a small window in the centre of the screen with the icon,
  the version (from `Cargo.toml`), the description, the copyright and the licences. It is a separate process, so the
  keyboard hook of the daemon is never blocked.
- **Help** opens `Help\Help_<language code>.html` in the browser, by the **Language** setting (English if there is no
  page for the language). The `Help` folder has three self-contained pages (English, Russian, Ukrainian): quick start,
  hotkeys, modes, how the automatic switching works, tray menu, every settings tab, language packs, the config file,
  limits and a troubleshooting table. They were made with the `answer-me-with-html` skill from Markdown drafts.
- Tests: the page choice (language, English fallback, no path tricks) and a page for every language of the
  `Language` folder. `tools/release.ps1` copies `Help`.

### Fixed
- README: the broken path of the 1C pack.

## 0.9.6 - 2026-10-27

### Added
- The three executables (`lite-switcher.exe`, `lite-switcher-settings.exe`, `dictgen.exe`) carry version
  information: file description, file and product version (from `Cargo.toml`), product name, internal and
  original file name, copyright. It fills the "Details" tab of the file properties (build script with the
  `winresource` crate; needs the resource compiler `rc.exe` of the Windows SDK, without it the build only warns).

## 0.9.5 - 2026-10-26

Live check of the automatic modes (`tools/e2e/auto-literary.ps1`: 12 scenarios, `auto-programming.ps1`: 8 scenarios,
release daemon, isolated config) - all scenarios pass after the two fixes below.

### Fixed
- After a word was replaced on Enter, the daemon kept the layout of the replaced word as the "start layout" of the
  next word. If the layout was changed after Enter (the usual case), the next word counted as typed with a
  changed layout and was skipped (and in one run the hotkey that followed doubled the text).
- In the programming mode a token that starts with `#` or `&` was not recognised when it came right after an
  automatically replaced word (the first key was dropped): `№область` typed in the Russian layout was not repaired
  to `#область`.

## 0.9.4 - 2026-10-26

### Fixed
- The `<` and `>` buttons of the row of tabs no longer make the row jump back, and the last tab can be reached:
  the buttons bring the previous or the next tab into view (instead of setting a scroll offset that the
  scroll area clamped and animated back).

## 0.9.3 - 2026-10-26

### Changed
- The row of tabs in Settings scrolls when the window is too narrow for all the tabs: `<` and `>` buttons
  appear at its ends (and the mouse wheel or a drag over the row scrolls it).

## 0.9.2 - 2026-10-26

### Changed
- The "Open the config folder" button moved from the Troubleshooting tab to the footer of the settings window,
  to the right of Save and Reload.

## 0.9.1 - 2026-10-26

### Changed
- `mcp-dump` restarts the platform server when it dies on a query and skips that query; the crawl of the
  1C platform is complete: 1204 types, 447 methods, 86 properties, 3741 members (5,298 distinct names).
- The local 1C pack was rebuilt with the platform layer (11,762 words: 256 seed, 5,298 platform, 7,502 mined).
  Measured: seed 1464 of 1464, replay of 1,000,000 tokens of real code 1 text change (0.0001%, same as
  before), 60,000 ordinary words 0 changed, about 22 us per decision. The thresholds are met.
- The release script was run: `dist\Lite_Switcher-0.9.0.zip` has no programming packs (no `-WithProgramming`).

## 0.9.0 - 2026-10-26

Stage 6 of the automatic switching: hardening and delivery.

### Added
- The automatic modes do nothing when the focus is in a standard password field (an edit control with
  the password style); a scenario in `tools/e2e/auto-literary.ps1` checks it. Fields drawn by applications
  themselves cannot be recognised (README, Limitations).
- Benchmarks (`cargo bench -p lite-switcher-lang`, criterion) and `docs/benchmarks.md`: literary decisions
  1-13 us, 1C decisions 12-170 us (6 to 40 keys), the key table 22 ns per 6 keys, pack discovery 0.7 ms,
  opening a pack 2.6 ms, the data of all packs 1.5 MB (NFR-1...NFR-4 met).
- `tools/release.ps1`: release build into `dist\Lite_Switcher-<version>` and a zip with the programs, `Language`,
  the packs, licences and docs; the programming packs only with `-WithProgramming`, never the local lexicon.
- `mcp-dump` skips a query that the server does not answer in 60 seconds (the server of the platform
  hangs on some queries) and stops, with the cache saved, after three such queries in a row.

### Changed
- The 1C detector renders the keys of a token once per layout instead of for every reading: 24 keys 113 -> 77 us,
  40 keys 265 -> 170 us.
- Logging was checked: the log has layout ids, lengths, reasons and times, never typed words (README).

## 0.8.0 - 2026-10-26

Stage 5 of the automatic switching: sources and delivery.

### Added
- `LICENSE` (MIT, code); `NOTICE` describes the data of the 1C pack. `docs/adding-a-language.md`: how to add a
  literary or a programming language (Rust, C++ and others), with the commands of `dictgen`.
- `dictgen mcp-dump`: reads the names of the 1C platform (types, global methods and properties, members of
  every type) from the MCP server of `.mcp.json`; only names are saved; the result is cached in the file and a
  second run asks only for what is missing. `dictgen programming --platform <dump.json>` adds them as a layer
  under the mined names (flag `platform`).
- The local lexicon: `dictgen programming --local --bsl <folder> --out <pack>/local`. A programming pack reads
  `local\words.fst` next to the published words (read into memory, so it can be rebuilt while the daemon runs;
  a broken file is ignored). Never committed (`.gitignore`).
- `dictgen` refuses to write a published data file bigger than 5 MB.
- Tests: the public pack has no identifier used by fewer than `--min-groups` independent projects, the local
  one has it; the local layer of a pack.

### Changed
- The 1C dictionary (`words.fst`, `pack.ini`) is no longer committed: it is built from private code
  (decision of the owner). Only `ProgrammingLanguages/1c/seed.txt` is in git; the rest is in `.gitignore`.
- The data licence CC BY-SA 4.0 for the literary packs is accepted by the owner.

## 0.7.0 - 2026-10-26

Stage 4 of the automatic switching: the programming mode (`Auto programming`, language 1C).

### Added
- The programming detector (`lite-switcher-lang`): dictionary only, case-insensitive. A token is
  looked up as a whole and as a split (a part in one layout, a part in another) in every layout the
  pack needs; a sigil (`#`, `&`) followed by a known word is accepted; a word of up to three
  letters has to be a keyword of the language; only trailing punctuation keys are tried as
  punctuation; hybrids like `ЕстьNull` keep their layout.
- `ProgrammingLanguagesc`: pack with 7,756 words built from a seed list (keywords, directives,
  preprocessor) and from a public slice of real code (a token counts only if it is used in at least
  3 independent project groups and occurs at least 20 times).
- `dictgen programming`, `dictgen eval-programming` (seed check, replay of real code, ordinary words
  with `--prose`), `dictgen list`.
- The daemon replaces a token in the programming mode like in the literary one (same input gate,
  trigger handling and cycle continuation); `target_hkl` of the plan lets the layout be chosen by
  the pack.
- `tools/e2e/auto-programming.ps1`: live scenarios (run only when nobody works at the PC).
- `.gitignore`: `ProgrammingLanguages/*/local/` (the local lexicon, never committed).

### Measured
- Seed: 1464 of 1464 decisions correct (244 forms, 3 case variants, 2 layouts).
- Replay of 1,000,000 tokens of real code: text changed 1 (0.0001%, `правыйшифт` -> `правыйiban`),
  threshold 0.01%; about 27 microseconds per decision.
- 60,000 frequent ordinary words (ru, en) typed correctly: 0 changed.

## 0.6.0 - 2026-10-26

Stage 3 of the automatic switching: the literary mode (`Auto literary`) works.

### Added
- Automatic replacement of a word typed in the wrong layout. The word is checked when it is ended
  with a space, Enter or a punctuation key that is never a letter in the installed layouts; the
  decision takes a few microseconds. The ending key is swallowed and typed again after the
  replacement (a punctuation key as the character of the new layout, Enter as Enter). The convert
  hotkey continues the cycle from the new layout.
- Input gate: the keys that the user types while a word is being replaced are held back and replayed
  afterwards (at most 200 ms).
- The literary detector (`lite-switcher-lang`): rules (letters on punctuation keys, forbidden
  bigrams, abbreviations in capitals, exceptions), a dictionary word beats a word that only looks like
  one, letter trigram costs with margins, punctuation around the word is tried both as letters and as
  punctuation, the language of the previous word breaks ru/uk ties, a word that looks the same in the
  other layout is left alone.
- The Troubleshooting flags take effect: Backspace, arrows, Delete and a layout change while a word is
  typed make it "unclean" and it is skipped (the hotkeys are never blocked).
- `dictgen` tool: `dictgen literary` builds a pack from a word-count list, `dictgen eval` measures
  false switches and restored words on frequent and rare words and checks the acceptance thresholds.
- Packs `LiteraryLanguages\en`, `ru`, `uk` (46-48 thousand words each, 1.3 MB in total) built from
  FrequencyWords 2018; `NOTICE`, `LICENSE-DATA`.
- `tools\e2e\auto-literary.ps1`: a live check of the automatic mode in a text box (run it when
  nobody works at the computer).

### Changed
- `WordBuffer` keeps the keys typed after the word (punctuation too), the layout at the start of the
  word and the "unclean" bits; in an automatic mode the keys are classified by the key table
  (letter, separator, ambiguous) instead of asking Windows for every key.
- Delete no longer clears the typed word (it removes what is after the caret).
- Measured accuracy replaces the prototype figures in the architecture and the specification.

## 0.5.0 - 2026-10-26

Stage 2 of the automatic switching: the infrastructure of the language packs. There are no packs yet,
so the automatic modes still work as manual.

### Added
- New crate `lite-switcher-lang` (no WinAPI): the manifest `pack.ini` with validation (required fields,
  the code must match the folder name, supported data format, file names cannot leave the pack
  folder), discovery of the packs in `LiteraryLanguages` and `ProgrammingLanguages` (only manifests
  are read; broken packs are skipped and reported), activation rules, opening of the data (`words.fst`
  through memory mapping, `ngram3.bin`, `exceptions.txt`) with SHA-256 checks, and the key rendering
  table with key classes (letter / separator / ambiguous) that replaces the slow `ToUnicodeEx`.
- Daemon: packs are found and the data of the active ones is opened in a background thread whenever
  the config changes; the finished set replaces the old one atomically, the data of packs that are no
  longer active is released. If the selected automatic mode has no active pack, the tray tooltip says
  that it works as manual.
- Settings: tabs "Literary language" (check boxes, "Found N, active M", a note for packs without an
  installed layout) and "Programming language" (radio buttons, one language); the hint in Common is
  shown only when the selected mode has no active pack. The check boxes are stored in
  `[literary_language] enabled` (`auto` when all found packs are checked).
- `LITE_SWITCHER_DATA_DIR` environment variable: look for the data folders only there (tests).

## 0.4.0 - 2026-10-26

Stage 1 of the automatic switching (`docs/auto-switching-spec.md`): modes and the Troubleshooting key
flags. The automatic modes themselves are not built yet (they work as manual).

### Added
- `[common] mode = manual | auto_literary | auto_programming` (default `manual`). The old
  `autoswitch` flag is read once when `mode` is absent (`true` -> `auto_literary`) and is not written
  any more.
- Tray menu: the "Auto-switching" check box is replaced by the "Mode" submenu with the items
  "Auto literary", "Auto programming" and "Manual" (the check mark follows the current mode).
- Settings, Common / General: the "Mode" drop-down list instead of the check box.
- Settings, Troubleshooting: the group "Do not switch the keyboard layout if any keys have been
  pressed" with seven check boxes (Backspace, Left/Right/Up/Down arrow, Delete, Change layout) and the
  matching `no_switch_if_*` keys in `[troubleshooting]` (all checked by default). The values are
  stored; they take effect when the automatic switching is built.
- Config sections `[literary_language] enabled` (`auto` or pack codes) and
  `[programming_language] selected` (one pack code) for the next stage.

### Changed
- The toggle hotkey (`toggle_autoswitch`) now switches between `manual` and the last automatic mode.
- The old texts `tray.auto_switching`, `common.auto_switching`, `common.auto_switching_hint` are removed
  from the language files; the new ones are used.

## 0.3.4 - 2026-10-26

### Changed
- `docs/auto-switching-architecture.md` (version 2) and `docs/auto-switching-spec.md` (version 1.1)
  reworked after `prompts/prompt004.md`: one programming language selected with a radio button;
  auto-replacement also on Enter and unambiguous punctuation (the trigger key is swallowed and
  typed again after the replacement); the convert hotkey continues the cycle after an automatic
  replacement; a group of seven "Do not switch the keyboard layout if any keys have been pressed"
  check boxes in Troubleshooting (Backspace, arrows, Delete, Change layout); decisions on the
  corpora, committing frequency slices and the default mode.
- Estimates replaced by measurements: size and speed of the dictionaries, key rendering and the
  hybrid segmentation, statistics of the 1C corpus per project (23 folders = 12-16 independent
  groups), coverage of the hybrid-word rule (about 60 %), and a prototype of the literary cascade
  on word-frequency lists (accuracy targets in the specification are based on it).
- Added a readiness check (architecture, section 12) with the list of changes of existing code and
  the readiness of every stage.

### Added
- `docs/data-sources.md`: sources of data for the language packs, verified licences (what is used,
  what is excluded and why), attribution template.
- Translations of the new texts (Mode menu, language tabs, programming language radio list,
  Troubleshooting group) in `Language\English.ini`, `Russian.ini`, `Ukrainian.ini`. They are not used
  by the program yet (planned for stage 1); no program code changed.

## 0.3.3 - 2026-10-25

### Added
- `docs/auto-switching-architecture.md`: architecture decisions for the automatic switching (modes,
  language packs, literary and programming detectors, data formats, speed, risks), with the
  measurements that justify them (MCP server probes, statistics of the 1C `.bsl` corpus).
- `docs/auto-switching-spec.md`: technical specification (requirements, config keys, data formats,
  acceptance thresholds, stages) for the automatic switching. No program code changed.

## 0.3.2 - 2026-10-25

### Changed
- The tray menu item is written with a capital letter: "Auto-switching" / "Автопереключение" /
  "Автоперемикання" (hand edit of the language files, the test was updated).
- `.gitignore`: `.mcp.json` and `.MCP` are ignored too.

## 0.3.1 - 2026-10-23

### Changed
- The names of the keyboard layouts are taken from Windows again, in the language of the system
  (e.g. `Русский (Россия)`), as before 0.3.0. They are not translated by the program, the `[layouts]`
  groups are removed from the language files.

## 0.3.0 - 2026-10-23

### Added
- Internationalization of every text of the daemon (tray menu, tooltip) and of the settings
  (window title, tabs, labels, buttons, hints, status messages, hotkey names) into English, Russian
  and Ukrainian.
- `Language` folder with one `.ini` file per language (`English.ini`, `Russian.ini`, `Ukrainian.ini`),
  split into groups (`[tray]`, `[tabs]`, `[buttons]`, `[common]`, `[hotkeys]`, `[troubleshooting]`,
  `[sounds]`, `[status]`, `[app]`). The folder is searched next to the executables and in
  the parent folders (so it is found when the programs run from `target\debug`).
- English is built into the binaries (`English.ini` is embedded at compile time) and is the fallback
  for missing texts, so the programs work even without the `Language` folder.
- "Language" drop-down in the "General" group of the "Common" tab. Its items are English plus the
  languages found in the `Language` folder (a file is a language if it has `[language] code` and
  `name`), so a new translation appears after dropping a file into the folder. The texts of the
  settings change immediately when another language is picked.
- `[common] language` in `config.ini` (`en`, `ru`, `uk`...). The daemon reads it at start and
  updates the tray menu when the config changes.
- Tests: every language file has exactly the keys of `English.ini` (and the same `{placeholders}`),
  and every text key used in the code exists - a new text must be added to all three files.

### Changed
- The tray menu item and the check box in the settings are called "auto-switching" (translated:
  "автопереключение" / "автоперемикання").
- Keyboard layouts were shown with English names (`English (USA)`...); reverted in 0.3.1.

## 0.2.0 - 2026-10-23

### Added
- Tray menu item "Автоперемикання" with a check mark. The automatic switching itself is a stub for
  now: the flag is stored in `config.ini` (`[common] autoswitch`, default `false`) and shown on the
  "Common" tab of the settings. The flag and the menu stay in sync with the file in both directions.
- Hotkey `Shift+Break` (`convert_selection`): converts the selected text to the next layout of the
  list. The layout the text was typed in is detected from the text itself (the layout that can type
  most of its letters, the current layout wins a tie); the result stays selected, so pressing the
  hotkey again continues the cycle.
- Hotkey `Alt+Break` (`invert_case`): inverts the case of the selected text.
- Hotkey `toggle_autoswitch`: turns the automatic switching on / off. No key is assigned by default;
  set it in the settings or in `[hotkeys]`.
- The hotkeys of the selection actions can be cleared (empty value in `config.ini`) and are edited on
  the "Hotkeys" tab; the settings refuse to save two actions with the same hotkey.
- The selected text is read with Ctrl+C and replaced with Ctrl+V; the previous clipboard content
  (all byte-copyable formats) is restored afterwards. It runs in a background thread, so the
  keyboard hook never waits for the application.
- Alt / Win based hotkeys no longer open the menu bar / Start menu of the application.

### Changed
- The "Pause" item is removed from the tray menu: layouts are switched either automatically (to be
  done) or manually by the hotkeys. To stop the program use "Exit".
- The icon no longer changes colour (it showed the removed pause state).
- `Pause` and `Break` are the same key; the config accepts both names and writes `Pause`.

### Fixed
- Turning autostart off removed the autostart entry of any copy of the program; now only the entry
  that points to the running executable is removed (and the registry key is opened for writing).

## 0.1.1 - 2026-10-22

### Fixed
- The conversion cycle no longer starts from the beginning of the layout list. After the hotkey the
  word goes to the layout that follows the current one in the list, then to the next ones, and the
  last step returns to the original layout. With the list `en, ru, uk`: typed in `uk` -> `en` -> `ru`
  -> `uk`; typed in `ru` -> `uk` -> `en` -> `ru`.
- The current layout is now read from the window that has the keyboard focus (`GetGUIThreadInfo`),
  not only from the thread of the foreground top-level window. In some applications the latter
  reports a wrong layout, which made the cycle start from the wrong place. The layout change request
  is sent to the focused window too.

### Changed
- The list of layouts and their order are taken when the daemon starts (and when `config.ini`
  changes), not on every hotkey press.
- Debug log (`log_level = debug`) shows the layout list and the cycle order of each conversion.
- `LITE_SWITCHER_TEST_INSTANCE` environment variable lets a test copy of the daemon run next to
  the real one (different single-instance mutex). For development only.

## 0.1.0 - 2026-10-21

First working version.

### Added
- Cargo workspace: `lite-switcher-core` (library), `lite-switcher` (daemon),
  `lite-switcher-settings` (settings editor).
- Hotkey (default `Pause`, configurable) converts the last typed word to another keyboard layout;
  repeated presses cycle through the layouts and back to the original one. Spaces typed after the
  word are kept.
- Layouts are taken from the system (`GetKeyboardLayoutList`); no languages are hard-coded.
- `%APPDATA%\LiteSwitcher\config.ini` with the sections `common`, `hotkeys`, `troubleshooting`,
  `sounds`; created with defaults and comments on the first start; hot reload.
- Daemon: low-level keyboard and mouse hooks, tray icon (Settings, Pause, Exit), single instance,
  ignored applications list, optional log file and sound, autostart with Windows.
- Settings editor (egui) with a tab for each config section, hotkey capture and layout selection.
- Unit tests for the config, hotkeys, layouts and the word buffer; `README.md`.
