//! Snapshot diff against the last observation the session recorded.
//!
//! `phone snapshot --diff` compares the fresh tree with [`crate::session::PersistedSession::last_observed`]
//! and does not read the device a second time. Clock ticks and status-bar chrome reuse the
//! continuity rules in `lusor_drivers::interact`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use lusor_drivers::interact::{
    is_continuity_noise_element, same_label_ignoring_clocks, InteractElement, SnapshotScreen,
};
use lusor_drivers::uiautomator::ScreenSize;
use lusor_format::{trim_js_whitespace, Platform};
use serde_json::{json, Map, Value};

use crate::cli::OutputFormat;
use crate::output::CommandOutput;

const FRAME_TOLERANCE_PX: i64 = 2;
const SCROLL_OFFSET_TOLERANCE_PX: i64 = 4;
const MIN_SCROLL_MATCHES: usize = 3;

/// One added, removed, changed, or moved element in a snapshot diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffElement {
    /// Snapshot ref when known.
    pub r#ref: Option<String>,
    /// Previous snapshot ref when this row is a match.
    pub old_ref: Option<String>,
    /// Short role derived from the class name.
    pub role: String,
    /// Semantic label, if any.
    pub label: Option<String>,
    /// Previous label when the text or description changed.
    pub previous_label: Option<String>,
    /// Horizontal shift in pixels for a moved element.
    pub dx: Option<i32>,
    /// Vertical shift in pixels for a moved element.
    pub dy: Option<i32>,
}

/// Detected uniform shift of most matching elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollShift {
    /// Horizontal offset shared by most matches.
    pub dx: i32,
    /// Vertical offset shared by most matches.
    pub dy: i32,
}

/// Result of comparing two snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    /// `false` when this session has no earlier snapshot to compare against.
    pub baseline: bool,
    /// `true` when the foreground app or any non-noise element changed.
    pub changed: bool,
    /// Whether the foreground app or package changed.
    pub app_changed: bool,
    /// Current foreground app or package.
    pub app: Option<String>,
    /// Previous foreground app or package.
    pub previous_app: Option<String>,
    /// Elements present now that were not in the baseline.
    pub added: Vec<DiffElement>,
    /// Elements present in the baseline that are gone now.
    pub removed: Vec<DiffElement>,
    /// Matched elements whose text or state changed.
    pub changed_elements: Vec<DiffElement>,
    /// Matched elements that kept their content but moved.
    pub moved: Vec<DiffElement>,
    /// Old ref to new ref for every matched pair.
    pub refs: BTreeMap<String, String>,
    /// Uniform shift when most matches moved together.
    pub scroll: Option<ScrollShift>,
    /// Actions recorded since the baseline observation.
    pub actions: Vec<String>,
}

impl SnapshotDiff {
    /// Diff reported when the session has no earlier observation.
    #[must_use]
    pub fn no_baseline(current: &SnapshotScreen, actions: Vec<String>) -> Self {
        Self {
            baseline: false,
            changed: false,
            app_changed: false,
            app: current.app.clone(),
            previous_app: None,
            added: Vec::new(),
            removed: Vec::new(),
            changed_elements: Vec::new(),
            moved: Vec::new(),
            refs: BTreeMap::new(),
            scroll: None,
            actions,
        }
    }
}

