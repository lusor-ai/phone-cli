//! Regression tests ensuring Android `scrollable` metadata is preserved across
//! Helper DEX and `uiautomator` XML capture, `SessionFile` persistence, and
//! cached scroll-container clamping for generic `android.view.View` containers.

use lusor_drivers::interact::{
    Frame, InteractBackend, InteractEngine, Point, RawScreen, SnapshotScreen,
};
use lusor_drivers::uiautomator::parse_uiautomator_snapshot;
use lusor_drivers::ScreenSize;
use lusor_format::Platform;
use phone_cli::android_dex::parse_dex_capture_to_raw_screen;
use phone_cli::backend::execute_engine_scroll;
use phone_cli::cli::{Direction, TargetPlatform};
use phone_cli::output::snapshot_to_json;
use phone_cli::session::{load_session_optional, save_session, PersistedSession};
use serde_json::json;

struct RecordingBackend {
    size: ScreenSize,
    swipes: Vec<(Point, Point, u32)>,
}

impl RecordingBackend {
    fn new(width: u32, height: u32) -> Self {
        Self {
            size: ScreenSize::new(width, height),
            swipes: Vec::new(),
        }
    }
}

impl InteractBackend for RecordingBackend {
    fn platform(&self) -> Platform {
        Platform::Android
    }

    fn read_screen(&mut self) -> Result<RawScreen, String> {
        Err("unexpected read_screen during cached-snapshot scroll test".to_string())
    }

    fn current_screen_size(&mut self) -> Option<ScreenSize> {
        Some(self.size)
    }

    fn tap(&mut self, _point: Point) -> Result<(), String> {
        Ok(())
    }

    fn type_text(&mut self, _text: &str, _clear: bool) -> Result<(), String> {
        Ok(())
    }

    fn set_value(&mut self, _frame: Frame, _value: &str) -> Result<(), String> {
        Ok(())
    }

    fn swipe(&mut self, start: Point, end: Point, duration_ms: u32) -> Result<(), String> {
        self.swipes.push((start, end, duration_ms));
        Ok(())
    }

    fn key(&mut self, _key: Option<&str>, _key_code: Option<u32>) -> Result<(), String> {
        Ok(())
    }

