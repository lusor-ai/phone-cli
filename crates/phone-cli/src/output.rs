//! Compact text and structured JSON output helpers plus base64 utilities.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Write as _};

use lusor_drivers::interact::{
    compute_occluders, is_ios_element_class, InteractElement, SnapshotScreen, StaleRefError,
};
use lusor_format::trim_js_whitespace;
use serde::Serialize;
use serde_json::{json, Value};

/// Process exit code for success.
pub const EXIT_OK: u8 = 0;
/// Process exit code for runtime, driver, or check failures.
pub const EXIT_RUNTIME: u8 = 1;
/// Process exit code for invalid CLI arguments or bad requests.
pub const EXIT_BAD_REQUEST: u8 = 2;

/// Structured CLI error surfaced as compact text or `{ ok: false, code, error, screen? }`.
#[derive(Debug, Clone)]
pub struct CliError {
    /// Exit code returned to the OS (`EXIT_BAD_REQUEST` or `EXIT_RUNTIME`).
    pub exit_code: u8,
    /// Stable machine-readable error code (`bad_request`, `stale_ref`, `unauthorized`, ...).
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// Optional fresh snapshot carried by `stale_ref`.
    pub screen: Option<Box<SnapshotScreen>>,
    /// Optional actionable hint.
    pub hint: Option<String>,
}

impl CliError {
    /// Constructs an invalid-argument error (exit code 2).
    #[must_use]
    pub fn bad_request(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            exit_code: EXIT_BAD_REQUEST,
            code: code.into(),
            message: message.into(),
            screen: None,
            hint: None,
        }
    }

    /// Constructs a runtime or driver error (exit code 1).
    #[must_use]
    pub fn runtime(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            exit_code: EXIT_RUNTIME,
            code: code.into(),
            message: message.into(),
            screen: None,
            hint: None,
        }
    }

    /// Constructs a `stale_ref` error carrying a fresh snapshot when available.
    #[must_use]
    pub fn from_stale_ref(err: StaleRefError) -> Self {
        Self {
            exit_code: EXIT_RUNTIME,
            code: "stale_ref".to_string(),
            message: err.reason,
            screen: err.screen.map(Box::new),
            hint: Some("reselect a ref from the fresh snapshot and retry".to_string()),
        }
    }

    /// Attaches an optional remediation hint.
    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Serializes the error into the canonical `--json` error envelope.
    #[must_use]
    pub fn to_json_value(&self) -> Value {
        let mut obj = serde_json::Map::new();
        obj.insert("ok".to_string(), json!(false));
        obj.insert("code".to_string(), json!(self.code));
        obj.insert("error".to_string(), json!(self.message));
        if let Some(hint) = &self.hint {
            obj.insert("hint".to_string(), json!(hint));
        }
        if let Some(screen) = &self.screen {
            obj.insert("screen".to_string(), snapshot_to_json(screen, false));
        }
        Value::Object(obj)
    }

    /// Formats the error as compact plain text.
    #[must_use]
    pub fn to_compact_text(&self) -> String {
        let mut out = format!("error [{}]: {}", self.code, self.message);
        if let Some(hint) = &self.hint {
            let _ = write!(out, "\nhint: {hint}");
        }
        if let Some(screen) = &self.screen {
            out.push('\n');
            out.push_str(&format_snapshot_compact(screen, false));
        }
        out
    }
}

/// Command execution payload rendered as compact text, Markdown, or JSON.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    /// Text representation (compact or Markdown).
    pub text: String,
    /// Structured JSON fields merged with `"ok": true`.
    pub json: Value,
    /// Process exit code (defaults to [`EXIT_OK`]).
    pub exit_code: u8,
    /// Suppresses final emission when the command already flushed output (e.g. long-lived bridge).
    pub(crate) emitted: bool,
}

impl CommandOutput {
    /// Creates a successful [`CommandOutput`] with exit code `0`.
    #[must_use]
    pub fn ok(text: impl Into<String>, json: Value) -> Self {
        Self {
            text: text.into(),
            json,
            exit_code: EXIT_OK,
            emitted: false,
        }
    }

    /// Overrides the exit code while keeping structured output.
    #[must_use]
    pub const fn with_exit_code(mut self, exit_code: u8) -> Self {
        self.exit_code = exit_code;
        self
    }

    /// Marks this output as already written and flushed to stdout.
    #[must_use]
    pub const fn mark_emitted(mut self) -> Self {
        self.emitted = true;
        self
    }

    /// Renders the final `--json` payload with `"ok": true` (or `false` when `exit_code != 0`).
    #[must_use]
    pub fn to_json_envelope(&self) -> Value {
        let ok = self.exit_code == EXIT_OK;
        match &self.json {
            Value::Object(map) => {
                let mut merged = serde_json::Map::with_capacity(map.len() + 1);
                if !map.contains_key("ok") {
                    merged.insert("ok".to_string(), json!(ok));
                }
                for (k, v) in map {
                    merged.insert(k.clone(), v.clone());
                }
                Value::Object(merged)
            }
            other => json!({ "ok": ok, "data": other }),
        }
    }
}

/// Writes plain text to stdout, appending a trailing newline when absent, and flushes.
#[must_use]
pub fn write_stdout_line(text: &str) -> u8 {
    let mut stdout = io::stdout().lock();
    let res = if text.is_empty() {
        Ok(())
    } else if text.ends_with('\n') {
        stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush())
    } else {
        writeln!(stdout, "{text}").and_then(|()| stdout.flush())
    };
    if res.is_err() {
        EXIT_RUNTIME
    } else {
        EXIT_OK
    }
}

/// Writes plain text to stderr, appending a trailing newline when absent.
pub fn write_stderr_line(text: &str) {
    let mut stderr = io::stderr().lock();
    if text.ends_with('\n') {
        let _ = stderr.write_all(text.as_bytes());
    } else {
        let _ = writeln!(stderr, "{text}");
    }
}

/// Writes a serializable value as pretty JSON to stdout.
#[must_use]
pub fn write_json_stdout<T: Serialize>(value: &T, exit_code: u8) -> u8 {
    match serde_json::to_string_pretty(value) {
        Ok(encoded) => {
            if write_stdout_line(&encoded) == EXIT_OK {
                exit_code
            } else {
                EXIT_RUNTIME
            }
        }
        Err(err) => {
            write_stderr_line(&format!("error [serialize_error]: {err}"));
            EXIT_RUNTIME
        }
    }
}

/// Environment and terminal signals evaluated by [`should_emit_interactive_notice_with`]
/// to keep optional update banners and interactive stderr notices silent for coding agents,
/// piped subprocesses, CI runs, JSON mode, and MCP sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct InteractiveNoticeContext {
    /// Whether stdout is attached to an interactive terminal.
    pub stdout_is_terminal: bool,
    /// Whether stderr is attached to an interactive terminal.
    pub stderr_is_terminal: bool,
    /// Whether JSON output (`--json` or `--format json`) was requested.
    pub json_mode: bool,
    /// Whether the command is running in MCP server mode (`phone mcp`).
    pub mcp_mode: bool,
}

const INTERACTIVE_NOTICE_DISABLE_ENV_VARS: [&str; 3] =
    ["CI", "NO_UPDATE_NOTIFIER", "PHONE_CLI_NO_UPDATE_NOTIFIER"];

fn env_flag_truthy(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && !trimmed.eq_ignore_ascii_case("0")
        && !trimmed.eq_ignore_ascii_case("false")
}

/// Returns `true` when raw CLI arguments request JSON output (`--json`, `--format json`,
/// or `--format=json`) before any `--` argument separator.
#[must_use]
pub fn args_request_json(args: &[String]) -> bool {
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if arg == "--json" || arg.eq_ignore_ascii_case("--format=json") {
            return true;
        }
        if arg == "--format"
            && args
                .get(i + 1)
                .is_some_and(|v| v.eq_ignore_ascii_case("json"))
        {
            return true;
        }
        i += 1;
    }
    false
}

/// Returns `true` when raw CLI arguments invoke `phone mcp` (skipping global flag values)
/// before any `--` argument separator.
#[must_use]
pub fn args_request_mcp(args: &[String]) -> bool {
    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            break;
        }
        if matches!(
            arg,
            "-d" | "--device"
                | "--platform"
                | "--ios-host"
                | "--wda-url"
                | "--vphone-sock"
                | "--vphone-url"
                | "--x86sim-bin"
                | "--x86sim-url"
                | "--x86sim-sock"
                | "--daemon-sock"
                | "--session"
                | "--id"
                | "--lease"
                | "--wait-secs"
                | "--format"
        ) {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return arg.eq_ignore_ascii_case("mcp");
    }
    false
}

/// Pure, deterministic predicate deciding whether optional CLI update banners or
/// interactive notices may be emitted to stderr.
///
/// Returns `true` only when both stdout and stderr are terminals, neither JSON nor MCP
/// mode is active, and none of `CI`, `NO_UPDATE_NOTIFIER`, or
/// `PHONE_CLI_NO_UPDATE_NOTIFIER` is set to a truthy value.
#[must_use]
pub fn should_emit_interactive_notice_with<F>(ctx: InteractiveNoticeContext, mut get_env: F) -> bool
where
    F: FnMut(&str) -> Option<String>,
{
    if !ctx.stdout_is_terminal || !ctx.stderr_is_terminal || ctx.json_mode || ctx.mcp_mode {
        return false;
    }
    for key in INTERACTIVE_NOTICE_DISABLE_ENV_VARS {
        if get_env(key).as_deref().is_some_and(env_flag_truthy) {
            return false;
        }
    }
    true
}

/// Returns `true` only when the current process is an interactive human terminal where
/// optional update banners or Ctrl-C hints are safe to emit on stderr.
///
/// Always returns `false` when stdout or stderr is non-TTY/piped, in JSON mode, in MCP
/// mode, or when `CI`, `NO_UPDATE_NOTIFIER`, or `PHONE_CLI_NO_UPDATE_NOTIFIER` is set.
#[must_use]
pub fn should_emit_interactive_notice(json_mode: bool, mcp_mode: bool) -> bool {
    let ctx = InteractiveNoticeContext {
        stdout_is_terminal: io::stdout().is_terminal(),
        stderr_is_terminal: io::stderr().is_terminal(),
        json_mode,
        mcp_mode,
    };
    should_emit_interactive_notice_with(ctx, |k| std::env::var(k).ok())
}

/// Evaluates [`should_emit_interactive_notice`] directly from raw CLI arguments (checking
/// `--json`, `--format json`, and `mcp`) plus terminal and environment checks.
#[must_use]
pub fn should_emit_interactive_notice_for_args(args: &[String]) -> bool {
    should_emit_interactive_notice(args_request_json(args), args_request_mcp(args))
}

/// Emits an optional interactive notice to stderr only when
/// [`should_emit_interactive_notice`] returns `true`.
pub fn emit_interactive_notice(text: &str, json_mode: bool, mcp_mode: bool) {
    if should_emit_interactive_notice(json_mode, mcp_mode) {
        write_stderr_line(text);
    }
}

/// Emits a [`CommandOutput`] in either text or `--json` mode.
#[must_use]
pub fn emit_output(output: &CommandOutput, json_mode: bool) -> u8 {
    if output.emitted {
        return output.exit_code;
    }
    if json_mode {
        write_json_stdout(&output.to_json_envelope(), output.exit_code)
    } else if output.exit_code == EXIT_OK {
        write_stdout_line(&output.text)
    } else {
        let _ = write_stdout_line(&output.text);
        output.exit_code
    }
}