/// Compares `current` with `previous`, ignoring clock ticks and status-bar noise.
#[must_use]
pub fn diff_snapshots(
    previous: Option<&SnapshotScreen>,
    current: &SnapshotScreen,
    platform: Option<Platform>,
    actions: Vec<String>,
) -> SnapshotDiff {
    let Some(previous) = previous else {
        return SnapshotDiff::no_baseline(current, actions);
    };

    let prev_elems = visible_elements(previous, platform);
    let curr_elems = visible_elements(current, platform);
    let matches = match_elements(&prev_elems, &curr_elems);

    let mut used_prev = vec![false; prev_elems.len()];
    let mut used_curr = vec![false; curr_elems.len()];
    let mut refs = BTreeMap::new();
    let mut changed_elements = Vec::new();
    let mut moved = Vec::new();
    let mut offsets: Vec<(i32, i32)> = Vec::new();

    for (pi, ci) in matches {
        used_prev[pi] = true;
        used_curr[ci] = true;
        let old = prev_elems[pi];
        let new = curr_elems[ci];
        if let (Some(old_ref), Some(new_ref)) = (element_ref(old), element_ref(new)) {
            refs.insert(old_ref, new_ref);
        }
        let content_changed = element_content_changed(old, new);
        let size_changed = frame_size_changed(old.frame, new.frame);
        let (dx, dy) = frame_offset(old.frame, new.frame);
        let frame_moved = dx.abs() > FRAME_TOLERANCE_PX || dy.abs() > FRAME_TOLERANCE_PX;
        if frame_moved {
            offsets.push((
                i32::try_from(dx).unwrap_or(0),
                i32::try_from(dy).unwrap_or(0),
            ));
        } else {
            offsets.push((0, 0));
        }
        if content_changed || size_changed {
            changed_elements.push(DiffElement {
                r#ref: element_ref(new),
                old_ref: element_ref(old),
                role: short_role(&new.class),
                label: element_label(new),
                previous_label: element_label(old),
                dx: None,
                dy: None,
            });
        } else if frame_moved {
            moved.push(DiffElement {
                r#ref: element_ref(new),
                old_ref: element_ref(old),
                role: short_role(&new.class),
                label: element_label(new),
                previous_label: None,
                dx: i32::try_from(dx).ok(),
                dy: i32::try_from(dy).ok(),
            });
        }
    }

    let mut added = Vec::new();
    for (idx, el) in curr_elems.iter().enumerate() {
        if !used_curr[idx] {
            added.push(summary_element(el));
        }
    }
    let mut removed = Vec::new();
    for (idx, el) in prev_elems.iter().enumerate() {
        if !used_prev[idx] {
            removed.push(summary_element(el));
        }
    }

    let app_changed = previous.app != current.app;
    let scroll = detect_scroll_shift(&offsets);
    let changed = app_changed
        || !added.is_empty()
        || !removed.is_empty()
        || !changed_elements.is_empty()
        || !moved.is_empty();

    SnapshotDiff {
        baseline: true,
        changed,
        app_changed,
        app: current.app.clone(),
        previous_app: previous.app.clone(),
        added,
        removed,
        changed_elements,
        moved,
        refs,
        scroll,
        actions,
    }
}

/// Appends a snapshot diff to compact, markdown, or JSON output.
pub fn attach_diff_output(out: &mut CommandOutput, diff: &SnapshotDiff, format: OutputFormat) {
    if let Value::Object(map) = &mut out.json {
        map.insert("diff".to_string(), diff_to_json(diff));
    }
    let block = match format {
        OutputFormat::Markdown => format_diff_markdown(diff),
        OutputFormat::Compact | OutputFormat::Json => format_diff_compact(diff),
    };
    if !out.text.is_empty() {
        out.text.push('\n');
    }
    out.text.push_str(&block);
}

fn visible_elements(screen: &SnapshotScreen, platform: Option<Platform>) -> Vec<&InteractElement> {
    let size = screen.size.unwrap_or(ScreenSize::new(0, 0));
    screen
        .elements
        .iter()
        .filter(|el| {
            platform.is_none_or(|plat| {
                size.width == 0 || size.height == 0 || !is_continuity_noise_element(plat, el, size)
            })
        })
        .collect()
}

