1|# Changelog
2|
3|All notable changes to this project are documented here.
4|The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
5|and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
6|
7|## [2.0.0] - 2026-12-30

### Changed

- Speech recognition now runs on TinyASR instead of T-one: on the FLEURS ru test set
  (775 clips, 15 098 words) word error rate drops from 13.95% to 5.97%, and on a
  100-clip run through the app's own streaming pipeline it is 4.09%. The model file
  shrinks from 287 MB to 38 MB, peak memory during recognition from about 452 MB to
  149 MB, and the speed more than doubles (31.7x real time against 14.7x on four threads).
- Punctuation, capitalisation and paragraph breaks come from the model, so the app no
  longer needs a separate punctuation model.
- The whole application is rewritten in Rust: no Python runtime, no Qt, no ONNX Runtime.
  The installer is 42.9 MB instead of 201 MB.
- Settings live in the same file and keep the same format (settings.json, version 9), so
  an upgrade from 1.0.x keeps the position, colours and presets untouched.
- The settings window is a separate light window again, with the three pages of 1.0.2:
  General, Appearance, About.

### Added

- Word dimming follows time, not line breaks: a word stays bright for the number of
  seconds set in "Подсветка активного текста" and then fades into the history layer.
- "Запомнить положение окна" button and a drag mode that turns the caption bar into a
  movable window, so the custom position can be set with the mouse.
- Shadow, text alignment and letter/line spacing are applied to the caption text.

### Fixed

- The caption bar no longer covers the mouse: clicks pass through it, except in drag mode.
- Only one copy of the app runs at a time; a second launch exits immediately.
- The autostart checkbox shows what the installer actually wrote to the registry.

[2.0.0]: https://github.com/600dr3450n/live-captions-ru/releases/tag/v2.0.0

## [1.0.2] - 2026-11-16
8|
9|### Fixed
10|
11|- Buttons in the app's own dialogs are Russian again. Qt keeps the captions of its
12|  standard buttons ("OK", "Yes", "No", "Cancel") in a translation file that was never
13|  loaded, so the reset confirmation offered English "Yes" and "No" in an otherwise
14|  Russian interface. The app now loads Qt's Russian translation and builds every message
15|  box with explicit Russian buttons, so a missing translation file in a future bundle
16|  cannot bring the English captions back.
17|- The reset confirmation asks with "ОК" and "Отмена" instead of Qt's "Yes" and "No", and
18|  cancelling it leaves every setting untouched.
19|
20|[1.0.2]: https://github.com/600dr3450n/live-captions-ru/releases/tag/v1.0.2
21|
22|## [1.0.1] - 2026-11-14
23|
24|### Fixed
25|
26|- The settings label for the word highlight duration is back to "Подсветка активного
27|  текста". The 1.0.0 wording described the mechanism instead of the setting.
28|- The tray icon no longer carries a status dot in its lower right corner. The yellow and
29|  red badges appeared on their own while the app was running and read as a defect. The
30|  tray now has exactly two looks, captions on and captions off, and the tooltip stays
31|  the program name.
32|
33|[1.0.1]: https://github.com/600dr3450n/live-captions-ru/releases/tag/v1.0.1
34|
35|## [1.0.0] - 2026-11-03
36|
37|First public release.
38|
39|### Added
40|
41|- Live Russian captions for the sound the computer plays on its default output device:
42|  WASAPI loopback capture that follows the default device and reconnects when it changes.
43|- Local recognition with the T-one CTC model (71 M parameters) on ONNX Runtime, fed with
44|  300 ms chunks and its own CTC decoder instead of the sherpa-onnx Python runtime.
45|- Three text levels in the overlay, each with its own transparency: the previous phrase,
46|  the current phrase with the active word highlighted, and the not yet confirmed tail.
47|- Caption window that stays on top, never takes focus and is excluded from screen capture
48|  and screenshots.
49|- Settings dialog in Russian with a live preview on the real overlay: position, width,
50|  line count, font, spacing, alignment, colour, transparency, outline and backdrop.
51|- Energy gate in front of the model. Chunks that cannot carry speech never reach it,
52|  which brought idle CPU from 74.7 to 10 to 11 percent of one core.
53|- Self-monitoring: the pipeline restarts after 60 seconds of sound without text, and the
54|  process relaunches itself above 1024 MB of working set. Both events are logged.
55|- Offline operation: no network access at runtime, no telemetry, no crash reporting.
56|- Model checksum verification on every start, and a log that records events but never the
57|  recognised text.
58|- Installer that runs without administrator rights, and a portable archive. Both ship the
59|  speech model inside the package.
60|
61|[1.0.0]: https://github.com/600dr3450n/live-captions-ru/releases/tag/v1.0.0