/// Emits a [`CliError`] in either compact text (to stderr) or `--json` (to stdout).
#[must_use]
pub fn emit_error(err: &CliError, json_mode: bool) -> u8 {
    if json_mode {
        write_json_stdout(&err.to_json_value(), err.exit_code)
    } else {
        write_stderr_line(&err.to_compact_text());
        err.exit_code
    }
}

fn has_button_resource_id(id: &str) -> bool {
    let bytes = id.trim().as_bytes();
    let Some((&sep, word)) = bytes
        .len()
        .checked_sub(7)
        .and_then(|start| bytes[start..].split_first())
    else {
        return false;
    };
    matches!(sep, b'.' | b'_' | b'-' | b'/') && word.eq_ignore_ascii_case(b"button")
}

/// Returns `true` for the iOS Google Maps search entry that is reported as `StaticText` (#172).
/// A real-device dump exposes this node with accessibility identifier
/// `SearchHeaderSearchTxtView`. That identifier does not depend on the displayed language,
/// unlike the English label and prompt.
fn is_ios_static_text_search_entry(el: &InteractElement) -> bool {
    let class = el.class.trim();
    if !(class.eq_ignore_ascii_case("StaticText")
        || class.eq_ignore_ascii_case("XCUIElementTypeStaticText"))
    {
        return false;
    }
    el.id
        .as_deref()
        .map(str::trim)
        .is_some_and(|id| id == "SearchHeaderSearchTxtView")
}

/// Returns `true` when an element is likely interactive based on its class, resource ID, and state alone.
#[must_use]
pub fn is_element_interactive(el: &InteractElement) -> bool {
    if el.disabled != Some(true)
        && (el.clickable
            || el.id.as_deref().is_some_and(has_button_resource_id)
            || is_ios_static_text_search_entry(el))
    {
        return true;
    }
    let lower = el.class.to_ascii_lowercase();
    if lower.contains("button")
        || lower.contains("edittext")
        || lower.contains("textfield")
        || lower.contains("textarea")
        || lower.contains("combobox")
        || lower.contains("securetextfield")
        || lower.contains("searchfield")
        || lower.contains("textinput")
        || lower.contains("autocompletetextview")
        || lower.contains("checkedtextview")
        || lower.contains("xcuielementtypetextview")
        || lower == "uitextview"
        || lower.contains("switch")
        || lower.contains("checkbox")
        || lower.contains("radiobutton")
        || lower.contains("toggle")
        || lower.contains("slider")
        || lower.contains("seekbar")
        || lower.contains("picker")
        || lower.contains("spinner")
        || lower.contains("link")
        || lower.contains("tab")
        || lower.contains("menuitem")
        || lower.contains("menubaritem")
        || lower.contains("disclosuretriangle")
        || lower.contains("incrementor")
        || lower.contains("segmentedcontrol")
        || lower.contains("colorwell")
        || lower.contains("cell")
    {
        return true;
    }
    el.checked == Some(true)
        || el.selected == Some(true)
        || el.focused == Some(true)
        || el.password == Some(true)
        || el.range.is_some()
}

fn has_non_empty_text_or_desc(el: &InteractElement) -> bool {
    el.text
        .as_deref()
        .is_some_and(|s| !trim_js_whitespace(s).is_empty())
        || el
            .desc
            .as_deref()
            .is_some_and(|s| !trim_js_whitespace(s).is_empty())
}

/// Returns `true` for unlabeled, non-clickable Material3 bottom-navigation internal wrappers
/// (for example `:id/navigation_bar_item_content_container`) to which Android propagates
/// `selected=true` from the active tab item.
fn is_material3_nav_wrapper(el: &InteractElement) -> bool {
    !el.clickable
        && el.selected == Some(true)
        && !has_non_empty_text_or_desc(el)
        && el
            .id
            .as_deref()
            .is_some_and(|id| id.contains(":id/navigation_bar_item_"))
}

fn frame_contains(outer: [i32; 4], inner: [i32; 4], tol: i32) -> bool {
    let [ox, oy, ow, oh] = outer;
    let [ix, iy, iw, ih] = inner;
    if ow <= 0 || oh <= 0 || iw <= 0 || ih <= 0 {
        return false;
    }
    let ox2 = ox.saturating_add(ow);
    let oy2 = oy.saturating_add(oh);
    let ix2 = ix.saturating_add(iw);
    let iy2 = iy.saturating_add(ih);
    ix >= ox.saturating_sub(tol)
        && iy >= oy.saturating_sub(tol)
        && ix2 <= ox2.saturating_add(tol)
        && iy2 <= oy2.saturating_add(tol)
}

/// When an unlabeled `selected=true` container (such as a Material `TabLayout` active tab) wraps
/// exactly one labeled non-clickable `TextView` descendant, returns that label for display only.
fn recover_selected_tab_label(elements: &[InteractElement], idx: usize) -> Option<&str> {
    let parent = elements.get(idx)?;
    if parent.selected != Some(true) || has_non_empty_text_or_desc(parent) {
        return None;
    }
    let mut found: Option<&str> = None;
    for child in elements.get(idx + 1..)? {
        if !frame_contains(parent.frame, child.frame, 4) {
            break;
        }
        if child.clickable || !child.class.ends_with("TextView") {
            continue;
        }
        let Some(text) = child
            .text
            .as_deref()
            .map(trim_js_whitespace)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if found.is_some() {
            return None;
        }
        found = Some(text);
    }
    found
}

/// The XML parser puts a verified wrapper name on the control's own
/// formatted line. Use it for display only, never for selector matching.
pub(crate) fn display_elements(
    screen: &SnapshotScreen,
    interactive: bool,
) -> impl Iterator<Item = std::borrow::Cow<'_, InteractElement>> {
    use std::borrow::Cow;
    let mut lines = screen
        .formatted
        .as_deref()
        .filter(|_| interactive && parse_formatted_interactivity(screen).is_some())
        .unwrap_or_default()
        .lines()
        .peekable();
    if lines
        .peek()
        .is_some_and(|line| line.starts_with("Text escapes: "))
    {
        lines.next();
    }
    screen
        .elements
        .iter()
        .enumerate()
        .map(move |(idx, element)| {
            let line = lines.next().unwrap_or_default().trim_start();
            if element.text.is_none()
                && element.desc.is_none()
                && line.starts_with('[')
                && element.class.starts_with("android.")
            {
                // Default format places a JSON string after the tag, before state and bounds.
                if let Some((_, quoted)) =
                    line.split_once(" /> ").filter(|(_, s)| s.starts_with('"'))
                {
                    if let Some(Ok(name)) = serde_json::Deserializer::from_str(quoted)
                        .into_iter::<String>()
                        .next()
                    {
                        let mut display = element.clone();
                        display.text = Some(name);
                        return Cow::Owned(display);
                    }
                }
            }
            if interactive && !is_material3_nav_wrapper(element) {
                if let Some(tab_label) = recover_selected_tab_label(&screen.elements, idx) {
                    let mut display = element.clone();
                    display.text = Some(tab_label.to_string());
                    return Cow::Owned(display);
                }
            }
            Cow::Borrowed(element)
        })
}

/// Extracts per-element native interactivity flags when `formatted` carries a 1-to-1
/// `lusor-format` default tree for either all elements or the leading AX prefix before appended
/// local-vision targets.
pub(crate) fn parse_formatted_interactivity_for_elements(
    formatted: &str,
    elements: &[InteractElement],
) -> Option<Vec<bool>> {
    let mut lines = formatted.lines();
    let first = lines.next()?;
    let mut node_lines: Vec<&str> = Vec::with_capacity(elements.len());
    if !first.starts_with("Text escapes: ") {
        node_lines.push(first);
    }
    node_lines.extend(lines);
    let trailing_all_vision = node_lines.len() < elements.len()
        && elements[node_lines.len()..]
            .iter()
            .all(crate::vision::is_vision_element);
    if node_lines.len() != elements.len() && !trailing_all_vision {
        return None;
    }

    let mut flags = Vec::with_capacity(node_lines.len());
    for line in node_lines {
        let trimmed = line.trim_start();
        if trimmed.starts_with('<') {
            flags.push(false);
        } else if let Some(rest) = trimmed.strip_prefix('[') {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0
                && rest
                    .get(digits..)
                    .is_some_and(|tail| tail.starts_with("]<"))
            {
                flags.push(true);
            } else {
                return None;
            }
        } else {
            return None;
        }
    }
    Some(flags)
}

/// Extracts per-element native interactivity flags when `screen.formatted` carries a 1-to-1
/// `lusor-format` default tree (where interactive Android nodes carry a `[N]<Class ...` prefix).
pub(crate) fn parse_formatted_interactivity(screen: &SnapshotScreen) -> Option<Vec<bool>> {
    let formatted = screen.formatted.as_deref()?;
    parse_formatted_interactivity_for_elements(formatted, &screen.elements)
}

/// Returns a bitmask marking unselected sibling controls in a contiguous horizontal tab strip
/// (for example custom Android `View` tabs where only the active tab carries `selected=true` and
/// the unselected tabs carry neither `clickable=true` nor `selected=true`).
fn unselected_sibling_tab_flags(elements: &[InteractElement]) -> Vec<bool> {
    const ROW_TOLERANCE_PX: i32 = 2;
    const MAX_TAB_GAP_PX: i32 = 12;

    let mut flags = vec![false; elements.len()];
    for (anchor_idx, anchor) in elements.iter().enumerate() {
        if anchor.selected != Some(true)
            || anchor.disabled == Some(true)
            || !has_non_empty_text_or_desc(anchor)
        {
            continue;
        }
        let [_, ay, aw, ah] = anchor.frame;
        if aw <= 0 || ah <= 0 {
            continue;
        }

        let mut row: Vec<(i32, i32, usize)> = elements
            .iter()
            .enumerate()
            .filter_map(|(idx, el)| {
                if el.disabled == Some(true)
                    || el.class != anchor.class
                    || !has_non_empty_text_or_desc(el)
                {
                    return None;
                }
                let [x, y, w, h] = el.frame;
                if w <= 0 || h <= 0 {
                    return None;
                }
                if (y - ay).abs() <= ROW_TOLERANCE_PX && (h - ah).abs() <= ROW_TOLERANCE_PX {
                    Some((x, x.saturating_add(w), idx))
                } else {
                    None
                }
            })
            .collect();
        if row.len() < 2 {
            continue;
        }
        row.sort_by_key(|&(x, end, _)| (x, end));
        let Some(anchor_pos) = row.iter().position(|&(_, _, idx)| idx == anchor_idx) else {
            continue;
        };

        let mut left_edge = row[anchor_pos].0;
        for &(x, end, idx) in row[..anchor_pos].iter().rev() {
            if left_edge.saturating_sub(end) <= MAX_TAB_GAP_PX {
                flags[idx] = true;
                left_edge = left_edge.min(x);
            } else {
                break;
            }
        }
        let mut right_edge = row[anchor_pos].1;
        for &(x, end, idx) in &row[anchor_pos + 1..] {
            if x.saturating_sub(right_edge) <= MAX_TAB_GAP_PX {
                flags[idx] = true;
                right_edge = right_edge.max(end);
            } else {
                break;
            }
        }
    }
    flags
}