fn match_elements(prev: &[&InteractElement], curr: &[&InteractElement]) -> Vec<(usize, usize)> {
    let mut used_prev = vec![false; prev.len()];
    let mut used_curr = vec![false; curr.len()];
    let mut pairs = Vec::new();

    match_pass(
        prev,
        curr,
        &mut used_prev,
        &mut used_curr,
        &mut pairs,
        |a, b| ids_match(a, b) && classes_match(a, b),
    );
    match_pass(
        prev,
        curr,
        &mut used_prev,
        &mut used_curr,
        &mut pairs,
        |a, b| classes_match(a, b) && labels_match(a, b) && labels_present(a) && labels_present(b),
    );
    match_pass(
        prev,
        curr,
        &mut used_prev,
        &mut used_curr,
        &mut pairs,
        |a, b| classes_match(a, b) && labels_match(a, b),
    );
    match_nearest(prev, curr, &mut used_prev, &mut used_curr, &mut pairs);
    pairs
}

fn match_pass(
    prev: &[&InteractElement],
    curr: &[&InteractElement],
    used_prev: &mut [bool],
    used_curr: &mut [bool],
    pairs: &mut Vec<(usize, usize)>,
    matches: impl Fn(&InteractElement, &InteractElement) -> bool,
) {
    for (pi, old) in prev.iter().enumerate() {
        if used_prev[pi] {
            continue;
        }
        let mut best: Option<(usize, i64)> = None;
        for (ci, new) in curr.iter().enumerate() {
            if used_curr[ci] || !matches(old, new) {
                continue;
            }
            let dist = frame_l1(old.frame, new.frame);
            if best.is_none_or(|(_, best_dist)| dist < best_dist) {
                best = Some((ci, dist));
            }
        }
        if let Some((ci, _)) = best {
            used_prev[pi] = true;
            used_curr[ci] = true;
            pairs.push((pi, ci));
        }
    }
}

fn match_nearest(
    prev: &[&InteractElement],
    curr: &[&InteractElement],
    used_prev: &mut [bool],
    used_curr: &mut [bool],
    pairs: &mut Vec<(usize, usize)>,
) {
    for (pi, old) in prev.iter().enumerate() {
        if used_prev[pi] {
            continue;
        }
        let mut best: Option<(usize, i64)> = None;
        for (ci, new) in curr.iter().enumerate() {
            if used_curr[ci] || !classes_match(old, new) {
                continue;
            }
            if labels_present(old) && labels_present(new) && !labels_match(old, new) {
                continue;
            }
            let dist = frame_l1(old.frame, new.frame);
            if dist > 80 {
                continue;
            }
            if best.is_none_or(|(_, best_dist)| dist < best_dist) {
                best = Some((ci, dist));
            }
        }
        if let Some((ci, _)) = best {
            used_prev[pi] = true;
            used_curr[ci] = true;
            pairs.push((pi, ci));
        }
    }
}