    fn back(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn home(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn recent(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn open_app(&mut self, _app: &str, _activity: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

fn snapshot_from_raw(seq: u64, raw: RawScreen) -> SnapshotScreen {
    SnapshotScreen {
        seq,
        size: raw.size,
        app: raw.app,
        elements: raw.elements,
        formatted: raw.formatted,
    }
}

fn engine_with_snapshot(snapshot: SnapshotScreen) -> InteractEngine<RecordingBackend> {
    let size = snapshot.size.unwrap_or(ScreenSize::new(1080, 2400));
    let mut engine = InteractEngine::new(RecordingBackend::new(size.width, size.height));
    engine.restore_persisted(snapshot.seq, Some(snapshot));
    engine
}

fn sample_dex_compose_header_over_list() -> serde_json::Value {
    json!({
        "package_name": "com.example.compose",
        "screen_dimensions": { "width": 1080, "height": 2400 },
        "nodes": [
            {
                "stable_id": "node_001",
                "class_name": "android.widget.TextView",
                "text": "Header",
                "bounds": { "left": 0, "top": 0, "right": 1080, "bottom": 672 },
                "depth": 0,
                "flags": { "enabled": true }
            },
            {
                "stable_id": "node_002",
                "class_name": "android.view.View",
                "bounds": { "left": 0, "top": 672, "right": 1080, "bottom": 2337 },
                "depth": 0,
                "flags": { "enabled": true, "scrollable": true }
            },
            {
                "stable_id": "node_003",
                "class_name": "android.widget.TextView",
                "text": "Item 1",
                "bounds": { "left": 48, "top": 720, "right": 900, "bottom": 820 },
                "depth": 1,
                "flags": { "enabled": true }
            }
        ]
    })
}

#[test]
fn dex_capture_scroll_up_clamps_below_fixed_header() {
    let capture = sample_dex_compose_header_over_list();
    let raw = parse_dex_capture_to_raw_screen(&capture).expect("parse dex capture");

    let snapshot = snapshot_from_raw(1, raw);
    let mut engine = engine_with_snapshot(snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Up, 0.6).expect("scroll up");

    let (start, end, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 672 });
    assert_eq!(end, Point { x: 540, y: 1920 });
    assert_eq!(out.json["scroll_container"], json!([0, 672, 1080, 1665]));
}

#[test]
fn uiautomator_xml_scroll_up_clamps_below_fixed_header() {
    let xml = r#"<hierarchy rotation="0">
      <node index="0" text="Header" class="android.widget.TextView" package="com.example.compose" enabled="true" bounds="[0,0][1080,672]" />
      <node index="1" class="android.view.View" package="com.example.compose" enabled="true" scrollable="true" bounds="[0,672][1080,2337]">
        <node index="0" text="Item 1" class="android.widget.TextView" package="com.example.compose" enabled="true" bounds="[48,720][900,820]" />
      </node>
    </hierarchy>"#;
    let raw = parse_uiautomator_snapshot(xml, Some(ScreenSize::new(1080, 2400)));

    let snapshot = snapshot_from_raw(1, raw);
    let mut engine = engine_with_snapshot(snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Up, 0.6).expect("scroll up");

    let (start, end, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 672 });
    assert_eq!(end, Point { x: 540, y: 1920 });
    assert_eq!(out.json["scroll_container"], json!([0, 672, 1080, 1665]));
}

#[test]
fn uiautomator_xml_scroll_down_clamps_above_sticky_footer() {
    let xml = r#"<hierarchy rotation="0">
      <node index="0" class="android.view.View" package="com.example.compose" enabled="true" scrollable="true" bounds="[0,240][1080,1800]">
        <node index="0" text="Item 1" class="android.widget.TextView" package="com.example.compose" enabled="true" bounds="[48,300][900,400]" />
      </node>
      <node index="1" text="Checkout" class="android.widget.Button" package="com.example.compose" enabled="true" clickable="true" bounds="[0,1800][1080,2400]" />
    </hierarchy>"#;
    let raw = parse_uiautomator_snapshot(xml, Some(ScreenSize::new(1080, 2400)));

    let snapshot = snapshot_from_raw(1, raw);
    let mut engine = engine_with_snapshot(snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Down, 0.6).expect("scroll down");

    let (start, end, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 1799 });
    assert_eq!(end, Point { x: 540, y: 480 });
    assert_eq!(out.json["scroll_container"], json!([0, 240, 1080, 1560]));
}

#[test]
fn session_file_roundtrip_preserves_scrollable_for_scroll_up() {
    let dir = tempfile::tempdir().expect("tempdir");
    let raw = parse_dex_capture_to_raw_screen(&sample_dex_compose_header_over_list())
        .expect("parse dex capture");
    let snapshot = snapshot_from_raw(1, raw);
    let session = PersistedSession {
        key: "repro".to_string(),
        platform: TargetPlatform::Android,
        device: "test-serial".to_string(),
        endpoint: None,
        cloud: false,
        cloud_task_id: None,
        seq: 1,
        snapshot: Some(snapshot),
        last_observed: None,
        actions_since_observed: None,
    };
    save_session(dir.path(), &session).expect("save session");

    let loaded = load_session_optional(dir.path(), "repro")
        .expect("load session")
        .expect("session present");
    let reloaded_snapshot = loaded.snapshot.expect("snapshot present");
    let mut engine = engine_with_snapshot(reloaded_snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Up, 0.6).expect("scroll up");

    let (start, _, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 672 });
    assert_eq!(out.json["scroll_container"], json!([0, 672, 1080, 1665]));
}

#[test]
fn control_classic_recyclerview_scroll_up_clamps_by_class_name() {
    let xml = r#"<hierarchy rotation="0">
      <node index="0" text="Header" class="android.widget.TextView" package="com.example.views" enabled="true" bounds="[0,0][1080,672]" />
      <node index="1" class="androidx.recyclerview.widget.RecyclerView" package="com.example.views" enabled="true" scrollable="false" bounds="[0,672][1080,2337]">
        <node index="0" text="Item 1" class="android.widget.TextView" package="com.example.views" enabled="true" bounds="[48,720][900,820]" />
      </node>
    </hierarchy>"#;
    let raw = parse_uiautomator_snapshot(xml, Some(ScreenSize::new(1080, 2400)));
    assert_ne!(
        raw.elements[1].scrollable,
        Some(true),
        "control test must verify class-name fallback without scrollable=true metadata"
    );

    let snapshot = snapshot_from_raw(1, raw);
    let mut engine = engine_with_snapshot(snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Up, 0.6).expect("scroll up");

    let (start, end, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 672 });
    assert_eq!(end, Point { x: 540, y: 1920 });
    assert_eq!(out.json["scroll_container"], json!([0, 672, 1080, 1665]));
}