/// Returns a bitmask marking labeled rows of a list that handles the taps itself, as in an Android
/// popup menu: neither the rows nor their `TextView` labels report `clickable=true`, so they would
/// otherwise be filtered out and the menu would show as one unnamed `ListView`. A list with any
/// interactive descendant is left alone.
fn list_menu_item_flags(elements: &[InteractElement]) -> Vec<bool> {
    let mut flags = vec![false; elements.len()];
    for (list_idx, list) in elements.iter().enumerate() {
        if !list.class.ends_with("ListView") {
            continue;
        }
        let first = list_idx + 1;
        let count = elements
            .iter()
            .skip(first)
            .take_while(|child| frame_contains(list.frame, child.frame, 4))
            .count();
        let rows = &elements[first..first + count];
        if rows.iter().any(is_element_interactive) {
            continue;
        }
        for (offset, row) in rows.iter().enumerate() {
            if row.disabled != Some(true) && has_non_empty_text_or_desc(row) {
                flags[first + offset] = true;
            }
        }
    }
    flags
}

/// Elements the interactive view keeps although they do not look interactive on their own.
fn context_interactive_flags(elements: &[InteractElement]) -> Vec<bool> {
    let mut flags = unselected_sibling_tab_flags(elements);
    for (flag, menu_item) in flags.iter_mut().zip(list_menu_item_flags(elements)) {
        *flag |= menu_item;
    }
    flags
}

pub(crate) fn is_snapshot_element_interactive(
    el: &InteractElement,
    idx: usize,
    native_flags: Option<&[bool]>,
) -> bool {
    if is_material3_nav_wrapper(el) {
        return false;
    }
    native_flags
        .and_then(|flags| flags.get(idx).copied())
        .unwrap_or(false)
        || is_element_interactive(el)
}

/// Maps a native widget class name to a short, token-efficient role label.
#[must_use]
pub fn short_role(class: &str) -> &'static str {
    let lower = class.to_ascii_lowercase();
    if lower.contains("securetextfield") || lower.contains("password") {
        "password"
    } else if lower.contains("searchfield") || lower.contains("searchbar") {
        "search"
    } else if lower.contains("edittext")
        || lower.contains("textfield")
        || lower.contains("textarea")
        || lower.contains("combobox")
        || lower.contains("textinput")
        || lower.contains("autocompletetextview")
        || lower.contains("xcuielementtypetextview")
        || lower == "uitextview"
    {
        "input"
    } else if lower.contains("checkbox") {
        "checkbox"
    } else if lower.contains("switch") || lower.contains("toggle") {
        "switch"
    } else if lower.contains("radiobutton") {
        "radio"
    } else if lower.contains("slider") || lower.contains("seekbar") {
        "slider"
    } else if lower.contains("picker") {
        "picker"
    } else if lower.contains("button") || lower.contains("disclosuretriangle") {
        "button"
    } else if lower.contains("menuitem") || lower.contains("menubaritem") {
        "menu"
    } else if lower.contains("link") {
        "link"
    } else if lower.contains("tab") {
        "tab"
    } else if lower.contains("image") || lower.contains("icon") {
        "image"
    } else if lower.contains("statictext") || lower.contains("textview") {
        "text"
    } else if lower.contains("cell") {
        "cell"
    } else {
        "view"
    }
}

fn is_macos_ax_class(class: &str) -> bool {
    class.starts_with("AX") && class.as_bytes().get(2).is_some_and(u8::is_ascii_uppercase)
}

fn is_android_snapshot(screen: &SnapshotScreen) -> bool {
    if screen.elements.iter().any(|el| {
        el.class.starts_with("android.")
            || el.class.starts_with("androidx.")
            || el.class.starts_with("com.android.")
            || el.class.starts_with("com.google.android.")
    }) {
        return true;
    }
    if screen
        .elements
        .iter()
        .any(|el| is_ios_element_class(&el.class) || is_macos_ax_class(&el.class))
    {
        return false;
    }
    screen
        .elements
        .iter()
        .any(|el| el.id.as_deref().is_some_and(|id| id.contains(":id/")))
}

fn is_ios_snapshot(screen: &SnapshotScreen) -> bool {
    !screen
        .elements
        .iter()
        .any(|el| is_macos_ax_class(&el.class))
        && screen
            .elements
            .iter()
            .any(|el| is_ios_element_class(&el.class))
}

fn snapshot_occluders(screen: &SnapshotScreen) -> Vec<Option<usize>> {
    if !is_android_snapshot(screen) && !is_ios_snapshot(screen) {
        return Vec::new();
    }
    let screen_size = screen
        .size
        .map(|s| (f64::from(s.width), f64::from(s.height)));
    compute_occluders(&screen.elements, screen_size)
}

fn resolve_occluder_ref(screen: &SnapshotScreen, occ_idx: usize) -> Cow<'_, str> {
    match screen
        .elements
        .get(occ_idx)
        .and_then(|el| el.r#ref.as_deref())
        .filter(|r| !r.is_empty())
    {
        Some(r) => Cow::Borrowed(r),
        None => Cow::Owned(format!("e{occ_idx}")),
    }
}

fn labels_equivalent(a: &str, b: &str) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let mut words_a = a.split_whitespace();
    let mut words_b = b.split_whitespace();
    loop {
        match (words_a.next(), words_b.next()) {
            (Some(wa), Some(wb)) => {
                if !wa.eq_ignore_ascii_case(wb) && wa.to_lowercase() != wb.to_lowercase() {
                    return false;
                }
            }
            (None, None) => return true,
            _ => return false,
        }
    }
}

fn distinct_compact_desc(el: &InteractElement) -> Option<&str> {
    let text = el
        .text
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty())?;
    let desc = el
        .desc
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty())?;
    (!labels_equivalent(text, desc)).then_some(desc)
}

/// Formats a [`SnapshotScreen`] into compact, token-efficient lines (`[e0] button "Settings"`).
#[must_use]
pub fn format_snapshot_compact(screen: &SnapshotScreen, interactive_only: bool) -> String {
    let mut out = String::new();
    let _ = write!(out, "seq={}", screen.seq);
    if let Some(app) = &screen.app {
        let trimmed = trim_js_whitespace(app);
        if !trimmed.is_empty() {
            let _ = write!(out, " app={trimmed}");
        }
    }
    if let Some(size) = screen.size {
        let _ = write!(out, " screen={}x{}", size.width, size.height);
    }

    let native_flags = interactive_only
        .then(|| parse_formatted_interactivity(screen))
        .flatten();
    let tab_flags = interactive_only.then(|| context_interactive_flags(&screen.elements));
    let occluders = snapshot_occluders(screen);

    let mut shown = 0usize;
    for (idx, element) in display_elements(screen, interactive_only).enumerate() {
        let el = element.as_ref();
        let is_sibling_tab = tab_flags
            .as_deref()
            .and_then(|f| f.get(idx).copied())
            .unwrap_or(false);
        if interactive_only
            && !is_sibling_tab
            && !is_snapshot_element_interactive(el, idx, native_flags.as_deref())
        {
            continue;
        }
        let occluded_by = occluders
            .get(idx)
            .copied()
            .flatten()
            .map(|occ_idx| resolve_occluder_ref(screen, occ_idx));
        append_compact_element(&mut out, el, idx, occluded_by.as_deref());
        shown += 1;
    }

    if shown == 0 {
        out.push_str("\n(no elements)");
    }
    out
}

fn append_compact_element(
    out: &mut String,
    el: &InteractElement,
    idx: usize,
    occluded_by: Option<&str>,
) {
    let ref_tok = el.r#ref.as_deref().unwrap_or("");
    let fallback_ref;
    let ref_label = if ref_tok.is_empty() {
        fallback_ref = format!("e{idx}");
        fallback_ref.as_str()
    } else {
        ref_tok
    };
    let role = short_role(&el.class);
    let label = el.semantic_label();

    out.push('\n');
    let _ = write!(out, "[{ref_label}] {role}");
    if let Some(text) = &label {
        let escaped = escape_inline(text);
        let _ = write!(out, " \"{escaped}\"");
    }
    if let Some(desc) = distinct_compact_desc(el) {
        let escaped = escape_inline(desc);
        let _ = write!(out, " desc=\"{escaped}\"");
    }
    if let Some(hint) = el
        .hint
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty())
    {
        let dup_of_label = label.as_deref().is_some_and(|l| labels_equivalent(l, hint));
        if !dup_of_label {
            let escaped = escape_inline(hint);
            let _ = write!(out, " hint=\"{escaped}\"");
        }
    }
    if let Some(val) = &el.value {
        let trimmed = trim_js_whitespace(val);
        if !trimmed.is_empty() {
            let escaped = escape_inline(trimmed);
            let _ = write!(out, " value=\"{escaped}\"");
        }
    }
    if el.password == Some(true) && role != "password" {
        out.push_str(" password");
    }
    if el.checked == Some(true) {
        out.push_str(" checked");
    }
    if el.selected == Some(true) {
        out.push_str(" selected");
    }
    if el.disabled == Some(true) {
        out.push_str(" disabled");
    }
    if el.focused == Some(true) {
        out.push_str(" [focused]");
    }
    if let Some(occ_ref) = occluded_by {
        let _ = write!(out, " [occluded by {occ_ref}]");
    }
}

/// Formats a [`SnapshotScreen`] into clean, deterministic, zero-LLM-key Markdown.
///
/// Emits a `# <app>` header, `seq` and screen dimensions metadata, and readable text and
/// interactive elements in reading order with `[eN]` refs, values, and state badges
/// (`checked`, `selected`, `disabled`), deduplicating identical `text`/`desc` labels and
/// skipping empty layout wrappers.
#[must_use]
pub fn format_snapshot_markdown(screen: &SnapshotScreen, interactive_only: bool) -> String {
    let mut out = String::new();
    let header = screen
        .app
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty())
        .unwrap_or("Screen");
    let _ = writeln!(out, "# {}", escape_markdown_inline(header));
    out.push('\n');

    let _ = write!(out, "> seq: {}", screen.seq);
    if let Some(size) = screen.size {
        let _ = write!(out, " | screen: {}x{}", size.width, size.height);
    }

    let native_flags = parse_formatted_interactivity(screen);
    let tab_flags = context_interactive_flags(&screen.elements);
    let occluders = snapshot_occluders(screen);
    let mut shown = 0usize;
    let mut last_static_key: Option<String> = None;

    for (idx, element) in display_elements(screen, interactive_only).enumerate() {
        let el = element.as_ref();
        let is_sibling_tab = tab_flags.get(idx).copied().unwrap_or(false);
        let interactive =
            is_sibling_tab || is_snapshot_element_interactive(el, idx, native_flags.as_deref());
        if interactive_only && !interactive {
            continue;
        }
        let occluded_by = occluders
            .get(idx)
            .copied()
            .flatten()
            .map(|occ_idx| resolve_occluder_ref(screen, occ_idx));
        if append_markdown_element(
            &mut out,
            el,
            idx,
            interactive,
            shown == 0,
            &mut last_static_key,
            occluded_by.as_deref(),
        ) {
            shown += 1;
        }
    }

    if shown == 0 {
        out.push_str("\n\n_(no elements)_");
    }
    out
}