fn ids_match(a: &InteractElement, b: &InteractElement) -> bool {
    match (nonempty(a.id.as_deref()), nonempty(b.id.as_deref())) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn classes_match(a: &InteractElement, b: &InteractElement) -> bool {
    a.class == b.class
}

fn labels_present(el: &InteractElement) -> bool {
    element_label(el).is_some()
}

fn labels_match(a: &InteractElement, b: &InteractElement) -> bool {
    same_label_ignoring_clocks(a.text.as_deref(), b.text.as_deref())
        && same_label_ignoring_clocks(a.desc.as_deref(), b.desc.as_deref())
        && same_label_ignoring_clocks(a.value.as_deref(), b.value.as_deref())
}

fn element_content_changed(a: &InteractElement, b: &InteractElement) -> bool {
    !labels_match(a, b)
        || a.checked.unwrap_or(false) != b.checked.unwrap_or(false)
        || a.selected.unwrap_or(false) != b.selected.unwrap_or(false)
        || a.disabled.unwrap_or(false) != b.disabled.unwrap_or(false)
        || a.focused.unwrap_or(false) != b.focused.unwrap_or(false)
}

fn detect_scroll_shift(offsets: &[(i32, i32)]) -> Option<ScrollShift> {
    if offsets.len() < MIN_SCROLL_MATCHES {
        return None;
    }
    let mut counts: HashMap<(i32, i32), usize> = HashMap::new();
    for &(dx, dy) in offsets {
        if dx == 0 && dy == 0 {
            continue;
        }
        *counts.entry((dx, dy)).or_insert(0) += 1;
    }
    let ((dx, dy), _) = counts.into_iter().max_by_key(|(_, n)| *n)?;
    let clustered = offsets
        .iter()
        .filter(|(ox, oy)| {
            i64::from(*ox - dx).abs() <= SCROLL_OFFSET_TOLERANCE_PX
                && i64::from(*oy - dy).abs() <= SCROLL_OFFSET_TOLERANCE_PX
                && (*ox != 0 || *oy != 0)
        })
        .count();
    (clustered >= MIN_SCROLL_MATCHES && clustered * 2 > offsets.len())
        .then_some(ScrollShift { dx, dy })
}

fn summary_element(el: &InteractElement) -> DiffElement {
    DiffElement {
        r#ref: element_ref(el),
        old_ref: None,
        role: short_role(&el.class),
        label: element_label(el),
        previous_label: None,
        dx: None,
        dy: None,
    }
}

fn element_ref(el: &InteractElement) -> Option<String> {
    el.r#ref.clone()
}

fn element_label(el: &InteractElement) -> Option<String> {
    el.semantic_label()
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(trim_js_whitespace).filter(|s| !s.is_empty())
}

fn short_role(class: &str) -> String {
    let trimmed = class.rsplit('.').next().unwrap_or(class);
    trimmed
        .trim_start_matches("XCUIElementType")
        .to_ascii_lowercase()
}

fn frame_offset(a: [i32; 4], b: [i32; 4]) -> (i64, i64) {
    (
        i64::from(b[0]) - i64::from(a[0]),
        i64::from(b[1]) - i64::from(a[1]),
    )
}

fn frame_size_changed(a: [i32; 4], b: [i32; 4]) -> bool {
    (i64::from(b[2]) - i64::from(a[2])).abs() > FRAME_TOLERANCE_PX
        || (i64::from(b[3]) - i64::from(a[3])).abs() > FRAME_TOLERANCE_PX
}

fn frame_l1(a: [i32; 4], b: [i32; 4]) -> i64 {
    (0..4)
        .map(|k| (i64::from(a[k]) - i64::from(b[k])).abs())
        .sum()
}

fn diff_to_json(diff: &SnapshotDiff) -> Value {
    let mut map = Map::new();
    map.insert("baseline".to_string(), json!(diff.baseline));
    map.insert("changed".to_string(), json!(diff.changed));
    map.insert("appChanged".to_string(), json!(diff.app_changed));
    if let Some(app) = &diff.app {
        map.insert("app".to_string(), json!(app));
    }
    if let Some(app) = &diff.previous_app {
        map.insert("previousApp".to_string(), json!(app));
    }
    if !diff.baseline {
        map.insert("message".to_string(), json!("no baseline"));
    }
    map.insert("added".to_string(), json_elements(&diff.added));
    map.insert("removed".to_string(), json_elements(&diff.removed));
    map.insert(
        "changedElements".to_string(),
        json_elements(&diff.changed_elements),
    );
    map.insert("moved".to_string(), json_elements(&diff.moved));
    map.insert("refs".to_string(), json!(diff.refs));
    if let Some(scroll) = diff.scroll {
        map.insert(
            "scroll".to_string(),
            json!({ "dx": scroll.dx, "dy": scroll.dy }),
        );
    }
    if !diff.actions.is_empty() {
        map.insert("actions".to_string(), json!(diff.actions));
    }
    Value::Object(map)
}

fn json_elements(items: &[DiffElement]) -> Value {
    Value::Array(items.iter().map(json_element).collect())
}

fn json_element(item: &DiffElement) -> Value {
    let mut map = Map::new();
    if let Some(r) = &item.r#ref {
        map.insert("ref".to_string(), json!(r));
    }
    if let Some(r) = &item.old_ref {
        map.insert("oldRef".to_string(), json!(r));
    }
    map.insert("role".to_string(), json!(item.role));
    if let Some(label) = &item.label {
        map.insert("text".to_string(), json!(label));
    }
    if let Some(label) = &item.previous_label {
        map.insert("previousText".to_string(), json!(label));
    }
    if let Some(dx) = item.dx {
        map.insert("dx".to_string(), json!(dx));
    }
    if let Some(dy) = item.dy {
        map.insert("dy".to_string(), json!(dy));
    }
    Value::Object(map)
}

