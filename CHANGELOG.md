# Changelog

Full release notes are on [GitHub Releases](https://github.com/lusor-ai/phone-cli/releases).

## 0.7.11 (2027-01-02)

### Added

- **Opt-in typing verification (`phone type --verify` and MCP `verify`).** Added opt-in post-type screen verification that retries up to three times (150 ms apart) to confirm typed text reached the target field, fails with `type_unverified` while skipping `--submit` and returning the fresh snapshot if text landed elsewhere, accepts masked or password fields, and stays off by default so normal typing adds zero extra reads ([#191](https://github.com/lusor-ai/phone-cli/pull/191) by [@anuraag45](https://github.com/anuraag45)).
- **Opt-in Android Helper focus check on `phone type --verify`.** When `--verify` (or MCP `verify: true`) is passed on Android with the Helper DEX, a targeted tap on a text field checks whether input focus followed before clearing or typing and fails cleanly with `not_focused` if another field kept focus while a list was still settling, while keeping default `phone type` fast with zero extra waits or blocking errors ([#189](https://github.com/lusor-ai/phone-cli/pull/189) by [@xieweizhi](https://github.com/xieweizhi)).

### Fixed

- **Clear-only MCP `phone_type` calls.** Allowed `phone_type` over MCP to accept `clear: true` with empty, missing, or `null` `text` while still rejecting empty `text` without `clear: true` ([#166](https://github.com/lusor-ai/phone-cli/pull/166) by [@shiv-slbs](https://github.com/shiv-slbs)).
- **MCP snapshot generation validation.** Rejected invalid non-integer or negative `seq` values in MCP `phone_tap` and `phone_type` before dispatching any device action ([#136](https://github.com/lusor-ai/phone-cli/pull/136) by [@YadurajManu](https://github.com/YadurajManu)).
- **Degraded iOS accessibility transition dumps.** Retained the last healthy epoch-scoped iOS accessibility snapshot across transient degraded dumps with a bounded retry deadline and single-render healthy reads ([#167](https://github.com/lusor-ai/phone-cli/pull/167) by [@AmatsuZero](https://github.com/AmatsuZero), fixes [#100](https://github.com/lusor-ai/phone-cli/issues/100), Reported by [@prathamsharma-01](https://github.com/prathamsharma-01)).
- **iOS field text ending like state markers.** Quoted iOS accessibility tree values that end with state-like tokens so `lusor-format` and `lusor-ios-native` preserve literal text ([#135](https://github.com/lusor-ai/phone-cli/pull/135) by [@ReljaDev3](https://github.com/ReljaDev3)).
- **Typing after existing text on iPhone and Android.** Moved the caret to the end of already-filled fields before appending text (while skipping caret moves on empty Android hint-only `EditText` fields and keeping humanized typing cadence intact) ([#134](https://github.com/lusor-ai/phone-cli/pull/134) by [@ReljaDev3](https://github.com/ReljaDev3)).
- **Android password flag and hint preservation in snapshots.** Preserved the Android `password` attribute and separate `hint` field across XML, Helper DEX, and session snapshot serialization so password fields redact safely and empty placeholders stay distinguishable from entered text ([#168](https://github.com/lusor-ai/phone-cli/pull/168) by [@Ashish11828](https://github.com/Ashish11828), fixes [#165](https://github.com/lusor-ai/phone-cli/issues/165), Reported by [@paulobike](https://github.com/paulobike)).
- **Android vertical scroll container selection and Compose half-sheet coverage.** Preserved `scrollable` metadata on elements so vertical `phone scroll` skips horizontal-only strips and short filter rows (fixes [#173](https://github.com/lusor-ai/phone-cli/issues/173), Reported by [@dilberx](https://github.com/dilberx)), kept generic iOS `ScrollView` containers eligible for horizontal scroll clamping, and added Compose half-sheet and window-layer scrollable regression tests ([#195](https://github.com/lusor-ai/phone-cli/pull/195) by [@itslokeshx](https://github.com/itslokeshx)).
- **Android system navigation bar tap warnings.** Emitted a zero-probe warning on `phone tap` and `phone long-tap` when a resolved element's center falls inside the Android system navigation bar frame ([#188](https://github.com/lusor-ai/phone-cli/pull/188) by [@ArshPunisher](https://github.com/ArshPunisher), fixes [#153](https://github.com/lusor-ai/phone-cli/issues/153), Reported by [@aryankasaudhan07](https://github.com/aryankasaudhan07)).
- **Android device lease matching across ADB address changes.** Matched Android leases by hardware serial (`ro.serialno`) across Wireless Debugging port changes, USB and Wi-Fi switches, and mDNS aliases, with bounded serial-probe timeouts, atomic lookup on status/renew/release, and zero-probe direct-key rejection ([#193](https://github.com/lusor-ai/phone-cli/pull/193) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#192](https://github.com/lusor-ai/phone-cli/issues/192)).
- **Windows ADB server prestart, Direct ADB USB discovery, and launcher fixes.** Prestarted the Windows `adb` server detached to avoid pipe handle leaks ([#119](https://github.com/lusor-ai/phone-cli/pull/119) by [@sandeep97reddy](https://github.com/sandeep97reddy)), skipped redundant WinUSB opens during discovery with bounded retry on transient explicit-serial `NotFound` errors (fixes [#181](https://github.com/lusor-ai/phone-cli/issues/181), Reported by [@MekalaKaveri18](https://github.com/MekalaKaveri18)), serialized concurrent Windows `npx` cold starts in `bin/phone.js` ([#178](https://github.com/lusor-ai/phone-cli/pull/178) by [@MekalaKaveri18](https://github.com/MekalaKaveri18)), and resolved bare `PHONE_CLI_BIN` filenames relative to the current working directory ([#182](https://github.com/lusor-ai/phone-cli/pull/182) by [@Moazzam-Siddiqui](https://github.com/Moazzam-Siddiqui)).
- **Android driver, selector, and app-map fixes.** Recognized editable class suffixes and simple class names across `focused_edit_text_len` and selector disambiguation ([lusor-ai/lusor#437](https://github.com/lusor-ai/lusor/pull/437) and [lusor-ai/lusor#441](https://github.com/lusor-ai/lusor/pull/441) by [@omkarjainak](https://github.com/omkarjainak)), used unique temp paths and `--compressed` fallback in `dump_ui_xml` ([lusor-ai/lusor#446](https://github.com/lusor-ai/lusor/pull/446) by [@omkarjainak](https://github.com/omkarjainak)), used current display orientation in `swipe_direction` ([lusor-ai/lusor#448](https://github.com/lusor-ai/lusor/pull/448) by [@omkarjainak](https://github.com/omkarjainak)), kept Android directional swipes inside the active split-screen pane ([lusor-ai/lusor#457](https://github.com/lusor-ai/lusor/pull/457) by [@omkarjainak](https://github.com/omkarjainak)), and preserved app bar chrome inside root `CoordinatorLayout` scroll views in `phone map` fingerprinting ([lusor-ai/lusor#445](https://github.com/lusor-ai/lusor/pull/445) by [@omkarjainak](https://github.com/omkarjainak)).

## 0.7.10 (2027-01-02)

### Added

- **Opt-in snapshot diffs (`phone snapshot --diff` and MCP `diff`).** Added zero-extra-device-read snapshot diffing against the session's last observed screen, reporting added, removed, changed (including in-place resizes), and moved elements, foreground app switches, ref remapping, and scroll shifts while ignoring clock ticks and status-bar noise and rejecting stale pre-diff warm daemons cleanly ([#152](https://github.com/lusor-ai/phone-cli/pull/152) by [@onoja123](https://github.com/onoja123)).

### Fixed

- **Android Helper DEX hash-collision node drops.** Replaced `HashSet<Integer>` hash-only cycle tracking in `UiCapture.Walker` with equality-based tracking and deferred `recycle()` cleanup in the bundled MIT `android-engine/classes.dex` so colliding 32-bit `AccessibilityNodeInfo` hashes no longer drop visible calendar days or entire subtrees ([lusor-ai/lusor#255](https://github.com/lusor-ai/lusor/pull/255) by [@murtazabaanihali](https://github.com/murtazabaanihali), fixes [#71](https://github.com/lusor-ai/phone-cli/issues/71), also reported by [@pram66-afk](https://github.com/pram66-afk)).
- **Android 13+ modifier key chords in `phone press`.** Parsed `ctrl`, `shift`, and `alt` key chords (including `home` and `end` cursor movement) and dispatched `input keycombination` on Android 13 (API 33) and newer across `adb` and Direct ADB, with clear SDK-guard and dispatch-failure errors on older or rejecting builds ([#163](https://github.com/lusor-ai/phone-cli/pull/163) by [@SumantxD](https://github.com/SumantxD), fixes [#118](https://github.com/lusor-ai/phone-cli/issues/118), Reported by [@sandeep97reddy](https://github.com/sandeep97reddy)).
- **Windows Direct ADB USB device open mismatch.** Kept the zero-extra-I/O fast path on cached `nusb` descriptors while adding uncached serial fetching (`Duration::MAX`), non-hub empty-interface ADB endpoint inspection, device-level `0xFF/0x42/0x01` matching, synthetic ID continuity, case-insensitive open-error protection, and platform-specific Windows, Linux, and macOS open hints (fixes [#147](https://github.com/lusor-ai/phone-cli/issues/147), Reported by [@astaXmjy](https://github.com/astaXmjy)).
- **Direct ADB `type --clear` on Android 12 and older.** Aligned `DirectAdbSession::clear_focused` with `AdbClient::clear_focused` so Android 12 and older skip `input keycombination` and clear via `KEYCODE_MOVE_END` plus the focused single-line `EditText` character count instead of silently failing or typing a literal `a`.
- **Zero-width space label fallback.** Treated whitespace-only and `U+200B`-only `text` values as blank when falling back to `content_desc` in `lusor-format` ([lusor-ai/lusor#315](https://github.com/lusor-ai/lusor/pull/315) by [@omkarjainak](https://github.com/omkarjainak)).
- **Faster Direct ADB RSA-2048 key generation.** Switched Direct ADB keypair generation to `aws-lc-rs`, eliminating slow pure-Rust keygen stalls.

## 0.7.9 (2027-01-01)

### Fixed

- **Android system app name resolution in `phone open`.** Resolved common Android system app names (`clock`, `camera`, `phone`, `dialer`, `contacts`, `maps`, `mail`, `email`, `calculator`, `files`) through Android intents across `adb` and Direct ADB ([#160](https://github.com/lusor-ai/phone-cli/pull/160) by [@SumantxD](https://github.com/SumantxD), fixes [#158](https://github.com/lusor-ai/phone-cli/issues/158)).
- **Android asleep-screen diagnostics (`screen_off`).** Probed device screen state only after Android UI reads fail and returned a structured `screen_off` error with a `phone press wakeup` hint, with zero extra calls when the screen is awake ([#161](https://github.com/lusor-ai/phone-cli/pull/161) by [@SumantxD](https://github.com/SumantxD), fixes [#159](https://github.com/lusor-ai/phone-cli/issues/159)).
- **Android popup menu visibility in `phone snapshot -i`.** Kept labeled, enabled `ListView` popup menu items visible in interactive snapshots ([#157](https://github.com/lusor-ai/phone-cli/pull/157) by [@xmayukx](https://github.com/xmayukx), fixes [#156](https://github.com/lusor-ai/phone-cli/issues/156)).
- **Android default `phone scroll` container clamping.** Started default scroll gestures inside cached scrollable list containers without extra screen reads, while ignoring generic full-screen wrappers ([#150](https://github.com/lusor-ai/phone-cli/pull/150) by [@onoja123](https://github.com/onoja123), fixes [#145](https://github.com/lusor-ai/phone-cli/issues/145), Reported by [@dilberx](https://github.com/dilberx)).
- **Direct ADB transient null-root dump retry.** Retried Direct ADB `uiautomator dump` up to 2 times when Android reports a transient null root node ([#151](https://github.com/lusor-ai/phone-cli/pull/151) by [@onoja123](https://github.com/onoja123), refs [#143](https://github.com/lusor-ai/phone-cli/issues/143), Reported by [@Paduchuru-pranathi](https://github.com/Paduchuru-pranathi)).
- **Search-box versus result-row disambiguation.** Preferred the search input or result row based on action intent when both share the same query text ([#146](https://github.com/lusor-ai/phone-cli/pull/146) by [@dipit-sharma](https://github.com/dipit-sharma), fixes [#87](https://github.com/lusor-ai/phone-cli/issues/87), Reported by [@shashvat-singham](https://github.com/shashvat-singham)).
- **Clear-only `phone type --clear`.** Allowed clearing a text field without typing replacement text via `phone type --clear` or `phone type "" --clear` ([#142](https://github.com/lusor-ai/phone-cli/pull/142) by [@onoja123](https://github.com/onoja123), refs [#118](https://github.com/lusor-ai/phone-cli/issues/118), Reported by [@sandeep97reddy](https://github.com/sandeep97reddy)).
- **Ambiguous selector row-context hints.** Included neighboring row labels in `ambiguous_match` errors so agents can pick the right `--index` ([#127](https://github.com/lusor-ai/phone-cli/pull/127) by [@Lokkuchakreshkumar](https://github.com/Lokkuchakreshkumar)).
- **Dash-led `phone type` separator hint.** Added a `--` usage hint when `phone type` fails on text starting with `-` ([#138](https://github.com/lusor-ai/phone-cli/pull/138) by [@pushkar14-mst](https://github.com/pushkar14-mst)).
- **Empty `ComposeView` pass-through handling.** Treated empty ComposeView modal hosts as pass-through containers so visible rows behind them are not marked occluded ([#132](https://github.com/lusor-ai/phone-cli/pull/132) by [@TusharSoni014](https://github.com/TusharSoni014), fixes [#131](https://github.com/lusor-ai/phone-cli/issues/131)).
- **Off-screen frame midpoint validation.** Rejected off-screen element midpoints (`cx >= width || cy >= height`) before dispatching taps ([#89](https://github.com/lusor-ai/phone-cli/pull/89) by [@am-selenephose](https://github.com/am-selenephose)).
- **Test stability and Chinese README parity.** Serialized `PATH` environment mutation in WDA timeout tests and updated `README.zh-CN.md` to list prebuilt Windows `x64` binaries.

## 0.7.8 (2027-01-01)

### Fixed

- **Android fake-omnibox focus wait on `type`.** Kept zero extra ADB calls on normal leaf or already-focused `EditText` fields while polling `dumpsys input_method` (50 ms interval, 1.5 s cap) when `type` targets a non-editable view or an `EditText` container wrapping another element such as the Google Maps search bar ([#91](https://github.com/lusor-ai/phone-cli/pull/91) by [@francis-codex](https://github.com/francis-codex), fixes [#77](https://github.com/lusor-ai/phone-cli/issues/77), Reported by [@akhil27](https://github.com/akhil27)).
- **Android `snapshot -i` sibling View tabs and Material3 bottom-nav wrappers.** Kept unselected same-row sibling `View` tabs in interactive snapshots ([#95](https://github.com/lusor-ai/phone-cli/pull/95) by [@omkarjainak](https://github.com/omkarjainak), fixes [#92](https://github.com/lusor-ai/phone-cli/issues/92)) and filtered unlabeled Material3 bottom-navigation wrappers while recovering the active tab label ([#104](https://github.com/lusor-ai/phone-cli/pull/104) by [@omkarjainak](https://github.com/omkarjainak), fixes [#101](https://github.com/lusor-ai/phone-cli/issues/101)).
- **Snapshot ref stability while clocks advance.** Ignored untargeted plain-text clock and progress-bar updates during snapshot continuity checks so interactive refs stay valid across turns ([#102](https://github.com/lusor-ai/phone-cli/pull/102) by [@Himanshusingh9647](https://github.com/Himanshusingh9647)).
- **Android occluder accuracy for labels, empty wrappers, and navigation drawers.** Stopped non-interactive plain `TextView`, `AppCompatTextView`, and `MaterialTextView` labels from flagging controls as occluded (Reported by [@omkarjainak](https://github.com/omkarjainak), fixes [#94](https://github.com/lusor-ai/phone-cli/issues/94)), skipped unlabeled non-clickable `Button` and `CheckBox` wrappers as occluders ([#105](https://github.com/lusor-ai/phone-cli/pull/105) by [@omkarjainak](https://github.com/omkarjainak), fixes [#103](https://github.com/lusor-ai/phone-cli/issues/103)), and flagged controls covered by side-aligned Android navigation drawer panels ([#114](https://github.com/lusor-ai/phone-cli/pull/114) by [@omkarjainak](https://github.com/omkarjainak), fixes [#108](https://github.com/lusor-ai/phone-cli/issues/108)).
- **Custom `.button` resource IDs in `snapshot -i`.** Treated non-disabled views whose resource ID contains `.button` as interactive controls (Reported by [@prathamsharma-01](https://github.com/prathamsharma-01), fixes [#98](https://github.com/lusor-ai/phone-cli/issues/98)).
- **Turkish dotted and dotless `i` selector matching.** Folded Turkish `İ`, `I`, and `ı` consistently in selector matching and the `phone walk` destructive-action denylist ([#126](https://github.com/lusor-ai/phone-cli/pull/126) by [@RizgarOzan](https://github.com/RizgarOzan)).
- **Android helper input `hint` placeholders.** Used the Android accessibility `hint` text when empty non-password input fields have no visible text or content description ([#130](https://github.com/lusor-ai/phone-cli/pull/130) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#129](https://github.com/lusor-ai/phone-cli/issues/129)).
- **`--desc` hint on `--text` not-found errors.** Kept `--text` strict to visible `text` while hinting `--desc` on 0-match `not_found` errors when matching `content_desc` elements exist (Reported by [@vishwajeetfr](https://github.com/vishwajeetfr), fixes [#112](https://github.com/lusor-ai/phone-cli/issues/112)).
- **Android `adb` SDK discovery.** Discovered `adb` under `$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, and OS default Android SDK paths when `adb` is not on `PATH`, routed all bare `adb` calls through the resolver, and surfaced the resolved path in `phone doctor android` (Reported by [@vishwajeetfr](https://github.com/vishwajeetfr), fixes [#111](https://github.com/lusor-ai/phone-cli/issues/111)).
- **Direct ADB stale USB frame draining.** Drained bounded stale USB `A_WRTE`, `A_OKAY`, `A_CLSE`, and `A_AUTH` frames during Direct ADB handshake and stream reads so USB sessions stay reliable without a host `adb` server (Reported by [@Ayushd172005](https://github.com/Ayushd172005), fixes [#109](https://github.com/lusor-ai/phone-cli/issues/109)).
- **Windows `npx phone-cli` native ZIP extraction and local Cargo binary resolution.** Replaced PowerShell `Expand-Archive` with a built-in zero-dependency `node:zlib` ZIP extractor in `bin/phone.js` so Windows installs do not fail silently (Reported by [@riaayadav](https://github.com/riaayadav), fixes [#125](https://github.com/lusor-ai/phone-cli/issues/125)), and resolved local Cargo builds from the package root ([#123](https://github.com/lusor-ai/phone-cli/pull/123) by [@roshanm20](https://github.com/roshanm20)).
- **`phone map sanitize` and strict validation coverage.** Sanitized and strictly validated `platform`, `edge.action.verb`, and `edge.action.kind` in `phone map` (Reported by [@am-selenephose](https://github.com/am-selenephose)).
- **Screen formatting parity.** Fell back to `content_desc` when visible `text` is whitespace-only, escaped double quotes in `resource_id` attributes, and aligned `display_text` trimming with ECMAScript whitespace rules.

## 0.7.7 (2027-01-01)

### Fixed

- **WSL2 Windows `adb.exe` discovery and UTF-8 BOM handling.** Located `adb.exe` on `PATH` and in the active Windows user's default Android Studio SDK directory when native `adb` is absent on WSL2, and stripped UTF-8 BOM prefixes in `parse_adb_devices` ([#80](https://github.com/lusor-ai/phone-cli/pull/80) by [@clarity-digital-development](https://github.com/clarity-digital-development), fixes [#49](https://github.com/lusor-ai/phone-cli/issues/49)).
- **Android 12 `--clear` field-length scoping.** Scoped Android 12 and older `clear_focused` fallback deletes to the focused single-line `EditText` character count (with 200-delete fallback for passwords, multi-line text, or unreadable dumps, leaving Android 13+ `Ctrl+A` unchanged) so clearing a field does not spill backward into the previous input ([#62](https://github.com/lusor-ai/phone-cli/pull/62) by [@cyber1830](https://github.com/cyber1830)).
- **Clickable row ref persistence in saved snapshots.** Preserved clickable composite row controls when saving snapshots so interactive refs remain valid across subsequent CLI commands ([#69](https://github.com/lusor-ai/phone-cli/pull/69) by [@Himanshusingh9647](https://github.com/Himanshusingh9647)).
- **Direct ADB `phone open` launch error reporting.** Checked `am start` output in `DirectAdbSession` so failed package and URL launches report errors instead of returning `ok` ([#70](https://github.com/lusor-ai/phone-cli/pull/70) by [@shrashansh](https://github.com/shrashansh)).
- **Keyboard-aware Android scroll coordinates.** Shifted Android `phone scroll` gestures above the visible soft keyboard frame while keeping vertical endpoints clear of the top 15% system gesture inset so scrolling does not type into the active input ([#81](https://github.com/lusor-ai/phone-cli/pull/81) by [@maazmuhammad713](https://github.com/maazmuhammad713), fixes [#73](https://github.com/lusor-ai/phone-cli/issues/73)).
- **Missing-ref stale snapshot diagnostics.** Reported `searched_seq` alongside its matching element count separately from `current_seq` on missing-ref errors ([#82](https://github.com/lusor-ai/phone-cli/pull/82) by [@kimtour](https://github.com/kimtour)).
- **Plain `android.view.View` background occluder false positives.** Excluded non-clickable plain `android.view.View` elements carrying only a resource ID (such as VLC player HUD gradients) from flagging visible controls as `[occluded by eN]` while keeping labeled, clickable, `ImageView`, and custom view occluders intact ([#85](https://github.com/lusor-ai/phone-cli/pull/85) by [@BennyPerumalla](https://github.com/BennyPerumalla)).
- **Android Compose icon labels and bundled Helper DEX `app` metadata.** Recovered `content_desc` on Compose `android.view.View` icon buttons, reported root `package_name` in the bundled MIT `android-engine/classes.dex` helper, and fell back to node package metadata when top-level app is absent (Reported by [@huzaifa943](https://github.com/huzaifa943), fixes [#66](https://github.com/lusor-ai/phone-cli/issues/66)).
- **Selector Unicode hyphen and zero-width character normalization.** Folded Unicode hyphens (`U+2010`, `U+2011`, `U+2012`, `U+2212`) to ASCII `-` and stripped invisible format characters (`U+00AD`, `U+200B`..`U+200F`, `U+202A`..`U+202E`, `U+2060`, `U+2066`..`U+2069`, `U+FEFF`) in `normalize_words` so `--text` and `--desc` match labels like `Wi‑Fi`, `r/Android`, and wrapped transit chips (Reported by [@huzaifa943](https://github.com/huzaifa943), [@Tamishsri](https://github.com/Tamishsri), and [@pragati-jain340](https://github.com/pragati-jain340), fixes [#67](https://github.com/lusor-ai/phone-cli/issues/67), [#84](https://github.com/lusor-ai/phone-cli/issues/84), and [#86](https://github.com/lusor-ai/phone-cli/issues/86)).
- **Android Emulator foldable classification.** Stopped misclassifying standard non-foldable Android Emulators as `foldable` from virtual `hinge_angle` sensors (Reported by [@huzaifa943](https://github.com/huzaifa943), fixes [#68](https://github.com/lusor-ai/phone-cli/issues/68)).
- **Wireless ADB IP:port and mDNS TLS deduplication.** Collapsed duplicate `<ip>:<port>` and `adb-<serial>._adb-tls-connect._tcp` entries belonging to the same physical Android device during default selection and omitted `or --platform <ios|android>` from `device_required` when all ready devices share one platform (Reported by [@iamdpsingh](https://github.com/iamdpsingh), fixes [#74](https://github.com/lusor-ai/phone-cli/issues/74)).
- **Hybrid Compose accessibility retention, contrast-box filtering, and macOS Vision caching.** Preserved labeled interactive AX controls during `snapshot -i --read hybrid`, tightened `contrast-ui-box` filtering against Compose chrome and icon interiors, and cached compiled macOS Apple Vision helpers (Reported by [@iamdpsingh](https://github.com/iamdpsingh), fixes [#75](https://github.com/lusor-ai/phone-cli/issues/75)).
- **Android sibling `drawing-order` paint ordering for occlusion.** Reordered sibling subtrees by positive Android `drawing-order` across XML and Helper DEX captures so foreground bottom sheets and overlays are not falsely flagged as occluded by hidden background buttons (Reported by [@putthepieceawaywalter](https://github.com/putthepieceawaywalter) and [@akhil27](https://github.com/akhil27), fixes [#76](https://github.com/lusor-ai/phone-cli/issues/76) and [#79](https://github.com/lusor-ai/phone-cli/issues/79)).
- **Android scroll and swipe system-gesture safe insets.** Clamped centered directional scroll and swipe endpoints to `[0.15, 0.85]` on both axes so high `--amount` gestures stay clear of status-bar, navigation-bar, and edge-back insets (Reported by [@akhil27](https://github.com/akhil27), fixes [#78](https://github.com/lusor-ai/phone-cli/issues/78)).
- **Fast explicit `-d <android serial>` target resolution.** Short-circuited `resolve_auto_target` when `-d` matches a connected ADB serial so commands skip unnecessary iOS, simulator, and WebDriverAgent probes (Reported by [@Tamishsri](https://github.com/Tamishsri), fixes [#83](https://github.com/lusor-ai/phone-cli/issues/83)).
- **Compact snapshot distinct `desc` surfacing.** Preserved distinct accessibility `desc` state in compact `phone snapshot` lines when `text` is also present ([lusor-ai/lusor#247](https://github.com/lusor-ai/lusor/issues/247), reported by [@ratishoberoi](https://github.com/ratishoberoi)).

## 0.7.6 (2026-12-31)

### Added

- **Prebuilt Windows x64 release binaries (`x86_64-pc-windows-msvc.zip`).** Enabled prebuilt `win32-x64` downloads in `bin/phone.js` (bundling `phone.exe` and `android-engine/classes.dex` with PowerShell `Expand-Archive` and `SHA256SUMS.txt` verification) so `npx -y phone-cli` works out of the box on Windows x64 (Reported by [@Prabhat1702002](https://github.com/Prabhat1702002), fixes [#52](https://github.com/lusor-ai/phone-cli/issues/52)).
- **iOS snapshot occlusion hints (`[occluded by eN]`).** Extended zero-I/O occlusion annotations to clear opaque iOS bars and overlays (`Toolbar`, `NavigationBar`, `TabBar`, `Alert`, `Sheet`, `Keyboard`, and interactive controls) while excluding transparent containers and keeping `tap` fast and non-blocking ([#58](https://github.com/lusor-ai/phone-cli/pull/58) by [@deepanshu1422](https://github.com/deepanshu1422), reported by [@rohitsux](https://github.com/rohitsux) and [@Christopher4113](https://github.com/Christopher4113), fixes [#50](https://github.com/lusor-ai/phone-cli/issues/50)).

### Fixed

- **Windows 1 MiB stack-overflow crash in `phone doctor` and `phone doctor ios`.** Heap-boxed large async tunnel and RSD futures across `lusor-ios-native` and `phone-cli` so `phone doctor` no longer overflows Windows's 1 MiB main-thread stack (`0xC00000FD`) (Reported by [@Sameer200506](https://github.com/Sameer200506) and [@InfernoTJ](https://github.com/InfernoTJ), fixes [#51](https://github.com/lusor-ai/phone-cli/issues/51)).
- **Cold one-shot iOS 27 touch readiness wait.** Waited up to 500 ms after the first video packet (capped at 1 s if no video arrives) on brand-new or restarted native iOS 27 display streams before dispatching HID input, adding zero wait on already-live warm daemon or post-read streams ([#59](https://github.com/lusor-ai/phone-cli/pull/59) by [@deepanshu1422](https://github.com/deepanshu1422)).
- **iOS hybrid vision ref continuity.** Excluded untargeted top status-bar vision detections (such as clock ticks) and tolerated minor unrelated OCR churn when native accessibility anchors and the targeted vision control remain unchanged, while keeping `stale_ref` protection for replaced icons, target changes, and material visual drift (Reported by [@NoureddinBakir](https://github.com/NoureddinBakir), fixes [#63](https://github.com/lusor-ai/phone-cli/issues/63)).
- **Warm daemon routing for `phone map record`.** Reused the active warm daemon session in `phone map record` via backwards-compatible `include_raw_screen`/`rawScreen` wire fields so recording no longer collides with Android's exclusive `UiAutomation` slot (`uiautomator dump exit 137`) (Reported by [@govindsain13](https://github.com/govindsain13), fixes [#54](https://github.com/lusor-ai/phone-cli/issues/54)).
- **Android occlusion false positives on pass-through containers and sibling edges.** Skipped non-interactive Android pass-through layout containers (`*Layout`, `*ViewGroup`, `*ScrollView`, `*RecyclerView`, `*ViewPager*`) and switched point containment to strict interior bounds so adjacent sibling controls no longer flag false occlusion (Reported by [@BibekPathak](https://github.com/BibekPathak) and [@rishavnaskar](https://github.com/rishavnaskar), fixes [#60](https://github.com/lusor-ai/phone-cli/issues/60)).
- **iOS multiline text view editing classification.** Recognized `XCUIElementTypeTextView` as editable in `lusor-format` ([lusor-ai/lusor#237](https://github.com/lusor-ai/lusor/pull/237) by [@cayde-6](https://github.com/cayde-6)).
- **Dead command session lock reclamation on macOS.** Reclaimed stale session locks left behind when a `phone` command is killed mid-run on macOS so subsequent commands in the same session do not stay stuck on `[busy]` ([#57](https://github.com/lusor-ai/phone-cli/pull/57) by [@deepanshu1422](https://github.com/deepanshu1422)).
- **Device ID redaction in `phone record --sanitize`.** Replaced hardware Android serials, wireless ADB endpoints, and iOS UDIDs with `[redacted-device]` in `RecordingManifest.device` when `--sanitize` is enabled while preserving unsanitized recordings ([#61](https://github.com/lusor-ai/phone-cli/pull/61) by [@farazkhaf](https://github.com/farazkhaf)).
- **Warm daemon hybrid mode reset between commands.** Derived the warm daemon backend's initial read mode from the active snapshot at the start of each turn so tree selectors no longer capture and decode screenshots after failed, invalidated, or vision-free hybrid turns ([#64](https://github.com/lusor-ai/phone-cli/pull/64) by [@farazkhaf](https://github.com/farazkhaf)).
- **Warm daemon snapshot ref preservation after failed selector lookups.** Restored the previous snapshot generation when a warm selector tap, long-tap, or type fails without returning a fresh screen (`not_found`, `ambiguous_match`, `unsupported`, or `invalid_frame`), matching cold CLI ref behavior ([#65](https://github.com/lusor-ai/phone-cli/pull/65) by [@farazkhaf](https://github.com/farazkhaf)).
- **macOS mock cloud server non-blocking sockets.** Set accepted sockets back to blocking in the mock cloud servers so macOS runs read complete requests ([#56](https://github.com/lusor-ai/phone-cli/pull/56) by [@deepanshu1422](https://github.com/deepanshu1422)).

## 0.7.5 (2026-12-31)

### Changed

- **Hermes Agent plugin guide and manifest.** Updated `integrations/hermes/README.md` and bumped `integrations/hermes/plugin.json` to `0.7.5`, dropping the unpinned skill install step, documenting pinned `v0.7.5` source builds and `&&`-chained hardcoded SHA-256 release verification, and clarifying MIT/`NOTICE` licensing, first-run local iOS 27+ DDI and Apple TSS network contacts, Direct ADB `~/.android/adbkey` creation, screenshot and accessibility model exposure, and operator-locked local versus cloud routing.

### Fixed

- **Operator-locked local and cloud MCP routing.** Locked `phone mcp` (local) and `phone mcp --cloud` across every MCP tool including `phone_doctor`, rejecting conflicting per-call `cloud` booleans and `phone_doctor` targets with `mode_locked`, updating mode-aware `tools/list` schemas, and ensuring saved logins (`LUSOR_API_KEY` or `~/.lusor/config.json`) never turn local use into cloud use.
- **Bytes-only MCP screenshots and fd-anchored `--screenshot-dir` confinement.** Changed MCP `phone_screenshot` to return inline PNG image bytes only by default (rejecting `path` and `base64: false` with `screenshot_path_disabled`), and added opt-in operator `--screenshot-dir <dir>` (`PHONE_CLI_MCP_SCREENSHOT_DIR`) with Unix directory-descriptor traversal (`openat`/`mkdirat`/`unlinkat`), `O_CREAT|O_EXCL|O_NOFOLLOW` `0600` exclusive file creation, and path-based exclusive confinement on non-Unix hosts.

## 0.7.4 (2026-12-31)

### Added

- **Cloud map recording and autonomous walking (`phone --cloud map record` and `phone --cloud walk`).** Routed `phone map record` and `phone walk` over `/v1/interact` direct sessions with generational `{ ref, seq }` targeting, server-side `stale_ref` refresh, multilingual danger-control guardlists (including iOS `Back` controls), checkpoints, resume, dry-run, and strict `app-map.json` v1 validation.
- **Canonical `chrome:v1` app-map fingerprinting and 17-screen Android YouTube app map.** Mirrored `chrome:v1` stable-chrome screen fingerprinting across `phone map record` and `phone walk` with cross-language golden vectors (`app_maps/fingerprint-vectors.json`), updated `app_maps/SCHEMA.md`, and upgraded `app_maps/android-youtube/app-map.json` to a 17-screen, 22-edge real-phone sanitized YouTube navigation map ([#45](https://github.com/lusor-ai/phone-cli/pull/45) by [@jaggureddy11](https://github.com/jaggureddy11)).
- **Android sticky-overlay occlusion hints (`[occluded by eN]`).** Annotated obstructed Android snapshot elements in compact text, Markdown, and JSON (`occluded_by`) purely in memory with zero extra ADB calls or tap latency (Reported by [@jaggureddy11](https://github.com/jaggureddy11), fixes [#40](https://github.com/lusor-ai/phone-cli/issues/40)).
- **`vphone-cli 3.6.0` compatibility.** Added `apps.list` `bundle_id` filter support with automatic `3.5.x` fallback.

### Fixed

- **Live View stale element selection across snapshot refreshes.** Cleared stale selected element refs when a snapshot refresh changes the target, guarded against late in-flight polls on `409 stale_ref`, required an active selection for targeted typing, preserved failed drafts, and added 8 browser regression tests ([#48](https://github.com/lusor-ai/phone-cli/pull/48) by [@farazkhaf](https://github.com/farazkhaf)).
- **Rootless container and GitHub Codespaces tarball extraction.** Passed `--no-same-owner` before `-xzf` in `bin/phone.js` and `install.sh` so GNU `tar` and macOS `bsdtar` extract cleanly under mapped container user namespaces ([#47](https://github.com/lusor-ai/phone-cli/pull/47) by [@Sch476](https://github.com/Sch476)).
- **Android Helper DEX physical display sizing.** Reported rotation-adjusted physical display dimensions via `DisplaySize` instead of focused root node bounds so Spinner dropdowns, popups, and tall scroll containers keep valid element frames (Reported by [@jaggureddy11](https://github.com/jaggureddy11), fixes [#39](https://github.com/lusor-ai/phone-cli/issues/39) and [#41](https://github.com/lusor-ai/phone-cli/issues/41)).
- **Android media key dispatch via `cmd media_session dispatch`.** Routed `play_pause`, `media_play`, `media_pause`, `media_next`, `media_prev`, `rewind`, and `fast_forward` through `cmd media_session dispatch` across `adb`, Direct ADB, and `LocalAdbBackend` with automatic `input keyevent` fallback (Reported by [@jaggureddy11](https://github.com/jaggureddy11), fixes [#42](https://github.com/lusor-ai/phone-cli/issues/42)).
- **Cold `type --res` recovery and unfocused-type warning accuracy.** Added a single fast retry only on transient empty, chrome-only, or IME-only `not_found` reads, preserved persisted session snapshots on failed selector lookups, suppressed false unfocused warnings on chrome/IME snapshots, and ignored transient Android system-bar chrome in continuity checks (Reported by [@jaggureddy11](https://github.com/jaggureddy11), fixes [#43](https://github.com/lusor-ai/phone-cli/issues/43)).
- **Global install + warm `--daemon` guidance and `--wda-url` Lusor runner clarity.** Documented global install plus `phone daemon start` / `--daemon` over per-call `npx` for auto-hiding overlays ([#46](https://github.com/lusor-ai/phone-cli/pull/46) by [@jaggureddy11](https://github.com/jaggureddy11), fixes [#44](https://github.com/lusor-ai/phone-cli/issues/44)), and clarified across docs and HTTP 404 errors that `--wda-url` connects to Lusor's `apps/ios-wda` runner rather than stock Appium WebDriverAgent (Reported by [@Christopher4113](https://github.com/Christopher4113)).

## 0.7.3 (2026-12-30)

### Added

- **Optional `--humanize` natural touch motion and `swipe_catch`.** Added MIT `--humanize` natural touch motion (`tap`, `type`, `swipe`, `scroll`, and `swipe-catch`) and guarded `swipe_catch` momentum braking across iOS and Android.
- **Multilingual `phone walk` danger-control coverage.** Expanded `phone walk` denylist coverage with localized danger terms, force-stop protections, and resource-ID matching. ([#22](https://github.com/lusor-ai/phone-cli/pull/22) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#21](https://github.com/lusor-ai/phone-cli/issues/21))

### Fixed

- **Android `phone snapshot -i` button, row, and overlay label recovery.** Recovered labels for single-child wrapped controls ([#20](https://github.com/lusor-ai/phone-cli/pull/20) by [@r-scheele](https://github.com/r-scheele)), named Android buttons and list rows across Helper DEX and plain ADB ([#27](https://github.com/lusor-ai/phone-cli/pull/27) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#26](https://github.com/lusor-ai/phone-cli/issues/26)), and identical-bounds sibling overlay labels (Reported by [@tamatar-23](https://github.com/tamatar-23), fixes [#29](https://github.com/lusor-ai/phone-cli/issues/29)).
- **Privacy redaction in `phone map sanitize` and `phone map validate`.** Added international and local phone number redaction ([#24](https://github.com/lusor-ai/phone-cli/pull/24) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#23](https://github.com/lusor-ai/phone-cli/issues/23)) and GitHub, GitLab, AWS, payment-provider, npm, and Hugging Face token redaction ([#25](https://github.com/lusor-ai/phone-cli/pull/25) by [@SakifAzwad](https://github.com/SakifAzwad)).
- **Spotify URI links and `uiautomator dump` recovery.** Accepted `spotify:` URI links, explained `uiautomator dump` idle-state failures, and cleaned up stale `/sdcard/window_dump.xml` files on Direct ADB. ([#32](https://github.com/lusor-ai/phone-cli/pull/32) by [@FUNGI432](https://github.com/FUNGI432))
- **Android text input safety and reliability.** Refused horizontal tab (`\t`) upfront on Android before tap, clear, or type while preserving Apple routes (Reported by [@juanjosezap](https://github.com/juanjosezap), fixes [#33](https://github.com/lusor-ai/phone-cli/issues/33)); hardened plain-ADB long ASCII typing with clipboard paste and paced 12-character chunks (Reported by [@Anas-Saifi](https://github.com/Anas-Saifi), fixes [#28](https://github.com/lusor-ai/phone-cli/issues/28)); added Direct ADB shell and Binder error checks, `%s` splitting, and SDK-aware clipboard paste with strict non-ASCII refusal (Reported by [@juanjosezap](https://github.com/juanjosezap), fixes [#34](https://github.com/lusor-ai/phone-cli/issues/34) and [#35](https://github.com/lusor-ai/phone-cli/issues/35)); and added Android Helper DEX per-request timeout scaling, 200 UTF-16 unit plain-text chunking, and bounded automatic helper restart (Reported by [@juanjosezap](https://github.com/juanjosezap), fixes [#36](https://github.com/lusor-ai/phone-cli/issues/36)).
- **Direct Wireless ADB ephemeral TLS 1.3 certificates and Linux USB recovery.** Accepted Android `adbd`'s rotating ephemeral TLS 1.3 server certificates on paired Wireless Debugging hosts while preserving mandatory `STLS`, mutual `~/.android/adbkey` auth, fail-closed unconfigured upgrades, and explicit `PHONE_CLI_ADB_TLS_PIN_SHA256` pinning (Reported by [@natasha-tullos](https://github.com/natasha-tullos), fixes [#37](https://github.com/lusor-ai/phone-cli/issues/37)); and added Linux Direct ADB USB `clear_halt` retry plus non-intrusive `phone devices --json` passive readiness probing (Reported by [@tamatar-23](https://github.com/tamatar-23), fixes [#30](https://github.com/lusor-ai/phone-cli/issues/30)).
- **`phone doctor android` Direct ADB key permissions check and `phone daemon status` exit code.** Surfaced owner-only `~/.android` (`0700`) and `~/.android/adbkey` (`0600`) permission warnings labeled for built-in Direct ADB and Wireless Debugging pairing even when system `adb` is installed (Reported by [@natasha-tullos](https://github.com/natasha-tullos), fixes [#38](https://github.com/lusor-ai/phone-cli/issues/38)); and returned exit code `1` from `phone daemon status` when stopped while preserving structured JSON `"ok": true, "running": false` (Reported by [@tamatar-23](https://github.com/tamatar-23), fixes [#31](https://github.com/lusor-ai/phone-cli/issues/31)).
- **Inline README hero banner and Linux CI stability.** Restored the inline hero image in `README.md` and `README.ko.md` and serialized stub-ADB unit tests to eliminate Linux `ETXTBSY` flakes.

## 0.7.2 (2026-12-30)

### Added

- **Device leases (`phone claim` and `phone release`) and agent-silent output.** Added top-level `phone claim` and `phone release` TTL lease commands (preserving explicit `--device` requirement for `--force`), agent-silent stderr and update-notice gating for non-TTY, CI, JSON, piped, and MCP runs, and one-paste setup prompts plus inline `AGENTS.md` snippets.

### Fixed

- **Daemon cross-command snapshot verification and bundled Android Helper DEX.** Rechecked warm in-memory snapshots against the live screen before dispatching refs or declarative selectors across separate CLI commands, ignored transient Android system-bar chrome flicker in continuity checks, and bundled the MIT Android Helper DEX (`android-engine/classes.dex`) in release tarballs with exclusive staging in `bin/phone.js` and `install.sh`. ([#14](https://github.com/lusor-ai/phone-cli/pull/14) by [@juanjosezap](https://github.com/juanjosezap), fixes [#12](https://github.com/lusor-ai/phone-cli/issues/12))
- **Android long-text chunking.** Split `adb` and Direct ADB `input text` calls into 50-character chunks so Android `InputDispatcher` does not drop trailing characters past ~500 characters. ([#15](https://github.com/lusor-ai/phone-cli/pull/15) by [@juanjosezap](https://github.com/juanjosezap), fixes [#13](https://github.com/lusor-ai/phone-cli/issues/13))
- **Direct ADB `-d <serial>` targeting.** Unified explicit Android serial checks so Direct ADB USB phones in `detected` state work with `-d <serial>` without requiring `--platform android`. ([#18](https://github.com/lusor-ai/phone-cli/pull/18) by [@juanjosezap](https://github.com/juanjosezap), fixes [#17](https://github.com/lusor-ai/phone-cli/issues/17))
- **Rotated and non-default Android display sizing for scroll and swipe.** Queried the current display size (`dumpsys window displays` `cur=` with `wm size` fallback, plus Helper DEX `display`) when no snapshot is active so consecutive scrolls and swipes in landscape or non-1080x2400 screens stay in bounds across CLI, daemon, and `phone live`. ([#19](https://github.com/lusor-ai/phone-cli/pull/19) by [@SakifAzwad](https://github.com/SakifAzwad), fixes [#16](https://github.com/lusor-ai/phone-cli/issues/16))
- **Foldable dual-display iPhone (`iPhone Duo` / `iPhone19,4`) unfolded support.** Prioritized the active unfolded display geometry and screenshot dimensions when dual-display iPhones unfold. (Reported by [@vladimirstibr](https://github.com/vladimirstibr), fixes [#11](https://github.com/lusor-ai/phone-cli/issues/11))

## 0.7.1 (2026-12-29)

### Added

- **Dedicated `phone no-thanks` command.** Added `phone no-thanks [--direct]` to uninstall Claude (`com.anthropic.claude`) from the selected local iPhone or Android device and verify removal. The default visible on-screen flow uses Android Settings App Info (`Uninstall` -> `OK`) or iOS SpringBoard Home Screen hold (`Remove App` -> `Delete App` -> `Delete`) across 25+ languages and multi-page SpringBoard layouts, while refusing unsafe or ambiguous states (such as multiple apps labeled `Claude` or missing exact bundle identity) instead of silently falling back. Pass `--direct` (alias `--confirm`) to confirm direct OS uninstall (`adb uninstall` / iOS `installation_proxy` / `simctl uninstall`). Rejects positional app arguments, `--cloud`, and `--platform macos`.

## 0.7.0 (2026-12-29)

### Added

- **Authenticated zero-Xcode iOS 27+ RemotePairing over Wi-Fi and Tailscale.** Added `phone devices pair-remote`, `phone devices unpair-remote`, `--ios-host <host[:port]>`, and `PHONE_CLI_IOS_HOST` for direct CoreDevice RemotePairing over Wi-Fi or Tailscale without `usbmuxd` or Bonjour, storing `0600` credentials in `~/.phone-cli/ios-remote-pairings/` and verifying peer Ed25519 identity on reconnect. ([#5](https://github.com/lusor-ai/phone-cli/issues/5) by [@papirosa3214](https://github.com/papirosa3214))
- **Persistent warm local daemon and resident Android Helper DEX.** Added `phone daemon start|stop|status` (`--daemon`, `--daemon-sock`, `--idle-secs`) to keep device sessions warm over an owner-only Unix socket (or loopback TCP with a 256-bit bearer token on Windows), plus an optional MIT resident Android Helper DEX (`PHONE_CLI_ANDROID_DEX`) over `--stdio` pipes for faster Android reads and actions.
- **Serverless zero-daemon Direct ADB and embedded Linux `usbmuxd`.** Added pure-Rust Direct ADB (`--direct-adb` / `PHONE_CLI_DIRECT_ADB=1`) over USB (`nusb`) and Wireless ADB TLS 1.3 (`STLS`), `phone android pair` for TLS 1.3 + Ed25519 SPAKE2 Wireless Debugging pairing, and embedded Linux `usbmuxd` (`--embedded-usbmuxd` / `PHONE_CLI_EMBEDDED_USBMUXD=1`, auto-enabled on Linux when `/var/run/usbmuxd` is absent).
- **Streamable HTTP MCP and per-device TTL leases.** Added loopback-only Streamable HTTP MCP (`phone mcp --http [127.0.0.1:8788]`, optional `--bearer-token-env`) with `Mcp-Session-Id` session isolation and DNS-rebinding guards, `phone mcp add` (`phone add-mcp`) config snippet generation, and `phone lease acquire|renew|release|status` (`--lease`, `--wait-secs`) with fencing tokens and dead-PID reaping.
- **Opt-in zero-key local hybrid vision and Set-of-Mark overlays.** Added `phone setup vision` (`phone vision <setup|status>`) to install `SHA-256`-verified `Apache-2.0` and `MIT` ONNX models, plus `--read <tree|hybrid>` and `--som` / `--som-out` on `phone snapshot` and `phone read` combining native accessibility trees with macOS Apple Vision, optional ONNX Runtime, local `tesseract`, and a built-in contrast UI-box detector.
- **Tier 3 native macOS desktop control (`--platform macos`).** Added local-only macOS desktop inspection and control via `--platform macos` (aliases `mac`, `desktop`, or `-d macos`) using Apple's `AXUIElement`, `CGEvent`, and `/usr/sbin/screencapture` APIs with generational `{ ref, seq }` refs, `--som` overlays, and modifier key chords, requiring Bearer authentication over Streamable HTTP MCP.
- **Out-of-process Linux `x86sim` Apple Simulator driver.** Added auto-discovery of user-installed `x86sim` simulators across iOS, iPadOS, tvOS, watchOS, and visionOS on `x86_64` Linux via `X86SIM_BIN`, `--x86sim-bin`, loopback `--x86sim-url`, or `--x86sim-sock` with zero GPL code linked or bundled.
- **Pi package discovery manifest.** Added the `pi-package` npm keyword and `pi` skills manifest in `package.json` for direct `pi.dev/packages` indexing.

### Changed

- **Apple Simulator multi-device classification.** Preserved `xcrun simctl` `deviceTypeIdentifier` so renamed iPhone, iPad, Apple TV, Apple Watch, and Vision Pro Simulators keep accurate `formFactor` and `deviceOs` metadata in `phone devices`.
- **Cloud app launch by friendly name.** Resolved friendly app names (such as `settings`) in `phone --cloud open`.
- **IDE MCP configs and community files.** Updated IDE MCP snippets, added Gemini CLI support, and added `CHANGELOG.md`, `CONTRIBUTORS.md`, `AGENTS.md`, `CLAUDE.md`, and DCO/AI contributor templates.

### Fixed

- **Android open dropdown popup capture.** Captured open Android dropdown popup windows in UI accessibility snapshots so agents can read and tap menu items. ([#10](https://github.com/lusor-ai/phone-cli/pull/10) by [@juanjosezap](https://github.com/juanjosezap))
- **Android permission-prompt typing guard.** Refused bare untargeted Android `phone type` commands when a system permission dialog is in front instead of dropping text silently. (Reported by [@juanjosezap](https://github.com/juanjosezap))
- **Untargeted `phone type` focus warning.** Warned from the cached snapshot when bare `phone type` runs with no focused input field. ([#4](https://github.com/lusor-ai/phone-cli/issues/4) by [@Moinvyrn](https://github.com/Moinvyrn))
- **WebDriverAgent URL opening.** Tried `POST /inputs/open_url` before `/url` when opening URLs on WebDriverAgent to avoid HTTP 403 rejections. [#9](https://github.com/lusor-ai/phone-cli/issues/9) (Reported by [@rohitsux](https://github.com/rohitsux))
- **WebDriverAgent screenshot fallback.** Tried `/vision/screenshot` before falling back to `/screenshot` on WebDriverAgent connections. ([#6](https://github.com/lusor-ai/phone-cli/pull/6) by [@rohitsux](https://github.com/rohitsux))
- **Clippy cleanliness in `watch.rs`.** Removed a redundant `into_iter()` call in `watch.rs`. ([#7](https://github.com/lusor-ai/phone-cli/pull/7) by [@rohitsux](https://github.com/rohitsux))
- **Android shell diagnostics.** Preserved full `adb` exception details in Android shell error output.

## 0.6.1 (2026-12-28)

### Fixed

- **iOS Home Screen cross-turn `stale_ref` continuity.** Allowed cross-turn snapshot ref taps (`phone tap eN`) on screens where iOS reports no foreground app bundle ID (such as the iPhone Home Screen) while keeping structural continuity checks intact.
- **Unrelated sibling `value` ticks.** Ignored unrelated sibling `value` updates (such as the Clock icon ticking forward) when verifying cross-turn ref continuity, while still rejecting target `value` changes, app transitions, and layout drift with `stale_ref`.

## 0.6.0 (2026-12-27)

### Added

- **Live View overlays and stop control (`phone live`).** Rendered browser-only animated tap rings, directional swipe trails, and a top action banner for both browser and local CLI or MCP actions while keeping device screenshots clean, and added a one-click Stop button (`POST /stop`).
- **Multi-agent skill auto-detection (`phone skill install`).** Running `phone skill install` with no flags detects installed local agent roots (`.claude`, `.codex`, `.cursor`, `.gemini`, `.openclaw`, `.hermes`, `.pi/agent` or `.pi`, and `.agents`) and installs all four bundled skill files together, plus `--agent gemini` and `--dir`.
- **Android TV, Fire TV, and Wear OS over `adb`.** Added automatic `formFactor` and `deviceOs` detection in `phone devices` and `phone doctor`, TV D-pad and media keys plus Wear OS crown and stem keys in `phone press`, and `[focused]` state badges in snapshots.
- **Local `vphone-cli` 3.x virtual Apple device driver.** Auto-discovered running `vphone-cli` 3.x VMs from `~/.vphone/machines/*/vphone.sock` on Apple Silicon Macs with Full SIP enabled and zero Xcode, with explicit `--vphone-sock <path>` and loopback `--vphone-url http://127.0.0.1:<port>` overrides.
- **Korean README, 1-click MCP installs, and Claude Code plugin marketplace.** Added `README.ko.md`, 9-language docs links, 1-click Cursor and VS Code MCP deep links, `claude mcp add` and `codex mcp add` commands, and `.claude-plugin/marketplace.json`.

### Changed

- **Native iOS 27+ transport and file locking.** Upgraded `idevice` to `0.1.69` for native iOS 27+ CoreDevice support and secured device aliases, WDA state, and Live View event logs with OS `File::try_lock()` locks.

### Fixed

- **Live View badge and action label redaction.** Redacted nested URLs in Live View action labels and fixed `READ-ONLY` badge visibility.

## 0.5.0 (2026-12-26)

### Added

- **Mac Xcode WebDriverAgent auto-setup (`phone wda`).** Added `phone wda setup|start|stop|status` for pre-iOS 27 iPhones (such as iOS 26) and booted iOS Simulators, using a pure-Rust in-process `usbmuxd` forwarder with no `iproxy` dependency.
- **Real device display names and aliases (`phone devices rename`).** Showed real display names and OS versions in `phone devices`, added custom aliases stored in `~/.phone-cli/devices.json` (`0700`/`0600`), and supported `-d <id-or-alias-or-name>` resolution across commands.
- **Automatic iOS Wi-Fi lockdown enablement (`phone devices wifi`).** Enabled Wi-Fi lockdown on paired USB iPhones from the CLI without opening Finder so devices stay reachable over Wi-Fi after unplugging USB.
- **Combined snapshot and screenshot capture.** Added `phone snapshot --screenshot [path] [--base64]` and `phone read --screenshot [path] [--base64]` with atomic no-clobber default paths, plus inline `image` blocks in MCP `phone_snapshot` and `phone_read` when `screenshot: true`.

### Changed

- **Smart ready-device selection.** Bare local commands auto-select the sole ready phone when an unsupported pre-iOS 27 device without WDA is also connected.
- **Distribution manifests and bundled skills.** Updated `README.md`, `Formula/phone-cli.rb`, `server.json`, `install.sh`, `bin/phone.js`, and bundled agent skills (`SKILL.md`, `install.md`) for all 20 flat commands.

## 0.4.0 (2026-12-26)

### Added

- **Mobile browser and WebView inspection (`phone browser`, `phone cdp`).** Added `phone browser` and `phone browser call` with a local iOS 27+ WebKit WebSocket bridge, optional `--cdp-compat`, and Android Chrome or WebView CDP inspection.
- **Markdown screen output (`phone read`).** Added `phone read` and `--format <compact|markdown|json>` for clean Markdown output alongside compact text and strict JSON.
- **Zero-LLM-key app maps and walking (`phone map`, `phone walk`).** Added `phone map` (`show`, `route`, `validate`, `sanitize`, `record`), `phone walk`, starter sanitized `app_maps/`, and inline MCP map tools (`phone_map_show`, `phone_map_route`, `phone_map_validate`).
- **Local browser Live View (`phone live`).** Added loopback browser Live View over iOS 27+ and Android with interactive `e0..eN` overlays, `--read-only`, and copyable `phone` commands.
- **Session recording (`phone record`).** Added local timestamped `steps.json`, PNG keyframes, optional MP4 video and audio, `--sanitize` redaction, and replay scripts.
- **Local video watch and OCR (`phone watch`).** Added local loop and scene-change detection with pluggable offline Tesseract OCR, offline Whisper transcription, and opt-in BYOK vision OCR.
- **Standalone documentation source (`docs/`).** Added Mintlify docs source, contributor templates, and 19-command / 16-MCP-tool parity across `README.md` and embedded `SKILL.md`.

## 0.1.1 (2026-12-26)

### Added

- **MCP Registry and directory manifests.** Added `server.json` (`io.github.lusor-ai/phone-cli`), `glama.json`, `smithery.yaml`, and `"mcpName"` in `package.json`.
- **IDE and agent integration snippets (`integrations/`).** Added setup snippets for Claude Code, Cursor, VS Code, Windsurf, Zed, Cline, Roo Code, OpenClaw, Hermes, and Pi.
- **Third-party notices (`NOTICE`).** Added bundled third-party license attribution.

### Fixed

- **Bundled skill installation (`phone skill install`).** Embedded and installed all four agent skill files (`SKILL.md`, `onboarding.md`, `install.md`, and `setup-prompt.md`) together and prevented self-copy truncation when source and destination match.
- **Clickable Android `TextView` elements.** Kept clickable Android `TextView` controls in `phone snapshot -i` interactive output.
- **iOS 27 `front_app` runtime context.** Entered the Tokio runtime before invoking iOS 27 native `front_app` queries.
- **Android URL opening and session permissions.** Validated and shell-quoted Android `adb` URL opens and hardened local session directory permissions to `0700`.

## 0.1.0 (2026-12-25)

### Added

- **Unified single-binary CLI for iPhone, Android, and optional `--cloud`.** Shipped native zero-Xcode iOS 27+ accessibility tree, HID touch and keyboard input, and Safari WebInspector CDP alongside `--wda-url` fallback for older iOS and Simulators, Android `adb` (`uiautomator` tree, Unicode typing, Chrome CDP), and optional Lusor Cloud (`--cloud`) support.
- **Generational snapshot refs (`seq` + `e0..eN`).** Added `phone snapshot` (`-i` for interactive elements) with per-device session persistence in `~/.phone-cli/sessions/` and `--seq` stale-ref guards across turns.
- **Built-in stdio MCP server (`phone mcp`).** Exposed 11 `phone_*` tools with session reuse across calls for Claude Code, Codex, Cursor, OpenClaw, Hermes, and Pi.
- **Built-in agent skill installer (`phone skill install`).** Installed `SKILL.md`, `onboarding.md`, `install.md`, and `setup-prompt.md` for local coding agents.