fn append_markdown_element(
    out: &mut String,
    el: &InteractElement,
    idx: usize,
    interactive: bool,
    first_item: bool,
    last_static_key: &mut Option<String>,
    occluded_by: Option<&str>,
) -> bool {
    let text = el
        .text
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty());
    let desc = el
        .desc
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty());
    let val = el
        .value
        .as_deref()
        .map(trim_js_whitespace)
        .filter(|s| !s.is_empty());
    let has_state = el.checked == Some(true)
        || el.selected == Some(true)
        || el.disabled == Some(true)
        || el.focused == Some(true)
        || el.password == Some(true);

    if !interactive && text.is_none() && desc.is_none() && val.is_none() && !has_state {
        return false;
    }

    let (primary_label, secondary_desc) = match (text, desc) {
        (Some(t), Some(d)) if t.eq_ignore_ascii_case(d) => (Some(t), None),
        (Some(t), Some(d)) => (Some(t), Some(d)),
        (Some(t), None) => (Some(t), None),
        (None, Some(d)) => (Some(d), None),
        (None, None) => (
            el.id
                .as_deref()
                .map(trim_js_whitespace)
                .filter(|s| !s.is_empty() && interactive),
            None,
        ),
    };

    if interactive {
        *last_static_key = None;
    } else {
        let dedup_key = format!(
            "{}|{}|{}",
            primary_label.unwrap_or("").to_ascii_lowercase(),
            secondary_desc.unwrap_or("").to_ascii_lowercase(),
            val.unwrap_or("").to_ascii_lowercase()
        );
        if last_static_key.as_deref() == Some(dedup_key.as_str()) {
            return false;
        }
        *last_static_key = Some(dedup_key);
    }

    let ref_tok = el.r#ref.as_deref().unwrap_or("");
    let fallback_ref;
    let ref_label = if ref_tok.is_empty() {
        fallback_ref = format!("e{idx}");
        fallback_ref.as_str()
    } else {
        ref_tok
    };
    let role = short_role(&el.class);

    if first_item {
        out.push('\n');
    }
    out.push('\n');

    if interactive {
        let _ = write!(out, "- **[{ref_label}]** `{role}`");
    } else if role == "text" || role == "view" {
        let _ = write!(out, "- [{ref_label}]");
    } else {
        let _ = write!(out, "- [{ref_label}] `{role}`");
    }

    if let Some(lbl) = primary_label {
        let _ = write!(out, " {}", escape_markdown_inline(lbl));
    }
    if let Some(extra_desc) = secondary_desc {
        let _ = write!(out, " ({})", escape_markdown_inline(extra_desc));
    }
    if let Some(v) = val {
        let dup_of_label = primary_label.is_some_and(|lbl| lbl.eq_ignore_ascii_case(v));
        if !dup_of_label {
            let _ = write!(out, " = \"{}\"", escape_inline(v));
        }
    }
    append_markdown_badges(out, el, role, occluded_by);
    true
}

fn append_markdown_badges(
    out: &mut String,
    el: &InteractElement,
    role: &str,
    occluded_by: Option<&str>,
) {
    if el.password == Some(true) && role != "password" {
        out.push_str(" `[password]`");
    }
    if el.checked == Some(true) {
        out.push_str(" `[checked]`");
    }
    if el.selected == Some(true) {
        out.push_str(" `[selected]`");
    }
    if el.disabled == Some(true) {
        out.push_str(" `[disabled]`");
    }
    if el.focused == Some(true) {
        out.push_str(" `[focused]`");
    }
    if let Some(occ_ref) = occluded_by {
        let _ = write!(out, " `[occluded by {occ_ref}]`");
    }
}

fn escape_markdown_inline(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = false;
    for ch in raw.chars() {
        match ch {
            '\n' | '\r' | '\t' => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
            }
            c if c.is_control() => {}
            c => {
                prev_space = c == ' ';
                out.push(c);
            }
        }
    }
    out.trim().to_string()
}

/// Serializes a [`SnapshotScreen`] into structured JSON, optionally filtering to interactive elements.
#[must_use]
pub fn snapshot_to_json(screen: &SnapshotScreen, interactive_only: bool) -> Value {
    let native_flags = interactive_only
        .then(|| parse_formatted_interactivity(screen))
        .flatten();
    let tab_flags = interactive_only.then(|| context_interactive_flags(&screen.elements));
    let occluders = snapshot_occluders(screen);
    let elements: Vec<Value> = display_elements(screen, interactive_only)
        .enumerate()
        .filter(|(idx, el)| {
            if !interactive_only {
                return true;
            }
            let is_sibling_tab = tab_flags
                .as_deref()
                .and_then(|f| f.get(*idx).copied())
                .unwrap_or(false);
            is_sibling_tab || is_snapshot_element_interactive(el, *idx, native_flags.as_deref())
        })
        .map(|(idx, el)| {
            let occluded_by = occluders
                .get(idx)
                .copied()
                .flatten()
                .map(|occ_idx| resolve_occluder_ref(screen, occ_idx));
            element_to_json(&el, idx, occluded_by.as_deref())
        })
        .collect();

    let mut obj = serde_json::Map::new();
    obj.insert("seq".to_string(), json!(screen.seq));
    if let Some(app) = &screen.app {
        obj.insert("app".to_string(), json!(app));
    }
    if let Some(size) = screen.size {
        obj.insert(
            "screen".to_string(),
            json!({ "width": size.width, "height": size.height }),
        );
    }
    obj.insert("elements".to_string(), Value::Array(elements));
    Value::Object(obj)
}

fn element_to_json(el: &InteractElement, idx: usize, occluded_by: Option<&str>) -> Value {
    let ref_str = el.r#ref.clone().unwrap_or_else(|| format!("e{idx}"));
    let mut obj = serde_json::Map::new();
    obj.insert("ref".to_string(), json!(ref_str));
    obj.insert("role".to_string(), json!(short_role(&el.class)));
    obj.insert("class".to_string(), json!(el.class));
    obj.insert("frame".to_string(), json!(el.frame));
    if let Some(t) = &el.text {
        obj.insert("text".to_string(), json!(t));
    }
    if let Some(d) = &el.desc {
        obj.insert("desc".to_string(), json!(d));
    }
    if let Some(id) = &el.id {
        obj.insert("res".to_string(), json!(id));
    }
    if let Some(v) = &el.value {
        obj.insert("value".to_string(), json!(v));
    }
    if let Some(hint) = el.hint.as_deref().filter(|s| !s.is_empty()) {
        obj.insert("hint".to_string(), json!(hint));
    }
    if el.password == Some(true) {
        obj.insert("password".to_string(), json!(true));
    }
    if let Some(c) = el.checked {
        obj.insert("checked".to_string(), json!(c));
    }
    if let Some(s) = el.selected {
        obj.insert("selected".to_string(), json!(s));
    }
    if let Some(d) = el.disabled {
        obj.insert("disabled".to_string(), json!(d));
    }
    if let Some(f) = el.focused {
        obj.insert("focused".to_string(), json!(f));
    }
    if let Some(occ_ref) = occluded_by {
        obj.insert("occluded_by".to_string(), json!(occ_ref));
    }
    Value::Object(obj)
}