fn format_diff_compact(diff: &SnapshotDiff) -> String {
    if !diff.baseline {
        return "diff none".to_string();
    }
    if !diff.changed {
        return "diff same".to_string();
    }
    let mut out = String::from("diff changed");
    if diff.app_changed {
        let from = diff.previous_app.as_deref().unwrap_or("?");
        let to = diff.app.as_deref().unwrap_or("?");
        let _ = write!(out, " app {from}->{to}");
    }
    if !diff.added.is_empty() {
        let _ = write!(out, " +{}", diff.added.len());
    }
    if !diff.removed.is_empty() {
        let _ = write!(out, " -{}", diff.removed.len());
    }
    if !diff.changed_elements.is_empty() {
        let _ = write!(out, " ~{}", diff.changed_elements.len());
    }
    if !diff.moved.is_empty() {
        let _ = write!(out, " >{}", diff.moved.len());
    }
    if let Some(scroll) = diff.scroll {
        let _ = write!(out, " scroll {},{}", scroll.dx, scroll.dy);
    }
    out
}

fn format_diff_markdown(diff: &SnapshotDiff) -> String {
    if !diff.baseline {
        return "## Diff\n\nNo baseline snapshot in this session.".to_string();
    }
    if !diff.changed {
        return "## Diff\n\nNo change since the last snapshot.".to_string();
    }
    let mut out = String::from("## Diff\n");
    if diff.app_changed {
        let from = diff.previous_app.as_deref().unwrap_or("?");
        let to = diff.app.as_deref().unwrap_or("?");
        let _ = write!(out, "\nApp changed from `{from}` to `{to}`.\n");
    }
    push_md_list(&mut out, "Added", &diff.added);
    push_md_list(&mut out, "Removed", &diff.removed);
    push_md_list(&mut out, "Changed", &diff.changed_elements);
    push_md_list(&mut out, "Moved", &diff.moved);
    if let Some(scroll) = diff.scroll {
        let _ = write!(out, "\nScroll shift `{},{}`.\n", scroll.dx, scroll.dy);
    }
    out
}