/// Minimal sanitized multi-window XML fixture modeled verbatim on a real Android 13
/// (Samsung Galaxy M32, `1080x2400`) Google Play Store Google Calculator details half-sheet.
const GALAXY_M32_PLAY_STORE_CALC_SHEET_XML: &str = r#"<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>
<displays>
  <display id="0">
    <window title="" bounds="[0,397][42,739]" active="false" id="625" layer="2" type="TYPE_SYSTEM">
      <hierarchy rotation="0" />
    </window>
    <window title="Status bar" bounds="[0,0][1080,78]" active="false" id="636" layer="1" type="TYPE_SYSTEM">
      <hierarchy rotation="0" />
    </window>
    <window title="Google Play Store" bounds="[0,0][1080,2400]" active="true" id="626" layer="0" type="TYPE_APPLICATION">
      <hierarchy rotation="0">
        <node index="0" class="android.widget.FrameLayout" package="com.android.vending" enabled="true" bounds="[0,0][1080,2280]">
          <node index="0" class="androidx.compose.ui.platform.ComposeView" package="com.android.vending" resource-id="com.android.vending:id/0_resource_name_obfuscated" enabled="true" bounds="[0,0][1080,2280]">
            <node index="0" class="android.view.View" package="com.android.vending" content-desc="Close sheet" clickable="true" enabled="true" scrollable="false" bounds="[0,78][1080,991]" />
            <node index="1" class="android.view.View" package="com.android.vending" enabled="true" scrollable="false" bounds="[0,991][1080,2280]">
              <node index="0" class="android.view.View" package="com.android.vending" enabled="true" scrollable="true" bounds="[0,1152][1080,2280]">
                <node index="0" class="android.view.View" package="com.android.vending" enabled="true" scrollable="true" bounds="[0,1152][1080,1302]">
                  <node index="0" class="android.view.View" package="com.android.vending" content-desc="Screenshot 1 of 5" clickable="true" enabled="true" scrollable="false" bounds="[74,1152][307,1296]" />
                </node>
                <node index="1" class="android.widget.TextView" package="com.android.vending" text="About this app" enabled="true" scrollable="false" bounds="[68,1381][409,1449]" />
                <node index="2" class="android.widget.TextView" package="com.android.vending" text="A simple calculator utility for Android" enabled="true" scrollable="false" bounds="[68,1494][717,1551]" />
              </node>
            </node>
          </node>
        </node>
      </hierarchy>
    </window>
  </display>
</displays>"#;

#[test]
fn real_device_play_store_calculator_sheet_clamps_scroll_up() {
    let raw = parse_uiautomator_snapshot(
        GALAXY_M32_PLAY_STORE_CALC_SHEET_XML,
        Some(ScreenSize::new(1080, 2400)),
    );
    let formatted = raw.formatted.as_deref().unwrap_or("<none>");
    assert!(
        !formatted.contains("scrollable=true"),
        "default formatted tree must stay unchanged without scrollable=true: {formatted}"
    );
    let sheet_el = raw
        .elements
        .iter()
        .find(|el| el.frame == [0, 1152, 1080, 1128])
        .expect("sheet scroll container present");
    assert_eq!(sheet_el.scrollable, Some(true));

    let snapshot = snapshot_from_raw(1, raw);
    let public_json = snapshot_to_json(&snapshot, true);
    assert!(
        !public_json.to_string().contains("scrollable"),
        "public snapshot JSON schema must omit scrollable: {public_json}"
    );

    let mut engine = engine_with_snapshot(snapshot);
    let out = execute_engine_scroll(&mut engine, Direction::Up, 0.6).expect("scroll up");

    let (start, end, _) = engine.backend().swipes[0];
    assert_eq!(start, Point { x: 540, y: 1152 });
    assert_eq!(end, Point { x: 540, y: 1920 });
    assert_eq!(out.json["scroll_container"], json!([0, 1152, 1080, 1128]));
}