fn escape_inline(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes raw bytes as standard RFC 4648 base64.
#[must_use]
pub fn encode_base64(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(B64_TABLE[((triple >> 18) & 0x3f) as usize]));
        out.push(char::from(B64_TABLE[((triple >> 12) & 0x3f) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(B64_TABLE[((triple >> 6) & 0x3f) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(B64_TABLE[(triple & 0x3f) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

/// Decodes standard RFC 4648 base64 (ignoring ASCII whitespace).
///
/// # Errors
///
/// Returns an error description if the input contains invalid characters or invalid padding.
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if !cleaned.len().is_multiple_of(4) {
        return Err("invalid base64 length".to_string());
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks_exact(4) {
        let v0 = decode_b64_byte(chunk[0])?;
        let v1 = decode_b64_byte(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if pad2 && !pad3 {
            return Err("invalid base64 padding".to_string());
        }
        let v2 = if pad2 { 0 } else { decode_b64_byte(chunk[2])? };
        let v3 = if pad3 { 0 } else { decode_b64_byte(chunk[3])? };
        let triple =
            (u32::from(v0) << 18) | (u32::from(v1) << 12) | (u32::from(v2) << 6) | u32::from(v3);
        out.push(((triple >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn decode_b64_byte(b: u8) -> Result<u8, String> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(format!("invalid base64 character: 0x{b:02x}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lusor_drivers::uiautomator::ScreenSize;

    fn make_el(
        ref_id: &str,
        frame: [i32; 4],
        text: Option<&str>,
        desc: Option<&str>,
        id: Option<&str>,
        class: &str,
        clickable: bool,
    ) -> InteractElement {
        InteractElement {
            r#ref: Some(ref_id.to_string()),
            frame,
            text: text.map(str::to_string),
            desc: desc.map(str::to_string),
            id: id.map(str::to_string),
            class: class.to_string(),
            value: None,
            range: None,
            checked: None,
            selected: None,
            disabled: None,
            focused: None,
            password: None,
            scrollable: None,
            hint: None,
            clickable,
        }
    }

    #[test]
    fn output_formats_android_sticky_overlay_occluded_hints() {
        let screen = SnapshotScreen {
            seq: 1,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.google.android.youtube".to_string()),
            elements: vec![
                make_el(
                    "e80",
                    [0, 2227, 1080, 125],
                    None,
                    Some("Chapters"),
                    None,
                    "android.view.View",
                    true,
                ),
                make_el(
                    "e82",
                    [0, 2114, 1080, 238],
                    None,
                    None,
                    Some("com.google.android.youtube:id/footer"),
                    "android.view.View",
                    false,
                ),
                make_el(
                    "e86",
                    [56, 2149, 968, 144],
                    None,
                    Some("Summarize the video"),
                    None,
                    "android.view.View",
                    true,
                ),
            ],
            formatted: Some(
                "[1]<android.view.View /> \"Chapters\"\n<android.view.View />\n[2]<android.view.View /> \"Summarize the video\""
                    .to_string(),
            ),
        };

        let compact = format_snapshot_compact(&screen, false);
        assert!(
            compact.contains("[e80] view \"Chapters\" [occluded by e86]"),
            "unexpected compact output: {compact}"
        );
        assert!(
            !compact
                .lines()
                .any(|l| l.starts_with("[e82]") && l.contains("occluded by")),
            "footer must not be flagged as occluded by its own child: {compact}"
        );
        assert!(
            !compact
                .lines()
                .any(|l| l.starts_with("[e86]") && l.contains("occluded by")),
            "top overlay must not be flagged as occluded: {compact}"
        );

        let compact_i = format_snapshot_compact(&screen, true);
        assert!(
            compact_i.contains("[e80] view \"Chapters\" [occluded by e86]"),
            "interactive compact must retain occlusion hint: {compact_i}"
        );

        let md = format_snapshot_markdown(&screen, false);
        assert!(
            md.contains("- **[e80]** `view` Chapters `[occluded by e86]`"),
            "unexpected markdown output: {md}"
        );
        assert!(
            !md.lines()
                .any(|l| l.contains("[e86]") && l.contains("occluded by")),
            "top overlay must not be flagged in markdown: {md}"
        );

        let json_val = snapshot_to_json(&screen, false);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert_eq!(elems[0]["ref"], "e80");
        assert_eq!(elems[0]["occluded_by"], "e86");
        assert_eq!(elems[1]["ref"], "e82");
        assert!(elems[1].get("occluded_by").is_none());
        assert_eq!(elems[2]["ref"], "e86");
        assert!(elems[2].get("occluded_by").is_none());
    }

    #[test]
    fn output_occluded_hints_skip_children_siblings_and_backdrops() {
        let screen = SnapshotScreen {
            seq: 2,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.example.app".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [0, 200, 1080, 400],
                    None,
                    Some("Card"),
                    None,
                    "android.view.ViewGroup",
                    true,
                ),
                make_el(
                    "e1",
                    [40, 350, 1000, 100],
                    Some("Card title"),
                    None,
                    None,
                    "android.widget.TextView",
                    false,
                ),
                make_el(
                    "e2",
                    [340, 360, 400, 80],
                    Some("Open"),
                    None,
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e3",
                    [40, 700, 300, 80],
                    Some("Filter"),
                    None,
                    None,
                    "android.widget.TextView",
                    false,
                ),
                make_el(
                    "e4",
                    [40, 700, 300, 80],
                    None,
                    Some("Filter"),
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e5",
                    [0, 0, 1080, 2300],
                    None,
                    None,
                    Some("com.example.app:id/scrim"),
                    "android.view.View",
                    true,
                ),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, false);
        assert!(
            !compact.contains("occluded by"),
            "unexpected occlusion hint in compact: {compact}"
        );
        let md = format_snapshot_markdown(&screen, false);
        assert!(
            !md.contains("occluded by"),
            "unexpected occlusion hint in markdown: {md}"
        );
        let json_val = snapshot_to_json(&screen, false);
        for el in json_val["elements"].as_array().expect("elements") {
            assert!(
                el.get("occluded_by").is_none(),
                "unexpected occluded_by field on {el}"
            );
        }
    }

    #[test]
    fn output_occluded_hints_leave_non_occluded_and_macos_snapshots_unchanged() {
        let android_clean = SnapshotScreen {
            seq: 2,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.android.settings".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [40, 200, 1000, 120],
                    Some("Network & internet"),
                    None,
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e1",
                    [40, 400, 1000, 120],
                    Some("Connected devices"),
                    None,
                    None,
                    "android.widget.Button",
                    true,
                ),
            ],
            formatted: None,
        };
        assert_eq!(
            format_snapshot_compact(&android_clean, false),
            "seq=2 app=com.android.settings screen=1080x2400\n[e0] button \"Network & internet\"\n[e1] button \"Connected devices\""
        );
        assert!(!format_snapshot_markdown(&android_clean, false).contains("occluded by"));
        let android_json = snapshot_to_json(&android_clean, false);
        for el in android_json["elements"].as_array().expect("elements") {
            assert!(el.get("occluded_by").is_none());
        }

        let ios_clean = SnapshotScreen {
            seq: 3,
            size: Some(ScreenSize::new(393, 852)),
            app: Some("com.apple.Preferences".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [16, 120, 361, 44],
                    Some("Wi-Fi"),
                    None,
                    None,
                    "XCUIElementTypeCell",
                    false,
                ),
                make_el(
                    "e1",
                    [16, 164, 361, 44],
                    Some("Bluetooth"),
                    None,
                    None,
                    "XCUIElementTypeCell",
                    false,
                ),
            ],
            formatted: None,
        };
        assert!(!format_snapshot_compact(&ios_clean, false).contains("occluded by"));
        assert!(!format_snapshot_markdown(&ios_clean, false).contains("occluded by"));
        let ios_clean_json = snapshot_to_json(&ios_clean, false);
        for el in ios_clean_json["elements"].as_array().expect("elements") {
            assert!(el.get("occluded_by").is_none());
        }

        let macos_screen = SnapshotScreen {
            seq: 4,
            size: Some(ScreenSize::new(1440, 900)),
            app: Some("com.apple.Safari".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [100, 100, 200, 40],
                    Some("Back"),
                    None,
                    None,
                    "AXButton",
                    false,
                ),
                make_el(
                    "e1",
                    [80, 90, 240, 60],
                    Some("Toolbar"),
                    None,
                    None,
                    "AXToolbar",
                    false,
                ),
            ],
            formatted: None,
        };
        assert!(!format_snapshot_compact(&macos_screen, false).contains("occluded by"));
        assert!(!format_snapshot_markdown(&macos_screen, false).contains("occluded by"));
        let macos_json = snapshot_to_json(&macos_screen, false);
        for el in macos_json["elements"].as_array().expect("elements") {
            assert!(el.get("occluded_by").is_none());
        }
    }

    #[test]
    fn output_formats_ios_calendar_toolbar_occluded_hints() {
        let calendar_screen = SnapshotScreen {
            seq: 5,
            size: Some(ScreenSize::new(393, 852)),
            app: Some("com.apple.mobilecal".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [0, 96, 393, 756],
                    None,
                    None,
                    None,
                    "ScrollView",
                    false,
                ),
                make_el(
                    "e1",
                    [56, 740, 320, 90],
                    Some("Team Sync"),
                    None,
                    None,
                    "Button",
                    false,
                ),
                make_el(
                    "e2",
                    [56, 680, 320, 100],
                    Some("Lunch"),
                    None,
                    None,
                    "Button",
                    false,
                ),
                make_el("e3", [0, 761, 393, 83], None, None, None, "Toolbar", false),
                make_el(
                    "e4",
                    [16, 769, 60, 44],
                    Some("Today"),
                    None,
                    None,
                    "Button",
                    false,
                ),
                make_el(
                    "e5",
                    [150, 769, 90, 44],
                    Some("Calendars"),
                    None,
                    None,
                    "Button",
                    false,
                ),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&calendar_screen, false);
        assert!(
            compact.contains("[e1] button \"Team Sync\" [occluded by e3]"),
            "expected covered calendar event to cite Toolbar e3: {compact}"
        );
        assert!(
            !compact
                .lines()
                .any(|l| l.starts_with("[e2]") && l.contains("occluded by")),
            "partially overlapped event with uncovered center must not be flagged: {compact}"
        );
        assert!(
            !compact
                .lines()
                .any(|l| l.starts_with("[e3]") && l.contains("occluded by")),
            "Toolbar must not be flagged as occluded by its own children: {compact}"
        );

        let compact_i = format_snapshot_compact(&calendar_screen, true);
        assert!(
            compact_i.contains("[e1] button \"Team Sync\" [occluded by e3]"),
            "interactive compact must retain iOS Toolbar occlusion hint: {compact_i}"
        );

        let md = format_snapshot_markdown(&calendar_screen, false);
        assert!(
            md.contains("- **[e1]** `button` Team Sync `[occluded by e3]`"),
            "unexpected iOS markdown output: {md}"
        );

        let json_val = snapshot_to_json(&calendar_screen, false);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert_eq!(elems[1]["ref"], "e1");
        assert_eq!(elems[1]["occluded_by"], "e3");
        assert_eq!(elems[2]["ref"], "e2");
        assert!(elems[2].get("occluded_by").is_none());
        assert_eq!(elems[3]["ref"], "e3");
        assert!(elems[3].get("occluded_by").is_none());
    }

    #[test]
    fn output_formats_ios_sheet_occluded_hints() {
        let sheet_screen = SnapshotScreen {
            seq: 6,
            size: Some(ScreenSize::new(393, 852)),
            app: Some("com.apple.Preferences".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [16, 520, 361, 44],
                    Some("Background Button"),
                    None,
                    None,
                    "XCUIElementTypeButton",
                    false,
                ),
                make_el(
                    "e1",
                    [0, 460, 393, 392],
                    None,
                    None,
                    None,
                    "XCUIElementTypeSheet",
                    false,
                ),
            ],
            formatted: None,
        };
        assert!(format_snapshot_compact(&sheet_screen, false)
            .contains("[e0] button \"Background Button\" [occluded by e1]"));
        assert!(format_snapshot_markdown(&sheet_screen, false)
            .contains("- **[e0]** `button` Background Button `[occluded by e1]`"));
        let sheet_json = snapshot_to_json(&sheet_screen, false);
        assert_eq!(sheet_json["elements"][0]["occluded_by"], "e1");
        assert!(sheet_json["elements"][1].get("occluded_by").is_none());
    }

    #[test]
    fn output_ios_occluded_hints_skip_transparent_containers() {
        let screen = SnapshotScreen {
            seq: 7,
            size: Some(ScreenSize::new(393, 852)),
            app: Some("com.apple.mobilecal".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [56, 300, 280, 48],
                    Some("Event"),
                    None,
                    None,
                    "Button",
                    false,
                ),
                make_el(
                    "e1",
                    [0, 250, 393, 180],
                    Some("Overlay"),
                    None,
                    Some("container"),
                    "Other",
                    false,
                ),
                make_el(
                    "e2",
                    [0, 250, 393, 180],
                    Some("Group"),
                    None,
                    None,
                    "Group",
                    false,
                ),
                make_el(
                    "e3",
                    [0, 250, 393, 180],
                    Some("List"),
                    None,
                    None,
                    "Table",
                    false,
                ),
                make_el(
                    "e4",
                    [0, 250, 393, 180],
                    Some("Grid"),
                    None,
                    None,
                    "CollectionView",
                    false,
                ),
                make_el(
                    "e5",
                    [0, 250, 393, 180],
                    Some("Caption"),
                    None,
                    None,
                    "StaticText",
                    false,
                ),
                make_el(
                    "e6",
                    [0, 250, 393, 180],
                    Some("Banner"),
                    None,
                    None,
                    "Image",
                    false,
                ),
                make_el(
                    "e7",
                    [0, 250, 393, 180],
                    None,
                    Some("Page 1 of 3"),
                    None,
                    "PageIndicator",
                    false,
                ),
                make_el(
                    "e8",
                    [0, 250, 393, 180],
                    Some("9:41"),
                    None,
                    None,
                    "StatusBar",
                    false,
                ),
            ],
            formatted: None,
        };

        assert!(!format_snapshot_compact(&screen, false).contains("occluded by"));
        assert!(!format_snapshot_markdown(&screen, false).contains("occluded by"));
        let json_val = snapshot_to_json(&screen, false);
        for el in json_val["elements"].as_array().expect("elements") {
            assert!(
                el.get("occluded_by").is_none(),
                "unexpected iOS container occlusion hint on {el}"
            );
        }
    }

    #[test]
    fn output_ios_snapshot_with_android_style_id_keeps_ios_occlusion_rules() {
        let screen = SnapshotScreen {
            seq: 8,
            size: Some(ScreenSize::new(393, 852)),
            app: Some("com.example.calendar".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [40, 740, 313, 60],
                    Some("Event Card"),
                    None,
                    Some("com.example.calendar:id/event_card"),
                    "XCUIElementTypeButton",
                    false,
                ),
                make_el(
                    "e1",
                    [40, 300, 313, 60],
                    Some("Floating Card"),
                    None,
                    Some("com.example.calendar:id/floating_card"),
                    "XCUIElementTypeButton",
                    false,
                ),
                make_el(
                    "e2",
                    [0, 750, 393, 102],
                    None,
                    None,
                    None,
                    "XCUIElementTypeToolbar",
                    false,
                ),
                make_el(
                    "e3",
                    [0, 250, 393, 180],
                    Some("Wrapper"),
                    Some("Container"),
                    Some("com.example.calendar:id/overlay_wrapper"),
                    "Other",
                    false,
                ),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, false);
        assert!(
            compact.contains("[e0] button \"Event Card\" [occluded by e2]"),
            "expected unlabeled iOS toolbar hint, got: {compact}"
        );
        assert!(
            !compact.contains("[e1] button \"Floating Card\" [occluded by"),
            "expected labeled iOS Other container not to occlude, got: {compact}"
        );
    }

    #[test]
    fn output_occluded_hints_flag_ios_app_store_rows_under_tab_bar() {
        let b = |r: &str, frame: [i32; 4], text: &str| {
            make_el(r, frame, Some(text), None, None, "Button", false)
        };
        let screen = SnapshotScreen {
            seq: 9,
            size: Some(ScreenSize::new(428, 926)),
            app: Some("App Store".to_string()),
            elements: vec![
                b("e0", [20, 585, 388, 62], "JioHotstar"),
                b("e1", [334, 585, 74, 62], "Open"),
                b("e2", [20, 835, 388, 55], "AI Helpers"),
                b("e3", [25, 847, 82, 54], "Today"),
                b("e4", [173, 847, 82, 54], "Apps"),
                b("e5", [321, 847, 82, 54], "Search"),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, false);
        assert!(
            compact.contains("[e2] button \"AI Helpers\" [occluded by e4]"),
            "unexpected compact output: {compact}"
        );
        assert_eq!(compact.matches("occluded by").count(), 1, "{compact}");

        let md = format_snapshot_markdown(&screen, false);
        assert!(
            md.contains("- **[e2]** `button` AI Helpers `[occluded by e4]`"),
            "unexpected markdown output: {md}"
        );
        assert_eq!(md.matches("occluded by").count(), 1, "{md}");

        let json_val = snapshot_to_json(&screen, false);
        let elems = json_val["elements"].as_array().expect("elements");
        assert_eq!(elems[2]["occluded_by"], "e4");
        assert_eq!(
            elems
                .iter()
                .filter(|e| e.get("occluded_by").is_some())
                .count(),
            1
        );
    }

    #[test]
    fn compact_snapshot_surfaces_distinct_desc_when_text_and_desc_both_present() {
        let mut with_value_and_state = make_el(
            "e2",
            [40, 360, 1000, 120],
            Some("Desktop site"),
            Some("Turn on \"Request\"\ndesktop site"),
            None,
            "android.widget.CheckBox",
            true,
        );
        with_value_and_state.value = Some("custom".to_string());
        with_value_and_state.checked = Some(true);

        let screen = SnapshotScreen {
            seq: 10,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.android.chrome".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [40, 120, 1000, 120],
                    Some("Desktop site"),
                    Some("Turn off Request desktop site"),
                    None,
                    "android.widget.TextView",
                    true,
                ),
                make_el(
                    "e1",
                    [40, 240, 1000, 120],
                    Some("Desktop site"),
                    Some("Turn on Request desktop site"),
                    None,
                    "android.widget.Button",
                    true,
                ),
                with_value_and_state,
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, false);
        assert_eq!(
            compact,
            concat!(
                "seq=10 app=com.android.chrome screen=1080x2400\n",
                "[e0] text \"Desktop site\" desc=\"Turn off Request desktop site\"\n",
                "[e1] button \"Desktop site\" desc=\"Turn on Request desktop site\"\n",
                "[e2] checkbox \"Desktop site\" desc=\"Turn on \\\"Request\\\"\\ndesktop site\" value=\"custom\" checked",
            )
        );

        let compact_i = format_snapshot_compact(&screen, true);
        assert!(compact_i
            .contains("[e1] button \"Desktop site\" desc=\"Turn on Request desktop site\""));
    }

    #[test]
    fn compact_snapshot_omits_redundant_or_sole_desc() {
        let screen = SnapshotScreen {
            seq: 11,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.android.settings".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [40, 100, 1000, 100],
                    Some("Settings"),
                    Some("Settings"),
                    None,
                    "android.widget.TextView",
                    false,
                ),
                make_el(
                    "e1",
                    [40, 200, 1000, 100],
                    Some("Desktop site"),
                    Some("desktop site"),
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e2",
                    [40, 300, 1000, 100],
                    Some("Desktop  site"),
                    Some("  Desktop\tsite  "),
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e3",
                    [40, 400, 1000, 100],
                    Some("Café"),
                    Some("café"),
                    None,
                    "android.widget.Button",
                    true,
                ),
                make_el(
                    "e4",
                    [40, 500, 1000, 100],
                    None,
                    Some("More options"),
                    None,
                    "android.widget.ImageButton",
                    true,
                ),
                make_el(
                    "e5",
                    [40, 600, 1000, 100],
                    Some("   "),
                    Some("Close"),
                    None,
                    "android.widget.ImageButton",
                    true,
                ),
                make_el(
                    "e6",
                    [40, 700, 1000, 100],
                    Some("Save"),
                    Some(" \t\n "),
                    None,
                    "android.widget.Button",
                    true,
                ),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, false);
        assert_eq!(
            compact,
            concat!(
                "seq=11 app=com.android.settings screen=1080x2400\n",
                "[e0] text \"Settings\"\n",
                "[e1] button \"Desktop site\"\n",
                "[e2] button \"Desktop  site\"\n",
                "[e3] button \"Café\"\n",
                "[e4] button \"More options\"\n",
                "[e5] button \"Close\"\n",
                "[e6] button \"Save\"",
            )
        );
    }

    #[test]
    fn interactive_filter_keeps_clickable_compose_views_and_spinners_without_formatted_tree() {
        let screen = SnapshotScreen {
            seq: 12,
            size: Some(ScreenSize::new(800, 1340)),
            app: Some("com.paypal.android.p2pmobile".to_string()),
            elements: vec![
                make_el(
                    "e0",
                    [40, 260, 720, 96],
                    Some("India (IN)"),
                    None,
                    Some("com.paypal.android.p2pmobile:id/country_spinner"),
                    "android.widget.Spinner",
                    false,
                ),
                make_el(
                    "e1",
                    [40, 380, 720, 96],
                    Some("Stays"),
                    None,
                    None,
                    "android.view.View",
                    true,
                ),
                make_el(
                    "e2",
                    [40, 500, 720, 96],
                    Some("Disabled View"),
                    None,
                    None,
                    "android.view.View",
                    true,
                ),
                make_el(
                    "e3",
                    [40, 620, 720, 60],
                    Some("Static heading"),
                    None,
                    None,
                    "android.widget.TextView",
                    false,
                ),
            ],
            formatted: None,
        };
        let mut screen = screen;
        screen.elements[2].disabled = Some(true);

        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains("[e0] view \"India (IN)\""),
            "Spinner must stay interactive: {compact}"
        );
        assert!(
            compact.contains("[e1] view \"Stays\""),
            "clickable Compose View must stay interactive: {compact}"
        );
        assert!(
            !compact.contains("[e2]"),
            "disabled clickable View must stay filtered out: {compact}"
        );
        assert!(
            !compact.contains("[e3]"),
            "non-clickable static TextView must stay filtered out: {compact}"
        );
    }

    #[test]
    fn interactive_filter_preserves_formatted_ax_prefix_with_trailing_vision_elements() {
        let xml = r#"<hierarchy rotation="0">
            <node class="android.widget.FrameLayout" package="com.booking" bounds="[0,0][800,1340]">
                <node class="android.view.View" package="com.booking" clickable="true" enabled="true" bounds="[24,110][160,182]">
                    <node class="android.widget.TextView" package="com.booking" text="Stays" enabled="true" bounds="[40,126][144,166]" />
                </node>
                <node class="android.view.View" package="com.booking" clickable="true" enabled="true" bounds="[172,110][312,182]">
                    <node class="android.widget.TextView" package="com.booking" text="Flights" enabled="true" bounds="[188,126][296,166]" />
                </node>
                <node class="android.widget.Spinner" package="com.booking" text="India (IN)" clickable="true" enabled="true" bounds="[24,220][776,312]" />
            </node>
        </hierarchy>"#;

        let raw = lusor_drivers::uiautomator::parse_uiautomator_snapshot(
            xml,
            Some(ScreenSize::new(800, 1340)),
        );
        let mut elements = raw.elements;
        let vision_idx = elements.len();
        elements.push(InteractElement {
            r#ref: None,
            frame: [700, 620, 56, 56],
            text: None,
            desc: Some("unlabeled icon".to_string()),
            id: Some("vision:contrast-ui-box".to_string()),
            class: "VisionIconButton".to_string(),
            value: Some("vh:0123456789abcdef".to_string()),
            range: None,
            checked: None,
            selected: None,
            disabled: None,
            focused: None,
            password: None,
            scrollable: None,
            hint: None,
            clickable: false,
        });
        for (idx, el) in elements.iter_mut().enumerate() {
            el.r#ref = Some(format!("e{idx}"));
        }

        let screen = SnapshotScreen {
            seq: 1,
            size: raw.size,
            app: raw.app,
            elements,
            formatted: raw.formatted,
        };

        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains("[e1] view \"Stays\""),
            "wrapped Compose control Stays dropped: {compact}"
        );
        assert!(
            compact.contains("[e3] view \"Flights\""),
            "wrapped Compose control Flights dropped: {compact}"
        );
        assert!(
            compact.contains("[e5] view \"India (IN)\""),
            "labeled Spinner dropped: {compact}"
        );
        assert!(
            compact.contains(&format!("[e{vision_idx}] button \"unlabeled icon\"")),
            "trailing vision control missing: {compact}"
        );

        let md = format_snapshot_markdown(&screen, true);
        assert!(md.contains("**[e1]** `view` Stays"), "{md}");
        assert!(md.contains("**[e3]** `view` Flights"), "{md}");
        assert!(md.contains("**[e5]** `view` India (IN)"), "{md}");

        let json_val = snapshot_to_json(&screen, true);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert!(elems
            .iter()
            .any(|e| e["ref"] == "e1" && e["text"] == "Stays"));
        assert!(elems
            .iter()
            .any(|e| e["ref"] == "e3" && e["text"] == "Flights"));
        assert!(elems
            .iter()
            .any(|e| e["ref"] == "e5" && e["text"] == "India (IN)"));
    }

    #[test]
    fn interactive_snapshot_keeps_unselected_sibling_view_tabs() {
        let make_tab =
            |r: &str, desc: &str, frame: [i32; 4], selected: Option<bool>| InteractElement {
                r#ref: Some(r.to_string()),
                class: "android.view.View".to_string(),
                text: None,
                desc: Some(desc.to_string()),
                id: None,
                value: None,
                frame,
                password: None,
                scrollable: None,
                hint: None,
                clickable: false,
                checked: None,
                disabled: None,
                selected,
                focused: None,
                range: None,
            };
        let mut disabled_tab = make_tab("e6", "DisabledTab", [1068, 256, 80, 101], None);
        disabled_tab.disabled = Some(true);
        let distant_same_row = make_tab("e7", "DistantLabel", [1400, 256, 100, 101], None);
        let other_row = make_tab("e8", "OtherRow", [32, 600, 200, 101], None);

        let screen = SnapshotScreen {
            seq: 12,
            size: Some(ScreenSize {
                width: 1080,
                height: 2400,
            }),
            app: Some("org.telegram.messenger".to_string()),
            elements: vec![
                make_tab("e0", "Chats", [32, 256, 194, 101], Some(true)),
                make_tab("e1", "Channels", [226, 256, 256, 101], None),
                make_tab("e2", "Apps", [482, 256, 184, 101], None),
                make_tab("e3", "Posts", [666, 256, 194, 101], None),
                make_tab("e4", "Media", [860, 256, 201, 101], None),
                make_tab("e5", "Downloads", [1061, 256, 7, 101], None),
                disabled_tab,
                distant_same_row,
                other_row,
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, true);
        for label in ["Chats", "Channels", "Apps", "Posts", "Media", "Downloads"] {
            assert!(
                compact.contains(&format!("view \"{label}\"")),
                "missing tab {label} in compact: {compact}"
            );
        }
        assert!(!compact.contains("DisabledTab"), "{compact}");
        assert!(!compact.contains("DistantLabel"), "{compact}");
        assert!(!compact.contains("OtherRow"), "{compact}");

        let md = format_snapshot_markdown(&screen, true);
        assert!(md.contains("**[e1]** `view` Channels"), "{md}");
        assert!(md.contains("**[e5]** `view` Downloads"), "{md}");

        let json_val = snapshot_to_json(&screen, true);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert_eq!(elems.len(), 6, "{json_val}");
    }

    #[test]
    fn interactive_snapshot_keeps_popup_list_menu_items() {
        let el = |r, frame, text, class| make_el(r, frame, text, None, None, class, false);
        let screen = SnapshotScreen {
            seq: 1,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.google.android.youtube".to_string()),
            elements: vec![
                el("e0", [555, 63, 515, 252], None, "android.widget.ListView"),
                el(
                    "e1",
                    [555, 63, 515, 126],
                    None,
                    "android.widget.LinearLayout",
                ),
                el(
                    "e2",
                    [597, 97, 431, 57],
                    Some("Search filters"),
                    "android.widget.TextView",
                ),
                el(
                    "e3",
                    [555, 189, 515, 126],
                    None,
                    "android.widget.LinearLayout",
                ),
                el(
                    "e4",
                    [597, 223, 431, 57],
                    Some("Help & feedback"),
                    "android.widget.TextView",
                ),
                el(
                    "e5",
                    [40, 600, 300, 60],
                    Some("Outside the list"),
                    "android.widget.TextView",
                ),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains("[e2] text \"Search filters\""),
            "{compact}"
        );
        assert!(
            compact.contains("[e4] text \"Help & feedback\""),
            "{compact}"
        );
        assert!(!compact.contains("Outside the list"), "{compact}");

        let md = format_snapshot_markdown(&screen, true);
        assert!(md.contains("Search filters"), "{md}");
        let json_val = snapshot_to_json(&screen, true);
        assert!(
            json_val.to_string().contains("Help & feedback"),
            "{json_val}"
        );
    }

    #[test]
    fn interactive_snapshot_keeps_youtube_ios_pivot_bar_button_ids() {
        let text_el =
            |r, frame, text, id| make_el(r, frame, Some(text), None, id, "StaticText", false);
        let mut home = text_el(
            "e0",
            [10, 780, 60, 40],
            "Home",
            Some("id.ui.pivotbar.FEwhat_to_watch.button"),
        );
        home.selected = Some(true);
        let mut disabled_tab = text_el(
            "e4",
            [20, 500, 100, 36],
            "DisabledTab",
            Some("id.ui.pivotbar.disabled.button"),
        );
        disabled_tab.disabled = Some(true);

        let screen = SnapshotScreen {
            seq: 13,
            size: Some(ScreenSize::new(390, 844)),
            app: Some("com.google.ios.youtube".to_string()),
            elements: vec![
                home,
                text_el(
                    "e1",
                    [105, 780, 60, 40],
                    "Shorts",
                    Some("id.ui.pivotbar.FEshorts.button"),
                ),
                text_el(
                    "e2",
                    [195, 776, 56, 48],
                    "Create",
                    Some("id.ui.pivotbar.FEuploads.button"),
                ),
                text_el(
                    "e3",
                    [310, 780, 60, 40],
                    "You",
                    Some("id.ui.pivotbar.FElibrary.button"),
                ),
                disabled_tab,
                text_el(
                    "e5",
                    [20, 200, 300, 24],
                    "Video Title",
                    Some("id.ui.video.title"),
                ),
                text_el("e6", [20, 240, 200, 24], "Plain Text", None),
            ],
            formatted: None,
        };

        let compact = format_snapshot_compact(&screen, true);
        for (r, label) in [
            ("e0", "Home"),
            ("e1", "Shorts"),
            ("e2", "Create"),
            ("e3", "You"),
        ] {
            assert!(
                compact.contains(&format!("[{r}] text \"{label}\"")),
                "missing tab {r} ({label}) in compact: {compact}"
            );
        }
        for dropped in ["DisabledTab", "Video Title", "Plain Text"] {
            assert!(
                !compact.contains(dropped),
                "unexpectedly kept {dropped} in compact: {compact}"
            );
        }

        let md = format_snapshot_markdown(&screen, true);
        assert!(md.contains("**[e1]** `text` Shorts"), "{md}");
        assert!(md.contains("**[e2]** `text` Create"), "{md}");
        assert!(md.contains("**[e3]** `text` You"), "{md}");
        assert!(!md.contains("DisabledTab"), "{md}");

        let json_val = snapshot_to_json(&screen, true);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert_eq!(elems.len(), 4, "{json_val}");
    }

    #[test]
    fn button_resource_id_interactivity_checks_separators_case_and_disabled() {
        let make_text = |id: Option<&str>, disabled: Option<bool>| InteractElement {
            r#ref: Some("e0".to_string()),
            class: "StaticText".to_string(),
            text: Some("Label".to_string()),
            desc: None,
            id: id.map(str::to_string),
            value: None,
            frame: [0, 0, 100, 40],
            password: None,
            scrollable: None,
            hint: None,
            clickable: false,
            checked: None,
            disabled,
            selected: None,
            focused: None,
            range: None,
        };

        for id in [
            "id.ui.pivotbar.FEshorts.button",
            "id.ui.pivotbar.FEuploads.BUTTON",
            "com.example:id/subscribe_button",
            "com.example:id/subscribe_Button",
            "nav-share-button",
            "com.example:id/button",
        ] {
            assert!(
                is_element_interactive(&make_text(Some(id), None)),
                "expected {id} to be interactive"
            );
            assert!(
                !is_element_interactive(&make_text(Some(id), Some(true))),
                "expected disabled {id} not to be interactive"
            );
        }

        for id in [
            "button",
            "id.ui.video.title",
            "com.example:id/button_label",
            "com.example:id/mybutton",
            "id.ui.pivotbar.button\u{00e9}",
        ] {
            assert!(
                !is_element_interactive(&make_text(Some(id), None)),
                "expected non-button id {id} not to be interactive"
            );
        }
        assert!(!is_element_interactive(&make_text(None, None)));
    }

    fn make_drive_el(
        r: &str,
        class: &str,
        text: Option<&str>,
        desc: Option<&str>,
        id: Option<&str>,
        frame: [i32; 4],
        selected: bool,
    ) -> InteractElement {
        InteractElement {
            r#ref: Some(r.to_string()),
            class: class.to_string(),
            text: text.map(str::to_string),
            desc: desc.map(str::to_string),
            id: id.map(str::to_string),
            value: None,
            frame,
            password: None,
            scrollable: None,
            hint: None,
            clickable: false,
            checked: None,
            disabled: None,
            selected: selected.then_some(true),
            focused: None,
            range: None,
        }
    }

    const DRIVE_NAV_WRAPPERS: &[(&str, &str, &str, [i32; 4])] = &[
        (
            "e45",
            "android.widget.LinearLayout",
            "navigation_bar_item_content_container",
            [56, 2102, 158, 163],
        ),
        (
            "e46",
            "android.widget.FrameLayout",
            "navigation_bar_item_icon_container",
            [56, 2102, 158, 90],
        ),
        (
            "e47",
            "android.view.View",
            "navigation_bar_item_active_indicator_view",
            [56, 2102, 158, 90],
        ),
        (
            "e48",
            "android.widget.LinearLayout",
            "navigation_bar_item_inner_content_container",
            [101, 2113, 68, 68],
        ),
        (
            "e49",
            "android.widget.ImageView",
            "navigation_bar_item_icon_view",
            [101, 2113, 68, 68],
        ),
        (
            "e50",
            "android.view.ViewGroup",
            "navigation_bar_item_labels_group",
            [87, 2203, 95, 62],
        ),
    ];

    fn material3_drive_fixture() -> SnapshotScreen {
        let p = "com.google.android.apps.docs:id/";
        let mut elements = vec![
            make_drive_el(
                "e24",
                "android.view.View",
                None,
                None,
                None,
                [0, 258, 540, 135],
                true,
            ),
            make_drive_el(
                "e25",
                "android.widget.TextView",
                Some("Suggested"),
                None,
                None,
                [172, 295, 197, 61],
                false,
            ),
            make_drive_el(
                "e27",
                "android.view.View",
                None,
                Some("Activity"),
                None,
                [540, 258, 540, 135],
                false,
            ),
            make_drive_el(
                "e44",
                "android.widget.FrameLayout",
                None,
                Some("Home"),
                Some(&format!("{p}menu_navigation_home")),
                [0, 2085, 270, 180],
                true,
            ),
        ];
        for &(r, class, id_suffix, frame) in DRIVE_NAV_WRAPPERS {
            elements.push(make_drive_el(
                r,
                class,
                None,
                None,
                Some(&format!("{p}{id_suffix}")),
                frame,
                true,
            ));
        }
        let home_id = format!("{p}navigation_bar_item_large_label_view");
        elements.push(make_drive_el(
            "e51",
            "android.widget.TextView",
            Some("Home"),
            None,
            Some(&home_id),
            [87, 2203, 95, 45],
            true,
        ));
        SnapshotScreen {
            seq: 1,
            size: Some(ScreenSize {
                width: 1080,
                height: 2400,
            }),
            app: Some("com.google.android.apps.docs".to_string()),
            elements,
            formatted: None,
        }
    }

    #[test]
    fn interactive_snapshot_filters_material3_nav_wrappers_and_recovers_active_tab_label() {
        let screen = material3_drive_fixture();
        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains("[e24] view \"Suggested\" selected"),
            "{compact}"
        );
        assert!(
            compact.contains("[e44] view \"Home\" selected"),
            "{compact}"
        );
        assert!(
            compact.contains("[e51] text \"Home\" selected"),
            "{compact}"
        );
        for wrapper in [
            "e45",
            "e46",
            "e47",
            "e48",
            "e49",
            "e50",
            "navigation_bar_item_content_container",
            "navigation_bar_item_active_indicator_view",
        ] {
            assert!(
                !compact.contains(wrapper),
                "unexpected wrapper {wrapper}: {compact}"
            );
        }
        let md = format_snapshot_markdown(&screen, true);
        assert!(
            md.contains("**[e24]** `view` Suggested `[selected]`"),
            "{md}"
        );
        assert!(!md.contains("[e45]"), "{md}");

        let json_val = snapshot_to_json(&screen, true);
        let elems = json_val["elements"].as_array().expect("elements array");
        assert!(elems
            .iter()
            .any(|e| e["ref"] == "e24" && e["text"] == "Suggested"));
        assert!(!elems.iter().any(|e| e["ref"] == "e45"));

        let full_json = snapshot_to_json(&screen, false);
        let full_elems = full_json["elements"].as_array().expect("elements array");
        assert!(full_elems
            .iter()
            .any(|e| e["ref"] == "e24" && e.get("text").is_none()));
        assert!(full_elems.iter().any(|e| e["ref"] == "e45"));
    }

    #[test]
    fn material3_wrapper_filter_keeps_clickable_controls_and_rejects_ambiguous_tab_labels() {
        let mut clickable_wrapper = make_drive_el(
            "e0",
            "android.widget.FrameLayout",
            None,
            None,
            Some("com.example:id/navigation_bar_item_content_container"),
            [0, 2000, 200, 150],
            true,
        );
        clickable_wrapper.clickable = true;
        let button_suffix_wrapper = make_drive_el(
            "e1",
            "android.view.View",
            None,
            None,
            Some("com.example:id/navigation_bar_item_icon_button"),
            [200, 2000, 200, 150],
            true,
        );
        let ambiguous_tab = make_drive_el(
            "e2",
            "android.view.View",
            None,
            None,
            None,
            [0, 200, 500, 120],
            true,
        );
        let child_a = make_drive_el(
            "e3",
            "android.widget.TextView",
            Some("First"),
            None,
            None,
            [20, 220, 100, 40],
            false,
        );
        let child_b = make_drive_el(
            "e4",
            "android.widget.TextView",
            Some("Second"),
            None,
            None,
            [140, 220, 100, 40],
            false,
        );
        let screen = SnapshotScreen {
            seq: 2,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.example.app".to_string()),
            elements: vec![
                clickable_wrapper,
                button_suffix_wrapper,
                ambiguous_tab,
                child_a,
                child_b,
            ],
            formatted: None,
        };
        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains(
                "[e0] view \"com.example:id/navigation_bar_item_content_container\" selected"
            ),
            "{compact}"
        );
        assert!(!compact.contains("[e1]"), "{compact}");
        assert!(compact.contains("[e2] view selected"), "{compact}");
        assert!(!compact.contains("First"), "{compact}");
        assert!(!compact.contains("Second"), "{compact}");
    }

    #[test]
    fn interactive_snapshot_keeps_google_maps_ios_search_here_static_text() {
        // Tree shape reported in #172: the Google Maps search bar is a StaticText
        // labeled "Query" whose value is "Search here".
        let tree = "Application, label: 'Maps'\n  StaticText, {{16.0, 62.0}, {358.0, 48.0}}, identifier: 'SearchHeaderSearchTxtView', label: 'Query', value: Search here\n  Button, {{16.0, 130.0}, {90.0, 36.0}}, label: 'Directions'\n  StaticText, {{16.0, 200.0}, {200.0, 24.0}}, label: 'Plain label'\n  StaticText, {{16.0, 240.0}, {200.0, 24.0}}, label: 'Search here', value: Search here\n  StaticText, {{16.0, 280.0}, {200.0, 24.0}}, label: 'Query'\n  StaticText, {{16.0, 320.0}, {358.0, 48.0}}, identifier: 'SearchHeaderSearchTxtView', label: '查询', value: 在此处搜索";
        let mut elements = lusor_drivers::wda::parse_wda_a11y_tree(tree);
        for (i, el) in elements.iter_mut().enumerate() {
            el.r#ref = Some(format!("e{i}"));
        }
        let mut disabled_search = elements[0].clone();
        disabled_search.r#ref = Some("e7".to_string());
        disabled_search.disabled = Some(true);
        elements.push(disabled_search);
        let screen = SnapshotScreen {
            seq: 1,
            size: Some(ScreenSize::new(390, 844)),
            app: Some("com.google.Maps".to_string()),
            elements,
            formatted: Some(tree.to_string()),
        };

        let full = format_snapshot_compact(&screen, false);
        assert!(
            full.contains("[e0] text \"Query\" value=\"Search here\""),
            "{full}"
        );

        let compact = format_snapshot_compact(&screen, true);
        assert!(
            compact.contains("[e0] text \"Query\" value=\"Search here\""),
            "search bar missing from -i: {compact}"
        );
        assert!(compact.contains("[e1] button \"Directions\""), "{compact}");
        assert!(!compact.contains("Plain label"), "{compact}");
        assert!(
            !compact.contains("[e3]"),
            "plain 'Search here' label kept: {compact}"
        );
        assert!(
            !compact.contains("[e4]"),
            "'Query' without a value kept: {compact}"
        );
        assert!(
            !compact.contains("[e7]"),
            "disabled search bar kept: {compact}"
        );
        assert!(
            compact.contains("[e5] text \"查询\" value=\"在此处搜索\""),
            "localized search bar missing from -i: {compact}"
        );

        let json_val = snapshot_to_json(&screen, true);
        let elems = json_val["elements"].as_array().expect("elements array");
        let refs: Vec<&str> = elems.iter().filter_map(|e| e["ref"].as_str()).collect();
        assert_eq!(refs, vec!["e0", "e1", "e5"], "{json_val}");

        let md = format_snapshot_markdown(&screen, true);
        assert!(md.contains("Query"), "{md}");
        assert!(!md.contains("Plain label"), "{md}");
    }

    #[test]
    fn ios_static_text_search_entry_matches_search_header_identifier() {
        let make = |class: &str, id: Option<&str>, text: Option<&str>, value: Option<&str>| {
            InteractElement {
                r#ref: Some("e0".to_string()),
                class: class.to_string(),
                text: text.map(str::to_string),
                desc: None,
                id: id.map(str::to_string),
                value: value.map(str::to_string),
                frame: [16, 62, 358, 48],
                clickable: false,
                checked: None,
                disabled: None,
                selected: None,
                focused: None,
                range: None,
                hint: None,
                password: None,
                scrollable: None,
            }
        };
        // English prompt from the real-device dump.
        assert!(is_element_interactive(&make(
            "StaticText",
            Some("SearchHeaderSearchTxtView"),
            Some("Query"),
            Some("Search here")
        )));
        // Same identifier with the Chinese label and prompt.
        assert!(is_element_interactive(&make(
            "XCUIElementTypeStaticText",
            Some("SearchHeaderSearchTxtView"),
            Some("查询"),
            Some("在此处搜索")
        )));
        // English strings alone are not enough without the identifier.
        assert!(!is_element_interactive(&make(
            "StaticText",
            None,
            Some("Query"),
            Some("Search here")
        )));
        assert!(!is_element_interactive(&make(
            "android.widget.TextView",
            Some("SearchHeaderSearchTxtView"),
            Some("Query"),
            Some("Search here")
        )));
        assert!(!is_element_interactive(&make(
            "StaticText",
            Some("RootHeaderMicBtn"),
            Some("Voice search"),
            None
        )));
        let mut disabled = make(
            "StaticText",
            Some("SearchHeaderSearchTxtView"),
            Some("Query"),
            Some("Search here"),
        );
        disabled.disabled = Some(true);
        assert!(!is_element_interactive(&disabled));
    }

    #[test]
    fn android_snapshot_includes_password_flag_and_hint() {
        let mut email_empty = make_drive_el(
            "e15",
            "android.widget.EditText",
            Some("Email"),
            None,
            None,
            [37, 603, 1006, 169],
            false,
        );
        email_empty.hint = Some("Email".to_string());

        let mut last_name_filled = make_drive_el(
            "e16",
            "android.widget.EditText",
            Some("Ada"),
            None,
            None,
            [37, 700, 1006, 120],
            false,
        );
        last_name_filled.hint = Some("Last name".to_string());

        let mut password_bare = make_drive_el(
            "e19",
            "android.widget.EditText",
            None,
            None,
            None,
            [37, 825, 1006, 169],
            false,
        );
        password_bare.password = Some(true);

        let mut password_with_hint = make_drive_el(
            "e20",
            "android.widget.EditText",
            Some(""),
            None,
            None,
            [37, 1020, 1006, 169],
            false,
        );
        password_with_hint.password = Some(true);
        password_with_hint.hint = Some("Password".to_string());

        let mut ios_secure = make_drive_el(
            "e21",
            "XCUIElementTypeSecureTextField",
            None,
            None,
            None,
            [20, 400, 350, 44],
            false,
        );
        ios_secure.password = Some(true);

        let screen = SnapshotScreen {
            seq: 1,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.example.login".to_string()),
            elements: vec![
                email_empty,
                last_name_filled,
                password_bare,
                password_with_hint,
                ios_secure,
            ],
            formatted: None,
        };

        let json = snapshot_to_json(&screen, true);
        let elems = json["elements"].as_array().expect("elements array");
        assert_eq!(elems.len(), 5);
        assert_eq!(elems[0]["hint"], "Email");
        assert!(elems[0].get("password").is_none());
        assert_eq!(elems[1]["hint"], "Last name");
        assert_eq!(elems[1]["text"], "Ada");
        assert_eq!(elems[2]["password"], true);
        assert!(elems[2].get("hint").is_none());
        assert_eq!(elems[3]["password"], true);
        assert_eq!(elems[3]["hint"], "Password");
        assert_eq!(elems[4]["role"], "password");
        assert_eq!(elems[4]["password"], true);

        let compact = format_snapshot_compact(&screen, true);
        assert!(compact.contains("[e15] input \"Email\"\n"), "{compact}");
        assert!(
            compact.contains("[e16] input \"Ada\" hint=\"Last name\""),
            "{compact}"
        );
        assert!(compact.contains("[e19] input password\n"), "{compact}");
        assert!(
            compact.contains("[e20] input hint=\"Password\" password"),
            "{compact}"
        );
        assert!(compact.contains("[e21] password"), "{compact}");
        assert!(!compact.contains("[e21] password password"), "{compact}");

        let markdown = format_snapshot_markdown(&screen, true);
        assert!(
            markdown.contains("- **[e19]** `input` `[password]`"),
            "{markdown}"
        );
        assert!(!markdown.contains("`password` `[password]`"), "{markdown}");
    }

    #[test]
    fn display_elements_preserves_scrollable_and_json_omits_it() {
        let mut wrapper = make_drive_el(
            "e0",
            "android.view.View",
            None,
            None,
            None,
            [0, 1152, 1080, 1128],
            false,
        );
        wrapper.scrollable = Some(true);
        let child = make_drive_el(
            "e1",
            "android.widget.Button",
            Some("Install"),
            None,
            None,
            [40, 1200, 300, 100],
            true,
        );
        let screen = SnapshotScreen {
            seq: 5,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some("com.android.vending".to_string()),
            elements: vec![wrapper, child],
            formatted: Some(
                "[1]<View /> \"Sheet\"  [0,1152][1080,2280]\n[2]<Button /> \"Install\"  [40,1200][340,1300]"
                    .to_string(),
            ),
        };
        let displayed: Vec<_> = display_elements(&screen, true).collect();
        assert_eq!(displayed.len(), 2);
        assert_eq!(displayed[0].text.as_deref(), Some("Sheet"));
        assert_eq!(displayed[0].scrollable, Some(true));
        assert_ne!(displayed[1].scrollable, Some(true));

        let json_out = snapshot_to_json(&screen, true);
        assert!(!json_out.to_string().contains("scrollable"));
    }
}