fn push_md_list(out: &mut String, title: &str, items: &[DiffElement]) {
    if items.is_empty() {
        return;
    }
    let _ = write!(out, "\n### {title}\n");
    for item in items {
        let r = item.r#ref.as_deref().unwrap_or("?");
        let label = item.label.as_deref().unwrap_or("");
        let _ = write!(out, "\n- `{r}` {} {label}", item.role);
        if let Some(prev) = &item.previous_label {
            let _ = write!(out, " (was {prev})");
        }
        if let (Some(dx), Some(dy)) = (item.dx, item.dy) {
            let _ = write!(out, " ({dx},{dy})");
        }
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use lusor_drivers::interact::InteractElement;

    fn el(
        r#ref: &str,
        class: &str,
        text: &str,
        id: Option<&str>,
        frame: [i32; 4],
    ) -> InteractElement {
        InteractElement {
            r#ref: Some(r#ref.to_string()),
            frame,
            text: (!text.is_empty()).then(|| text.to_string()),
            desc: None,
            id: id.map(ToString::to_string),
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
            clickable: true,
        }
    }

    fn screen(seq: u64, app: &str, elements: Vec<InteractElement>) -> SnapshotScreen {
        SnapshotScreen {
            seq,
            size: Some(ScreenSize::new(1080, 2400)),
            app: Some(app.to_string()),
            elements,
            formatted: None,
        }
    }

    #[test]
    fn first_snapshot_reports_no_baseline() {
        let current = screen(
            1,
            "com.example",
            vec![el(
                "e0",
                "android.widget.Button",
                "Go",
                None,
                [0, 100, 80, 40],
            )],
        );
        let diff = diff_snapshots(None, &current, Some(Platform::Android), Vec::new());
        assert!(!diff.baseline);
        assert!(!diff.changed);
        assert_eq!(format_diff_compact(&diff), "diff none");
    }

    #[test]
    fn detects_added_removed_changed_and_moved() {
        let previous = screen(
            1,
            "com.example",
            vec![
                el(
                    "e0",
                    "android.widget.Button",
                    "Keep",
                    Some("id/keep"),
                    [10, 200, 80, 40],
                ),
                el(
                    "e1",
                    "android.widget.TextView",
                    "Old",
                    Some("id/old"),
                    [10, 260, 80, 40],
                ),
                el(
                    "e2",
                    "android.widget.EditText",
                    "natgeo",
                    Some("id/q"),
                    [10, 320, 200, 40],
                ),
                el(
                    "e3",
                    "android.widget.Button",
                    "Move",
                    Some("id/move"),
                    [10, 400, 80, 40],
                ),
            ],
        );
        let current = screen(
            2,
            "com.example",
            vec![
                el(
                    "e0",
                    "android.widget.Button",
                    "Keep",
                    Some("id/keep"),
                    [10, 200, 80, 40],
                ),
                el(
                    "e1",
                    "android.widget.EditText",
                    "nat Geo",
                    Some("id/q"),
                    [10, 320, 200, 40],
                ),
                el(
                    "e2",
                    "android.widget.Button",
                    "Move",
                    Some("id/move"),
                    [10, 520, 80, 40],
                ),
                el(
                    "e3",
                    "android.widget.Button",
                    "New",
                    Some("id/new"),
                    [10, 600, 80, 40],
                ),
            ],
        );
        let diff = diff_snapshots(
            Some(&previous),
            &current,
            Some(Platform::Android),
            vec!["tap".to_string()],
        );
        assert!(diff.changed);
        assert_eq!(diff.added.len(), 1);
        assert_eq!(diff.removed.len(), 1);
        assert_eq!(diff.changed_elements.len(), 1);
        assert_eq!(diff.moved.len(), 1);
        assert_eq!(diff.refs.get("e0").map(String::as_str), Some("e0"));
        assert_eq!(diff.refs.get("e2").map(String::as_str), Some("e1"));
        assert_eq!(diff.actions, vec!["tap".to_string()]);
    }

    #[test]
    fn detects_scroll_shift_when_most_matches_share_an_offset() {
        let previous = screen(
            1,
            "com.expedia",
            vec![
                el(
                    "e0",
                    "android.widget.TextView",
                    "Header",
                    Some("id/h"),
                    [0, 80, 200, 40],
                ),
                el(
                    "e1",
                    "android.widget.TextView",
                    "Hotel A",
                    Some("id/a"),
                    [0, 700, 200, 80],
                ),
                el(
                    "e2",
                    "android.widget.TextView",
                    "Hotel B",
                    Some("id/b"),
                    [0, 800, 200, 80],
                ),
                el(
                    "e3",
                    "android.widget.TextView",
                    "Hotel C",
                    Some("id/c"),
                    [0, 900, 200, 80],
                ),
                el(
                    "e4",
                    "android.widget.TextView",
                    "Hotel D",
                    Some("id/d"),
                    [0, 1000, 200, 80],
                ),
            ],
        );
        let current = screen(
            2,
            "com.expedia",
            vec![
                el(
                    "e0",
                    "android.widget.TextView",
                    "Header",
                    Some("id/h"),
                    [0, 80, 200, 40],
                ),
                el(
                    "e1",
                    "android.widget.TextView",
                    "Hotel A",
                    Some("id/a"),
                    [0, 460, 200, 80],
                ),
                el(
                    "e2",
                    "android.widget.TextView",
                    "Hotel B",
                    Some("id/b"),
                    [0, 560, 200, 80],
                ),
                el(
                    "e3",
                    "android.widget.TextView",
                    "Hotel C",
                    Some("id/c"),
                    [0, 660, 200, 80],
                ),
                el(
                    "e4",
                    "android.widget.TextView",
                    "Hotel D",
                    Some("id/d"),
                    [0, 760, 200, 80],
                ),
            ],
        );
        let diff = diff_snapshots(
            Some(&previous),
            &current,
            Some(Platform::Android),
            Vec::new(),
        );
        assert!(diff.changed);
        assert_eq!(diff.scroll, Some(ScrollShift { dx: 0, dy: -240 }));
        assert!(format_diff_compact(&diff).contains("scroll 0,-240"));
    }

    #[test]
    fn ignores_clock_ticks_and_status_bar_noise() {
        let mut clock_old = el(
            "e0",
            "android.widget.TextView",
            "0:12",
            Some("id/timer"),
            [40, 400, 80, 40],
        );
        clock_old.clickable = false;
        let mut clock_new = clock_old.clone();
        clock_new.r#ref = Some("e0".to_string());
        clock_new.text = Some("0:13".to_string());

        let mut bar = el(
            "e1",
            "android.view.View",
            "",
            Some("android:id/statusBarBackground"),
            [0, 0, 1080, 48],
        );
        bar.clickable = false;
        bar.checked = Some(false);
        bar.selected = Some(false);

        let keep = el(
            "e2",
            "android.widget.Button",
            "Save",
            Some("id/save"),
            [40, 500, 120, 48],
        );
        let previous = screen(1, "com.example", vec![clock_old, bar.clone(), keep.clone()]);
        let mut keep_new = keep;
        keep_new.r#ref = Some("e2".to_string());
        let current = screen(2, "com.example", vec![clock_new, bar, keep_new]);
        let diff = diff_snapshots(
            Some(&previous),
            &current,
            Some(Platform::Android),
            Vec::new(),
        );
        assert!(!diff.changed, "{diff:?}");
        assert_eq!(format_diff_compact(&diff), "diff same");
    }

    #[test]
    fn reports_foreground_app_switch() {
        let previous = screen(
            1,
            "com.linkedin.android",
            vec![el(
                "e0",
                "android.widget.Button",
                "Messaging",
                None,
                [10, 80, 80, 40],
            )],
        );
        let current = screen(
            2,
            "com.android.settings",
            vec![el(
                "e0",
                "android.widget.TextView",
                "Developer options",
                None,
                [10, 80, 200, 40],
            )],
        );
        let diff = diff_snapshots(
            Some(&previous),
            &current,
            Some(Platform::Android),
            Vec::new(),
        );
        assert!(diff.changed);
        assert!(diff.app_changed);
        assert!(format_diff_compact(&diff).contains("com.linkedin.android->com.android.settings"));
    }

    #[test]
    fn detects_in_place_element_resize_beyond_frame_tolerance() {
        let base = screen(
            1,
            "com.example",
            vec![el(
                "e0",
                "android.view.ViewGroup",
                "Details",
                Some("id/details_card"),
                [20, 200, 400, 80],
            )],
        );
        let jitter = screen(
            2,
            "com.example",
            vec![el(
                "e0",
                "android.view.ViewGroup",
                "Details",
                Some("id/details_card"),
                [20, 200, 402, 79],
            )],
        );
        let diff_jitter = diff_snapshots(Some(&base), &jitter, Some(Platform::Android), Vec::new());
        assert!(!diff_jitter.changed, "{diff_jitter:?}");

        let expanded = screen(
            3,
            "com.example",
            vec![el(
                "e0",
                "android.view.ViewGroup",
                "Details",
                Some("id/details_card"),
                [20, 200, 400, 240],
            )],
        );
        let diff_expanded =
            diff_snapshots(Some(&base), &expanded, Some(Platform::Android), Vec::new());
        assert!(diff_expanded.changed, "{diff_expanded:?}");
        assert_eq!(diff_expanded.changed_elements.len(), 1);
        assert!(diff_expanded.moved.is_empty());
        assert_eq!(format_diff_compact(&diff_expanded), "diff changed ~1");
    }
}
