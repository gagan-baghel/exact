//! Authored alpha, inherited pointer gates, disabled ink and content-position snapping.
#[path = "hourly/mod.rs"]
mod hourly;
#[path = "appearance/solid_direct_corner_radius.rs"]
mod solid_direct_corner_radius;
use exact_apple_tool::{
    build::{self, Options},
    root,
    simulator::Simulator,
    Result,
};
use std::{fs, path::PathBuf};

fn appearance_lease() -> Result<fs::File> {
    let directory = build::product_directory("appearance");
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join("fixture.lock"))
        .map_err(|error| error.to_string())?;
    file.lock().map_err(|error| error.to_string())?;
    Ok(file)
}

// The shared fixture also runs on hosts that refuse scroll-snap-stop.
const PAGING_FIXTURE: &str = concat!(
    include_str!("../../../apps/apple-appearance/app.contract"),
    r#"      scroll width=100 height=40 flex-shrink=0 scroll-snap-type="x mandatory" overflow-x="auto" overflow-y="hidden":
        row width=500 height=40:
          for i in range(5) key=i:
            column width=100 height=40 flex-shrink=0 scroll-snap-align="start" scroll-snap-stop=(stage == 0 || (stage == 1 && (i == 1 || i == 3)) ? "always" : "normal")
"#
);

#[test]
fn appearance_fixture_retires_the_four_style_refusals() {
    for plan in [
        contract::compile_path(&root().join("apps/apple-appearance/app.contract")).unwrap(),
        contract::compile(PAGING_FIXTURE).unwrap(),
    ] {
        assert!(exact_apple_tool::selection::appearance_effects(&plan));
        assert!(exact_apple_tool::selection::style_refusals(&plan).is_empty());
    }
}
#[test]
#[ignore = "compares UIKit appearance and snap delegates on an owned simulator"]
fn authored_appearance_matches_native_controls_and_refuses_mutations() -> Result<()> {
    let _lease = appearance_lease()?;
    hourly::catalogue(true)?;
    let path = appearance_source(PAGING_FIXTURE)?;
    let cases = [
        ("control", ""),
        ("css-alpha", "stage 0 alpha"),
        ("css-alpha-hit", "stage 0 opacity changes hit testing"),
        ("css-pointer", "stage 0 parent pointer gate"),
        ("css-pointer-auto", "stage 0 auto restores interaction"),
        ("css-disabled-dims", "stage 0 disabled alpha"),
        (
            "css-disabled-requires-button",
            "stage 0 disabled control missing",
        ),
        ("css-snap", "stage 0 snap at"),
    ];
    let mut device = Simulator::named(&format!("native-appearance-{}", std::process::id()))?;
    let result = (|| -> Result<()> {
        for (development, flavor, cases) in [
            (false, "release", &cases[..1]),
            (true, "development", &cases[..]),
        ] {
            let product = build::build_app_from(
                Options {
                    simulator: true,
                    development,
                    reference: false,
                },
                "apple-appearance",
                &path,
            )?;
            device.install(&product)?;
            for &(seed, expected) in cases {
                let path = device.documents(&product)?.join("appearance.json");
                let _ = fs::remove_file(path);
                let pid =
                    device.start(&product, &["--appearance-suite", "--applier-seed", seed])?;
                let row = device.tree(&product, "appearance.json", pid);
                device.stop(pid)?;
                let row = row?;
                let failures = row["failures"].as_array().ok_or("missing failures")?;
                eprintln!(
                    "{flavor} {seed}: {} comparisons; {} refusals: {failures:?}",
                    row["comparisons"],
                    failures.len()
                );
                if seed == "css-snap" {
                    for destination in [100, 300] {
                        let wrong = format!("stage 0 page at {destination}.0 expected 200.0");
                        assert!(failures.iter().any(|failure| failure == &wrong), "{row}");
                    }
                    for stop in [100, 200] {
                        let wrong = format!("stage 0 interrupted flick advances past {stop}.0");
                        assert!(failures.iter().any(|failure| failure == &wrong), "{row}");
                    }
                }
                if expected.is_empty() {
                    assert_eq!(row["comparisons"], 149, "{row}");
                    assert!(failures.is_empty(), "{row}");
                } else {
                    assert!(
                        failures
                            .iter()
                            .filter_map(serde_json::Value::as_str)
                            .any(|failure| failure.starts_with(expected)),
                        "{seed} escaped {row}"
                    );
                }
            }
        }
        Ok(())
    })();
    let deleted = device.delete();
    result?;
    deleted
}

#[test]
#[ignore = "reads the final interaction gates of a styled UIKit hover product"]
fn styled_labels_keep_their_hover_gate() -> Result<()> {
    let _lease = appearance_lease()?;
    hourly::catalogue(true)?;
    let path = styled_hover_source()?;
    let mut products = Vec::new();
    for development in [false, true] {
        products.push((
            development,
            build::build_app_from(
                Options {
                    simulator: true,
                    development,
                    reference: false,
                },
                "apple-appearance",
                &path,
            )?,
        ));
    }
    let mut simulator =
        Simulator::named_for_automation(&format!("styled-hover-{}", std::process::id()))?;
    let result = (|| -> Result<()> {
        for (development, product) in products {
            let seeds = if development {
                &["control", "style-drops-hover-label"][..]
            } else {
                &["control"][..]
            };
            simulator.install(&product)?;
            for seed in seeds {
                let arguments = [
                    "--appearance-suite",
                    "--appearance-hover",
                    "--applier-seed",
                    seed,
                ];
                let _ = fs::remove_file(simulator.documents(&product)?.join("appearance.json"));
                let pid = simulator.start(&product, &arguments)?;
                let row = simulator.tree(&product, "appearance.json", pid);
                simulator.stop(pid)?;
                let row = row?;
                assert_eq!(row["comparisons"], 4, "{row}");
                let expected = if *seed == "control" {
                    serde_json::json!([])
                } else {
                    serde_json::json!(["stage 0 Enabled hover"])
                };
                assert_eq!(row["failures"], expected, "{development} {seed}");
            }
        }
        Ok(())
    })();
    let deleted = simulator.delete();
    result?;
    deleted
}

#[test]
#[ignore = "checks the UIKit hit target over a Tier-2 button label"]
fn glyph_text_passes_hits_to_its_button_with_hover_and_visual_style() -> Result<()> {
    let _lease = appearance_lease()?;
    let path = appearance_source(include_str!("appearance/hover-button.contract"))?;
    let product = build::build_app_from(
        Options {
            simulator: true,
            development: true,
            reference: false,
        },
        "apple-appearance",
        &path,
    )?;
    let mut device =
        Simulator::named_for_automation(&format!("hover-button-{}", std::process::id()))?;
    device.install(&product)?;
    for (seed, expected) in [
        ("control", serde_json::json!([])),
        ("touching-labels", serde_json::json!(["stage 0 button hit"])),
    ] {
        let _ = fs::remove_file(device.documents(&product)?.join("appearance.json"));
        let pid = device.start(
            &product,
            &[
                "--appearance-suite",
                "--hover-button",
                "--applier-seed",
                seed,
            ],
        )?;
        let row = device.tree(&product, "appearance.json", pid)?;
        device.stop(pid)?;
        assert_eq!(row["comparisons"], 3, "{seed}: {row}");
        assert_eq!(row["failures"], expected, "{seed}: {row}");
    }
    device.delete()
}

fn styled_hover_source() -> Result<PathBuf> {
    appearance_source(include_str!("appearance/hover.contract"))
}

fn appearance_source(fixture: &str) -> Result<PathBuf> {
    let source = root().join("target/lane/appearance");
    fs::create_dir_all(&source).map_err(|error| error.to_string())?;
    fs::copy(
        root().join("apps/apple-appearance/app.json"),
        source.join("app.json"),
    )
    .map_err(|error| error.to_string())?;
    let path = source.join("app.contract");
    fs::write(&path, fixture).map_err(|error| error.to_string())?;
    Ok(path)
}

#[path = "appearance/gesture.rs"]
mod gesture;

#[path = "appearance/paint.rs"]
mod paint;

#[path = "appearance/glass_buttons.rs"]
mod glass_buttons;

#[test]
#[ignore = "exercises SceneContent hitTest on navigation routes and modal sheets on an iOS simulator"]
fn scene_content_hit_testing_on_routes_and_sheets() -> Result<()> {
    let dir = root()
        .join("target/scene-content-hit-probe")
        .join(format!("{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bundle = dir.join("HitProbe.app");
    fs::create_dir_all(&bundle).map_err(|e| e.to_string())?;
    fs::write(dir.join("Scene.h"), exact_scene::ADMISSION_HEADERS[0].0)
        .map_err(|e| e.to_string())?;
    fs::write(dir.join("Scene.swift"), exact_scene::ADMISSION_HEADERS[0].1)
        .map_err(|e| e.to_string())?;

    let bridge_h = r#"#include <stddef.h>
#include <stdint.h>
#include "Scene.h"
const uint8_t *exact_snapshot_side_text(const void *s, uint32_t t, uint64_t k, size_t *n);
"#;
    let stubs_c = r#"#include "HitProbe.h"
const uint8_t *exact_snapshot_side_text(const void *s, uint32_t t, uint64_t k, size_t *n) {
    (void)t;
    if (k == 90 && *(const uint8_t *)s == 1) {
        static const uint8_t links[] = "4:8:https://example.org/peak\n0:3:file:///tmp\n3:9876543210:https://example.org/\n";
        *n = sizeof(links) - 1;
        return links;
    }
    if (k == 90 && *(const uint8_t *)s == 2) {
        static const uint8_t next[] = "4:8:https://example.org/trail\n";
        *n = sizeof(next) - 1;
        return next;
    }
    *n = 0; return (const uint8_t *)"";
}
"#;
    let id = "org.exact.scene-content-hit-probe".to_string();
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>HitProbe</string>
<key>CFBundleIdentifier</key><string>{id}</string>
<key>CFBundleName</key><string>HitProbe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>MinimumOSVersion</key><string>16.0</string><key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
<key>UILaunchScreen</key><dict/>
<key>UIApplicationSceneManifest</key><dict>
  <key>UIApplicationSupportsMultipleScenes</key><false/>
  <key>UISceneConfigurations</key><dict>
    <key>UIWindowSceneSessionRoleApplication</key><array><dict>
      <key>UISceneConfigurationName</key><string>Exact</string>
      <key>UISceneClassName</key><string>UIWindowScene</string>
      <key>UISceneDelegateClassName</key><string>HitProbe.SceneDelegate</string>
    </dict></array>
  </dict>
</dict>
</dict></plist>"#
    );
    fs::write(bundle.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    fs::write(dir.join("HitProbe.h"), bridge_h).map_err(|e| e.to_string())?;
    fs::write(dir.join("stubs.c"), stubs_c).map_err(|e| e.to_string())?;

    let probe_swift = r#"import UIKit

// Gesture input
private func gestureMotionVisual(_: SessionView?, _: UInt64, _: GestureProbe.Sample) -> (CATransform3D, CGFloat)? { nil }

typealias SceneScrollBase = SceneTapScroll
typealias SceneContentBase = UIView
extension SceneBox { func refreshScopedPaint(after _: UITraitCollection?) {} }
func bindLinkDestination(_: SessionView, _: UIView) {}
@MainActor func makePolicyPan(_ policy: UInt32, in host: SessionView, node: UInt32) -> ScrollPolicyPan {
    if policy & 4 != 0 {
        return LayoutPan { [weak host] sample in
            if case .move(let point) = sample { host?.moves.append(point.x) }
        }
    }
    return ScrollPolicyPan(target: nil, action: nil)
}
@MainActor func outerShadowLayers(_ view: SessionView, _ id: UInt32) -> [CALayer] {
    if view.fault == "omit-fade-shadow" { return [] }
    return view.shadows[id] ?? []
}
@MainActor func syncBoxShadowTransformHook(_ view: SessionView, _ id: UInt32, _ matrix: CATransform3D) {
    if matrix.m43 != 0 && view.fault == "omit-translation-shadow" { return }
    for shadow in view.shadows[id] ?? [] { shadow.transform = matrix }
}
final class TranslationLayer: CALayer {
    var readsSinceWrite = 0
    override var transform: CATransform3D {
        get {
            readsSinceWrite += 1
            return super.transform
        }
        set {
            super.transform = newValue
            readsSinceWrite = 0
        }
    }
}
final class TranslationBox: UIView {
    override class var layerClass: AnyClass { TranslationLayer.self }
}
func reapplyMotionTransformsHook(_: SessionView, _: SceneRevision) {}
func presentsTransforms(_: SessionView) -> Bool { true }

func nativeSearchField(_ view: UIView?) -> Bool { false }
@MainActor
func floatingSearchEditor(_ controller: UINavigationController) -> UIView? {
    controller.viewIfLoaded?.subviews.last?.subviews.first as? UISearchTextField
}
func hasGestureBridge(_ view: UIView) -> Bool { false }
func applyTextAreaGate(_: SessionView, _: UIView, enabled: Bool, node: ExactSceneNode) {}

@MainActor func isSceneScrollSurface(_ view: UIView) -> Bool {
    guard let scroll = view as? SceneScroll else { return false }
    return scroll.host?.fault != "scroll-surface-occludes"
}
@MainActor func hasMenuInteraction(_ view: UIView) -> Bool {
    view.interactions.contains { $0 is UIContextMenuInteraction || $0 is UIEditMenuInteraction }
}
final class MenuDelegate: NSObject, UIContextMenuInteractionDelegate {
    func contextMenuInteraction(
        _ interaction: UIContextMenuInteraction, configurationForMenuAtLocation location: CGPoint
    ) -> UIContextMenuConfiguration? { nil }
}

func stringBytes(_ read: (UnsafeMutablePointer<Int>) -> UnsafePointer<UInt8>?) -> String {
    var count = 0
    return String(decoding: UnsafeBufferPointer(start: read(&count), count: count), as: UTF8.self)
}
struct NativeTarget { var target: ExactSceneTarget }

final class HoverEvent: UIEvent {
    override var type: UIEvent.EventType { .hover }
}

final class Snapshot {
    var entries: [ExactSceneEntry] = []
    let raw = UnsafeMutableRawPointer.allocate(byteCount: 1, alignment: 1)
    deinit { raw.deallocate() }
    var nodesMap: [UInt32: ExactSceneNode] = [:]
    var parents: [UInt32: Int64] = [:]
    var childrenMap: [UInt32: [UInt32]] = [:]
    var effects: [UInt32: ExactSceneEffect] = [:]
    var orderList: [UInt32] = []
    var gradient: ExactSceneLinearGradient?
    var transform: ExactSceneTransform?
    var paint: ExactScenePaint?
    func tier(_ node: ExactSceneNode) -> SceneTier { .view }

    var all: [UInt32] { orderList }
    var order: [UInt32] { orderList }
    func node(_ id: UInt32) -> ExactSceneNode? { nodesMap[id] }
    func parent<T: BinaryInteger>(_ id: T) -> Int64 { parents[UInt32(id)] ?? -1 }
    func children(_ id: UInt32) -> [UInt32] { childrenMap[id] ?? [] }
    func role(_ id: UInt32) -> SceneRole { .none }
    func name(_ id: UInt32) -> String { "" }
    var reader: ExactSceneText?
    var readerText = "One mountain"
    func text(_ id: UInt32) -> String { id == reader?.node ? readerText : "" }
    func font(_ id: UInt32) -> Float? { nil }
    func inert(_ id: UInt32) -> Bool { false }
    func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool {
        nodesMap[id]?.generation == generation && !inert(id)
    }
    func subtree(_ roots: [UInt32]) -> [UInt32] { roots }
    func nativeTarget(_ id: UInt32) -> NativeTarget? {
        nodesMap[id].map { NativeTarget(target: ExactSceneTarget(revision: 1, node: id, generation: $0.generation)) }
    }
    func row<T>(_ id: UInt32, _ table: SceneTable) -> T? {
        if table == .text, id == reader?.node { return reader as? T }
        if table == .lineargradient, id == gradient?.node { return gradient as? T }
        if table == .effect { return effects[id] as? T }
        if table == .transform, id == transform?.node { return transform as? T }
        if table == .paint, id == paint?.node { return paint as? T }
        return nil
    }
    func add(_ id: UInt32, parent: Int64, kind: SceneKind, flags: UInt32, frame: CGRect,
             opacity: Float? = nil, interactive: UInt32 = 1) {
        nodesMap[id] = ExactSceneNode(node: id, generation: 1, kind: kind.rawValue, flags: flags,
                                      x: Float(frame.minX), y: Float(frame.minY),
                                      width: Float(frame.width), height: Float(frame.height),
                                      children_offset: 0, children_count: 0)
        parents[id] = parent
        if parent >= 0 { childrenMap[UInt32(parent), default: []].append(id) }
        if let opacity {
            effects[id] = ExactSceneEffect(node: id, opacity: opacity, interactive: interactive, disabled_styled: 0)
        }
        orderList.append(id)
    }
}

final class ProbeSheets {
    func group(of nav: UINavigationController) -> UInt32? { nil }
    let dismissalOwners: [UInt32: (UInt64, UInt32, UInt32)] = [:]
    var navigation: [UInt32: UINavigationController] = [:]
}

final class DialogStub {
    func coversAccessibility(of controller: UIViewController?) -> Bool { false }
    func hostController() -> UIViewController? { nil }
}

typealias LaunchAppDelegate = UIResponder
typealias LaunchScreen = UIViewController
func prepareAppTransport(_ screen: ScreenController) {}
func installAppTransport(_ screen: ScreenController, _ view: SessionView) {}
func observeLaunchForeground(_ screen: ScreenController) {}

typealias PlatformLabel = UILabel
final class SessionView: UIView {
    var moves: [CGFloat] = []
    var shadows: [UInt32: [CALayer]] = [:]
    let identity: UInt64
    var snapshot: Snapshot? = Snapshot()
    var views: [UInt32: UIView] = [:]
    var layers: [UInt32: CALayer] = [:]
    var paintCache: [ObjectIdentifier: LayerPaint] = [:]
    var inkCache: [UInt64: UIColor] = [:]
    var paintOrderNodes = Set<UInt32>()
    func isNonInteractiveTextView(_ view: UIView) -> Bool {
        if fault == "unconditional-label-gate" { return view is UILabel }
        return view is UILabel && !hasMenuInteraction(view)
    }
    func takePooledLayer() -> CALayer? { nil }
    func poolRemovedLayer(_ layer: CALayer) { layer.removeFromSuperlayer() }
    func frameLayer(_ layer: CALayer, _ rect: CGRect) { layer.frame = rect }
    func placeLayer(_ layer: CALayer, below: CALayer, in parent: CALayer) {
        parent.insertSublayer(layer, below: below)
    }
    var navigation: [UInt32: UINavigationController] = [:]
    let dialogues = DialogStub()
    let modals = ProbeSheets()
    var controllers = [UInt64: UIViewController]()
    func finishSheetDismissal(_ group: UInt32, _ owner: (UInt64, UInt32, UInt32)) {
        fatalError("unexpected sheet dismissal")
    }
    var started = false
    var fault = ""

    func dispose() {}
    func isWindowAtURL(_ url: String) -> Bool { false }
    func exportWindowRestorationActivity() -> NSUserActivity? { nil }
    func syncWindowAuthFence() {}
    func restoreWindowActivity(_ activity: NSUserActivity) -> Bool { false }
    var columns: [UINavigationController] = []
    func splitColumnNavs() -> [UINavigationController] { columns }

    init(frame: CGRect, identity: UInt64, openAtCreation: Bool = true,
         exactApp: UnsafeMutableRawPointer?, isPrimary: Bool, rooted: Bool) {
        self.identity = identity
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { fatalError("unused") }
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { sceneHit(self, point, event) }
    func seeded(_ name: String) -> Bool { false }
    func resize(_ frame: CGRect) -> Bool { self.frame = frame; return false }
    func placement(_ id: UInt32) -> (UIView, CGRect)? { snapshot?.node(id).map { (self, $0.frame) } }
    func accessibleContent(_ root: UInt32?, forAutomation: Bool = false) -> [Any] { [] }
    func refuse(_ message: String) {}
    func notifyExternalHrefCompleted(_ destination: String, _ opened: Bool) {}
    func controlFace(_ id: UInt32) { buttonFace(id) }
    func textStyle(_ id: UInt32) -> ExactSceneTextStyle? { nil }
    func platformFont(_ id: UInt32) -> UIFont { .preferredFont(forTextStyle: .body) }
    func styleText(_ label: UILabel, _ id: UInt32) {}
    func packedControlColour(_ light: UInt32, _ dark: UInt32) -> UIColor { packedColour(light, dark) }
    @discardableResult func nativeInput(_ target: NativeTarget, _ event: SceneNativeEvent, value: String = "") -> Bool { true }

    func open(_ location: String, launching: Bool = false) {
        guard !started else { return }
        started = true
        // Each fault owns its scene and controllers. Never race a relaunch against app exit.
        var cases = argument("--hit-cases")!.split(separator: ",").makeIterator()
        var reports: [String: [String]] = [:]
        func next() {
            guard let name = cases.next() else {
                let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
                let data = try! JSONEncoder().encode(reports)
                try! data.write(to: docs.appendingPathComponent("result.json"), options: .atomic)
                return
            }
            let probe = SessionView(frame: frame, identity: identity, exactApp: nil, isPrimary: true, rooted: true)
            probe.fault = String(name)
            superview!.addSubview(probe)
            probe.runHitChecks { failures in
                reports[probe.fault] = failures
                probe.removeFromSuperview()
                DispatchQueue.main.async { next() }
            }
        }
        DispatchQueue.main.async { next() }
    }

    private func center(of view: UIView, in window: UIWindow) -> CGPoint {
        let r = view.convert(view.bounds, to: window)
        return CGPoint(x: r.midX, y: r.midY)
    }

    private func checkScrollHits(_ window: UIWindow, _ s: Snapshot, _ check: (Bool, String) -> Void) {
        let rear = SceneScroll(frame: CGRect(x: 0, y: 0, width: 120, height: 80))
        let front = SceneScroll(frame: CGRect(x: 60, y: 80, width: 140, height: 100))
        for (id, scroll) in [(UInt32(31), rear), (UInt32(32), front)] {
            scroll.host = self
            scroll.tag = Int(id)
            s.add(id, parent: -1, kind: .scroll, flags: SceneFlag.scrolls, frame: scroll.frame)
            views[id] = scroll
            clip(id, scroll)
            addSubview(scroll)
        }
        defer { rear.removeFromSuperview(); front.removeFromSuperview() }
        front.contentSize = CGSize(width: 140, height: 200)
        let rearControl = SceneControl(frame: CGRect(x: 40, y: 100, width: 100, height: 40))
        let frontControl = SceneControl(frame: CGRect(x: 10, y: 20, width: 40, height: 40))
        for (id, control, scroll) in [(UInt32(33), rearControl, rear), (UInt32(34), frontControl, front)] {
            control.tag = Int(id)
            s.add(id, parent: Int64(scroll.tag), kind: .pressable, flags: SceneFlag.pressable, frame: control.frame)
            views[id] = control
        }
        rear.addSubview(rearControl)
        let overlap = center(of: rearControl, in: window)
        let background = front.convert(CGPoint(x: 100, y: 60), to: window)
        check(window.hitTest(overlap, with: nil) === rearControl, "front scroller hides overflowing control behind it")
        check(window.hitTest(background, with: nil) === front, "unoccupied front scroller loses its touch surface")
        front.addSubview(frontControl)
        check(window.hitTest(overlap, with: nil) === frontControl, "front scroller's control loses to the control behind it")
        frontControl.removeFromSuperview()

        let frontPressable = SceneControl(frame: front.frame)
        frontPressable.tag = 35
        s.add(35, parent: -1, kind: .pressable, flags: SceneFlag.pressable, frame: frontPressable.frame)
        s.parents[32] = 35
        s.childrenMap[35] = [32]
        views[35] = frontPressable
        addSubview(frontPressable)
        front.frame = frontPressable.bounds
        frontPressable.addSubview(front)
        let pressHit = window.hitTest(overlap, with: nil)
        check(pressHit?.isDescendant(of: frontPressable) == true, "scroll surface in front pressable yields to rear control")
        front.frame = frontPressable.frame
        addSubview(front)
        frontPressable.removeFromSuperview()
        s.parents[32] = -1
        s.childrenMap[35] = nil

        s.nodesMap[32]?.flags |= SceneFlag.nativeHover
        updateHover(front, s.node(32)!)
        check(window.hitTest(overlap, with: HoverEvent()) === front, "front scroller with hover yields to rear control")
    }

    private func mountControls(in content: SceneContent, base: UInt32, s: Snapshot) -> (SceneButton, UITextField, LinkTextControl, SceneButton, UILabel, SceneBox, SceneButton) {
        let btn = SceneButton(type: .system)
        btn.host = self; btn.tag = Int(base + 1)
        btn.frame = CGRect(x: 20, y: 120, width: 200, height: 44)
        btn.setTitle("Hidden Button", for: .normal)
        s.add(base + 1, parent: Int64(base), kind: .button, flags: SceneFlag.pressable, frame: btn.frame, opacity: 0, interactive: 1)
        views[base + 1] = btn
        content.addSubview(btn)
        applyNativeAppearance(base + 1)

        let field = UITextField(frame: CGRect(x: 20, y: 180, width: 200, height: 44))
        field.tag = Int(base + 2)
        s.add(base + 2, parent: Int64(base), kind: .field, flags: SceneFlag.editable, frame: field.frame, opacity: 0, interactive: 1)
        views[base + 2] = field
        content.addSubview(field)
        applyNativeAppearance(base + 2)

        let link = LinkTextControl(frame: CGRect(x: 20, y: 240, width: 200, height: 44))
        link.tag = Int(base + 3)
        link.label.text = "Hidden Link"
        s.add(base + 3, parent: Int64(base), kind: .text, flags: SceneFlag.pressable, frame: link.frame, opacity: 0, interactive: 1)
        views[base + 3] = link
        content.addSubview(link)
        applyNativeAppearance(base + 3)

        let underBtn = SceneButton(type: .system)
        underBtn.host = self; underBtn.tag = Int(base + 4)
        underBtn.frame = CGRect(x: 20, y: 300, width: 200, height: 44)
        underBtn.setTitle("Underneath", for: .normal)
        s.add(base + 4, parent: Int64(base), kind: .button, flags: SceneFlag.pressable, frame: underBtn.frame, opacity: 1, interactive: 1)
        views[base + 4] = underBtn
        content.addSubview(underBtn)
        applyNativeAppearance(base + 4)

        let hoverLabel = UILabel(frame: CGRect(x: 20, y: 300, width: 200, height: 44))
        hoverLabel.tag = Int(base + 5); hoverLabel.text = "Hover Hint"
        s.add(base + 5, parent: Int64(base), kind: .text, flags: SceneFlag.nativeHover, frame: hoverLabel.frame, opacity: 1, interactive: 1)
        views[base + 5] = hoverLabel
        content.addSubview(hoverLabel)
        updateHover(hoverLabel, s.node(base + 5)!)
        applyNativeAppearance(base + 5)

        let blockedBox = SceneBox(frame: CGRect(x: 20, y: 360, width: 200, height: 80))
        blockedBox.host = self; blockedBox.tag = Int(base + 6)
        s.add(base + 6, parent: Int64(base), kind: .box, flags: 0, frame: blockedBox.frame, opacity: 1, interactive: 0)
        views[base + 6] = blockedBox
        content.addSubview(blockedBox)
        applyNativeAppearance(base + 6)

        let restoredBtn = SceneButton(type: .system)
        restoredBtn.host = self; restoredBtn.tag = Int(base + 7)
        restoredBtn.frame = CGRect(x: 10, y: 10, width: 120, height: 44)
        restoredBtn.setTitle("Restored", for: .normal)
        s.add(base + 7, parent: Int64(base + 6), kind: .button, flags: SceneFlag.pressable, frame: restoredBtn.frame, opacity: 1, interactive: 1)
        views[base + 7] = restoredBtn
        blockedBox.addSubview(restoredBtn)
        applyNativeAppearance(base + 7)

        return (btn, field, link, underBtn, hoverLabel, blockedBox, restoredBtn)
    }

    private func checkParagraph(_ s: Snapshot, _ check: (Bool, String) -> Void) {
        let id: UInt32 = 90
        let frame = CGRect(x: 0, y: 0, width: 200, height: 60)
        var row = ExactSceneText()
        row.node = id
        s.reader = row
        check(selectableParagraphType(self, id, UILabel.self) == UILabel.self, "plain label replaced")
        row.selectable = 1
        s.reader = row
        check(selectableParagraphType(self, id, UILabel.self) == SelectableParagraph.self, "selection missing")
        let reader = SelectableParagraph(frame: frame, textContainer: nil)
        s.add(id, parent: -1, kind: .text, flags: 0, frame: frame)
        views[id] = reader
        addSubview(reader)
        defer {
            reader.removeFromSuperview()
            s.reader = nil
            views.removeValue(forKey: id)
        }
        func showLinks(_ revision: UInt8) {
            s.raw.storeBytes(of: revision, as: UInt8.self)
            style(id)
        }
        func destination() -> String? {
            (reader.textStorage.attribute(.link, at: 4, effectiveRange: nil) as? URL)?.absoluteString
        }
        showLinks(1)
        check(!reader.isEditable && reader.isSelectable && !reader.isScrollEnabled, "unexpected editor or scroll owner")
        check(reader.contentInsetAdjustmentBehavior == .never && reader.textContainerInset == .zero
              && reader.textContainer.lineFragmentPadding == 0, "reader inset its own lines")
        check(destination() == "https://example.org/peak", "missing reader link")
        check(reader.textStorage.attribute(.link, at: 0, effectiveRange: nil) == nil, "unsafe reader link")
        reader.selectedRange = NSRange(location: 4, length: 8)
        style(id)
        check(reader.selectedTextRange.flatMap { reader.text(in: $0) } == "mountain", "restyle dropped the selected word")
        showLinks(2)
        check(destination() == "https://example.org/trail", "reader kept the old destination")
        check(reader.selectedRange == NSRange(location: 4, length: 8), "changing the link lost selection")
        showLinks(0)
        check(destination() == nil, "reader kept a link after opt-out")
        check(reader.selectedRange == NSRange(location: 4, length: 8), "opting out lost selection")
        showLinks(1)
        check(destination() == "https://example.org/peak", "reader did not restore the link")
        reader.isAccessibilityElement = false
        reader.accessibilityTraits = []
        resetRecycledParagraph(self, reader)
        check(reader.isAccessibilityElement && reader.accessibilityTraits.contains(.staticText),
              "recycled paragraph lost its accessibility element")
        check(reader.selectedRange.length == 0, "recycled selection")
        reader.selectedRange = NSRange(location: 4, length: 8)
        s.readerText = "Two lakes"
        style(id)
        check(reader.textStorage.attribute(.link, at: 4, effectiveRange: nil) == nil, "stale link")
        check(reader.text == "Two lakes" && reader.selectedRange.length == 0 && reader.frame == frame,
              "replacing text kept the old range or moved the reader")
    }

    private struct PoseDelta: SceneRevision {
        let table: SceneArray
        let row: UnsafeRawPointer
        func rows(_ array: SceneArray, _ count: inout Int) -> UnsafeRawPointer? {
            guard array == table else { return nil }
            count = 1
            return row
        }
    }

    private func checkTranslation(_ check: (Bool, String) -> Void) {
        let id: UInt32 = 89
        let box = TranslationBox()
        let surface = box.layer as! TranslationLayer
        let shadow = CALayer()
        views[id] = box
        shadows[id] = [shadow]
        defer {
            retireTransform(id)
            views.removeValue(forKey: id)
            shadows.removeValue(forKey: id)
            layers.removeValue(forKey: id)
        }
        let presenter = TransformHost.ensure(on: self)
        func move(_ x: Float, _ y: Float, _ z: Float) {
            var row = ExactSceneTransform()
            row.node = id
            row.scale = 1
            row.tx = x
            row.ty = y
            row.tz = z
            withUnsafePointer(to: &row) { p in
                presenter.applyDelta(PoseDelta(table: .transforms, row: UnsafeRawPointer(p)), on: self)
            }
            check(surface.readsSinceWrite == 0, "translation read the layer transform back")
            let target = CATransform3DMakeTranslation(CGFloat(x), CGFloat(y), CGFloat(z))
            check(CATransform3DEqualToTransform(surface.transform, target), "translation missed the view")
            check(CATransform3DEqualToTransform(shadow.transform, target), "translation missed the shadow")
            if let paint = layers[id] {
                check(CATransform3DEqualToTransform(paint.transform, target), "translation missed the paint")
            }
        }
        move(-2, 3, 0)
        layers[id] = CALayer()
        move(0, 0, 0.5)
        move(0, 0, 0)
        check(!presenter.release(id), "identity kept the translation active")
    }

    private func checkScalePivot(_ s: Snapshot, _ check: (Bool, String) -> Void) {
        let id: UInt32 = 88
        let box = UIView(frame: CGRect(x: 0, y: 0, width: 240, height: 80))
        views[id] = box
        addSubview(box)
        defer {
            retireTransform(id)
            views.removeValue(forKey: id)
            s.transform = nil
            box.removeFromSuperview()
        }
        var row = ExactSceneTransform()
        row.node = id
        row.transitions = 1 | 32
        row.scale_timing.duration = 1
        row.translate_timing.duration = 1
        let presenter = TransformHost.ensure(on: self)
        func present(_ scale: Float) {
            row.scale = scale
            row.tx = -Float(box.bounds.width) * 0.5 * (1 - scale)
            s.transform = row
            presenter.sync(id, on: self)
            if scale < 1 && box.bounds.width == 240 {
                check(box.layer.animation(forKey: "exact.transform.scale.x") != nil,
                      "scale committed one frame before its animation")
            }
            CATransaction.flush()
            presenter.finish(in: self)
        }
        present(1)
        check((box.layer.animationKeys() ?? []).isEmpty, "a new box animated on mount")
        present(0.5)
        for (key, start, end) in [("scale.x", 1.0, 0.5), ("scale.y", 1.0, 0.5), ("translation.x", 0.0, -60.0)] {
            let animation = box.layer.animation(forKey: "exact.transform." + key) as? CABasicAnimation
            check((animation?.fromValue as? NSNumber)?.doubleValue == start, key + " jumped to its destination")
            check((animation?.toValue as? NSNumber)?.doubleValue == end, key + " lost the scale origin")
        }
        box.layer.removeAllAnimations()
        box.bounds.size.width = 288
        present(0.5)
        check(box.layer.transform.m41 == -72, "scale pivot kept the old width")
        check(box.layer.animation(forKey: "exact.transform.translation.x") == nil,
              "resizing started a second scale transition")

        row.transitions = 128
        row.axis_z = 1
        row.rotate_timing.duration = 0.25
        present(1)
        row.angle = 90
        present(1)
        let turn = box.layer.animation(forKey: "exact.transform.rotation.z") as? CABasicAnimation
        check((turn?.fromValue as? NSNumber)?.doubleValue == 0, "rotation missed the initial angle")
        check((turn?.toValue as? NSNumber)?.doubleValue == Double.pi / 2, "rotation needs radians")
        row.angle = 0

        let name = "exact.backgroundColor"
        let red = UIColor.red.cgColor
        let blue = UIColor.blue.cgColor
        box.layer.backgroundColor = red
        row.transitions = 64
        row.background_timing.duration = 0.35
        present(1)
        check(box.layer.animation(forKey: name) == nil, "animated first paint")
        let backing = CALayer()
        backing.speed = 0
        backing.timeOffset = 10
        layers[id] = backing
        box.layer.backgroundColor = nil
        backing.backgroundColor = blue
        presenter.finish(in: self)
        let fade = backing.animation(forKey: name) as? CABasicAnimation
        check(fade != nil && fade!.fromValue as! CGColor == red && fade!.toValue as! CGColor == blue,
              "lost the old color when moving to a separate paint layer")
        check(abs((fade?.duration ?? 0) - 0.35) < 0.001, "lost authored color duration")
        presenter.finish(in: self)
        check((backing.animation(forKey: name) as? CABasicAnimation)?.beginTime == fade?.beginTime,
              "unrelated update restarted the color clock")
        backing.timeOffset += 0.12
        detachBackgroundPaint(self, id)
        layers.removeValue(forKey: id)
        box.layer.speed = 0
        box.layer.timeOffset = 2
        box.layer.backgroundColor = blue
        presenter.finish(in: self)
        let moved = box.layer.animation(forKey: name)
        check(abs((moved?.beginTime ?? 0) - 1.88) < 0.001 && moved?.duration == fade?.duration,
              "changing the paint owner restarted the background clock")
        check(backing.animation(forKey: name) == nil, "the pooled layer kept its clock")
        row.background_timing.duration = 0
        row.background_timing.curve = .max
        present(1)
        check(box.layer.animation(forKey: name) == nil, "none left a background clock")
        box.layer.speed = 1
        box.layer.timeOffset = 0

        // A rotated layer's diagonal entries include the cosine of the angle.
        row.transitions = 1
        row.axis_z = 1
        row.angle = 90
        row.tx = 0
        for value: Float in [1, 0.5] {
            row.scale = value
            s.transform = row
            presenter.sync(id, on: self)
        }
        let rotated = box.layer.animation(forKey: "exact.transform.scale.x") as? CABasicAnimation
        check((rotated?.fromValue as? NSNumber)?.doubleValue == 1 &&
              (rotated?.toValue as? NSNumber)?.doubleValue == 0.5,
              "rotation changed the scale endpoints")

        // A gesture takes the layer before the transform removal arrives.
        let outgoing = box.layer.transform
        check(presenter.release(id), "the box lost its rotation before handoff")
        check(CATransform3DEqualToTransform(box.layer.transform, outgoing),
              "releasing the transform reset the pose")
        s.transform = nil
        layers[id] = CALayer()
        let gesture = GestureProbe(self, id)
        gesture.omitShadow = fault == "omit-gesture-shadow"
        let shadow = gesture.hostSession.shadow
        shadow.frame = box.bounds
        layer.addSublayer(shadow)
        let disabled = CATransaction.disableActions()
        CATransaction.flush()
        shadow.draws = 0
        gesture.sampleAndApply(now: 1)
        if fault == "flush-gesture" { CATransaction.flush() }
        check(shadow.draws == 0, "gesture drew before the rest of the frame")
        check(CATransaction.disableActions() == disabled, "gesture changed animation policy")
        let pose = CGAffineTransform(rotationAngle: -.pi / 4).scaledBy(x: 2, y: 2)
        check(box.transform == pose && gesture.paintLayer?.affineTransform() == pose,
              "first gesture sample lost the rotation or scale")
        check(box.alpha == 0.5 && gesture.paintLayer?.opacity == 0.5,
              "first gesture sample lost the opacity")
        check(shadow.affineTransform() == pose,
              "outer shadow missed the first gesture sample")
        var removal = ExactSceneRemoval(key: UInt64(id), table: SceneTable.transform.rawValue)
        withUnsafePointer(to: &removal) { pointer in
            presenter.applyDelta(PoseDelta(table: .removals, row: UnsafeRawPointer(pointer)), on: self)
        }
        CATransaction.flush()
        check(shadow.draws == 1, "gesture shadow did not draw with the frame")
        shadow.removeFromSuperlayer()
        check(box.transform == pose, "retiring the box erased the gesture transform")

        s.transform = row
        var effect = ExactSceneEffect()
        effect.opacity = 0.375
        s.effects[id] = effect
        gesture.close(returningTo: self)
        check(box.transform == pose && gesture.paintLayer?.affineTransform() == pose,
              "detaching the gesture reset the pose before the box applied")
        check(box.alpha == 0.375 && gesture.paintLayer?.opacity == 0.375,
              "detaching the gesture reset the opacity")
        s.effects.removeValue(forKey: id)
        layers.removeValue(forKey: id)

        // A border can add a paint layer without changing the view's transform.
        var node = ExactSceneNode()
        node.node = id
        node.generation = 1
        node.width = Float(box.bounds.width)
        node.height = Float(box.bounds.height)
        s.nodesMap[id] = node
        defer { s.nodesMap.removeValue(forKey: id) }
        var border = ExactScenePaint()
        border.node = id
        border.top = 1
        s.paint = border
        style(id)
        check(layers[id]?.affineTransform() == pose, "new paint lost the current transform")
        s.paint = nil
        style(id)
        check(layers[id] == nil && box.transform == pose, "removing paint changed the pose")

        // Style runs before the old gesture departs or its recognizer is replaced.
        s.transform = nil
        for removed in [true, false] {
            let old = GestureProbe(self, id)
            old.sampleAndApply(now: 2)
            s.paint = border
            style(id)
            check(layers[id]?.affineTransform() == pose, "the border missed the gesture pose")
            old.close(returningTo: removed ? self : nil)
            check(box.transform == .identity && layers[id]?.affineTransform() == .identity &&
                  layers[id]?.opacity == 1, "the new border kept a retired gesture pose")
            s.paint = nil
            style(id)
        }

        // The highlight is transparent until a drag enters. Its outer shadows are siblings.
        let outer = [CALayer(), CALayer()]
        shadows[id] = outer
        let fadeKey = "exact.opacity"
        row.transitions = 2
        row.opacity_timing.duration = 0.15
        s.transform = row
        presenter.sync(id, on: self)
        func highlight(_ opacity: Float) {
            effect.opacity = opacity
            s.effects[id] = effect
            applyNativeAppearance(id)
            presenter.finish(in: self)
        }
        highlight(0)
        let hidden = outer.allSatisfy { $0.opacity == 0 }
        highlight(0.75)
        let shown = outer.allSatisfy { $0.opacity == 0.75 }
        let clock = box.layer.animation(forKey: fadeKey) as? CABasicAnimation
        presenter.finish(in: self)
        let follows = outer.allSatisfy { l in
            let fade = l.animation(forKey: fadeKey) as? CABasicAnimation
            return fade != nil && fade?.beginTime == clock?.beginTime &&
                fade?.duration == clock?.duration && (fade?.toValue as? NSNumber)?.doubleValue == 0.75
        }
        _ = presenter.release(id)
        check(hidden && shown && follows && outer.allSatisfy { $0.animation(forKey: fadeKey) == nil },
              "the outer shadows did not follow the highlight opacity")
        shadows.removeValue(forKey: id)
        s.effects.removeValue(forKey: id)
        applyNativeAppearance(id)
        row.transitions = 1

        // An action can remove a transition on its very first movement.
        row.touch_action = 4 | 8
        s.transform = row
        presenter.sync(id, on: self)
        let gate = box.gestureRecognizers?.first as? LayoutPan
        gate?.track(.began, translation: CGPoint(x: 1, y: 0), velocity: .zero)
        check(moves == [1], "a layout pan failed to attach")
        row.transitions = 0
        s.transform = row
        presenter.sync(id, on: self)
        check(gate === box.gestureRecognizers?.first, "turning off easing retired a live pan")
        gate?.track(.changed, translation: CGPoint(x: 3, y: 0), velocity: .zero)
        check(moves == [1, 2], "turning off easing lost the current contact")
        node.generation = 2
        s.nodesMap[id] = node
        presenter.sync(id, on: self)
        let next = box.gestureRecognizers?.first as? LayoutPan
        gate?.track(.began, translation: CGPoint(x: 4, y: 0), velocity: .zero)
        check(moves == [1, 2] && gate !== next, "a recycled view retained the prior contact")
        next?.track(.began, translation: CGPoint(x: 5, y: 0), velocity: .zero)
        check(moves == [1, 2, 5], "a recycled view lost its new pan")
    }

    private func runHitChecks(_ report: @escaping ([String]) -> Void) {
        var failures: [String] = []
        func check(_ cond: Bool, _ msg: String) { if !cond { failures.append(msg) } }
        guard let window = self.window, let s = self.snapshot,
              let rootVC = window.rootViewController else {
            report(["window or root controller missing"])
            return
        }

        checkTranslation(check)
        checkParagraph(s, check)
        checkGradient(s, check)
        if fault == "baseline" { checkVoice(s, check) }
        checkScalePivot(s, check)
        checkScrollHits(window, s, check)

        // Case 1: Pushed UINavigationController route whose root view is SceneContent.
        let routeVC = UIViewController()
        let routeContent = SceneContent()
        routeContent.host = self
        routeContent.tag = 10
        routeContent.backgroundColor = .systemBackground
        routeVC.view = routeContent
        s.add(10, parent: -1, kind: .box, flags: 0, frame: bounds)
        let nav = UINavigationController(rootViewController: routeVC)
        rootVC.addChild(nav)
        addSubview(nav.view)
        nav.view.frame = bounds
        nav.didMove(toParent: rootVC)
        navigation[10] = nav

        let (rBtn, rField, rLink, rUnder, rHover, _, rRestored) = mountControls(in: routeContent, base: 10, s: s)
        window.layoutIfNeeded()

        // A navigation controller can host a floating bar beside its page.
        // Publish the whole control group once, including the close button.
        let rail = UIView()
        let editor = UISearchTextField()
        rail.addSubview(editor)
        rail.addSubview(UIButton())
        nav.view.addSubview(rail)
        func published() -> [UIView] {
            rootAccessibility { [rBtn] }.compactMap { $0 as? UIView }
        }
        let exposed = published()
        check(exposed.filter { $0 === rail }.count == 1, "missing native bar outside the navigation bar")
        check(exposed.filter { $0 === nav.navigationBar }.count == 1, "missing or repeated navigation bar")
        check(!exposed.contains { $0 === editor }, "the floating bar already publishes the editor")
        check(exposed.filter { $0 === rBtn }.count == 1 &&
              !exposed.contains { routeContent.isDescendant(of: $0) }, "a page was published twice")
        rail.accessibilityElementsHidden = true
        check(!published().contains { $0 === rail || $0 === editor }, "a hidden bar leaked")
        rail.accessibilityElementsHidden = false
        nav.view.accessibilityElementsHidden = true
        check(published() == [rBtn], "covered navigation controls remained accessible")
        nav.view.accessibilityElementsHidden = false
        let enclosing = UIView(frame: bounds)
        addSubview(enclosing)
        enclosing.addSubview(nav.view)
        enclosing.accessibilityElementsHidden = true
        check(published() == [rBtn], "controls escaped a covered ancestor")
        enclosing.accessibilityElementsHidden = false
        check(published().filter { $0 === rail }.count == 1, "uncovered bar did not return once")
        addSubview(nav.view)
        enclosing.removeFromSuperview()
        rail.removeFromSuperview()

        // Two visible columns reach the same controls through the split root.
        let split = UISplitViewController(style: .doubleColumn)
        let shared = UIView()
        let group = UIView()
        addSubview(split.view)
        split.view.addSubview(group)
        split.view.addSubview(shared)
        let rails = [UIView(), UIView()]
        for local in rails {
            let column = UINavigationController(rootViewController: UIViewController())
            split.addChild(column)
            group.addSubview(column.view)
            column.didMove(toParent: split)
            let page = column.topViewController!.view!
            if !page.isDescendant(of: column.view) { column.view.addSubview(page) }
            column.view.addSubview(local)
            columns.append(column)
        }
        let both = published()
        let count = both.filter { $0 === shared }.count
        check(count == 1, "expected one shared group, got \(count)")
        for local in rails {
            check(both.filter { $0 === local }.count == 1, "column controls missing or repeated")
        }
        columns[0].view.accessibilityElementsHidden = true
        let single = published()
        check(single.filter { $0 === shared }.count == 1 && !single.contains(rails[0])
              && single.contains(rails[1]), "covered column lost or repeated split controls")
        columns.removeAll()
        split.view.removeFromSuperview()

        check(rHover.isUserInteractionEnabled, "route setup: hover label should have interaction enabled")
        let hitRouteBtn = window.hitTest(center(of: rBtn, in: window), with: nil)
        check(hitRouteBtn === rBtn || hitRouteBtn?.isDescendant(of: rBtn) == true,
              "route opacity=0 SceneButton unhittable: got \(String(describing: hitRouteBtn))")
        let hitRouteField = window.hitTest(center(of: rField, in: window), with: nil)
        check(hitRouteField === rField || hitRouteField?.isDescendant(of: rField) == true,
              "route opacity=0 UITextField unhittable: got \(String(describing: hitRouteField))")
        let hitRouteLink = window.hitTest(center(of: rLink, in: window), with: nil)
        check(hitRouteLink === rLink || hitRouteLink?.isDescendant(of: rLink) == true,
              "route opacity=0 LinkTextControl unhittable: got \(String(describing: hitRouteLink))")
        let hitRouteUnder = window.hitTest(center(of: rHover, in: window), with: nil)
        check(hitRouteUnder === rUnder || hitRouteUnder?.isDescendant(of: rUnder) == true,
              "route hover UILabel swallowed touch instead of hitting button behind: got \(String(describing: hitRouteUnder))")
        let menuDelegate = MenuDelegate()
        let plainLabel = UILabel(frame: rUnder.frame)
        plainLabel.tag = 18; plainLabel.text = "Plain Menu"
        s.add(18, parent: 10, kind: .text, flags: 0, frame: plainLabel.frame, opacity: 1, interactive: 1)
        views[18] = plainLabel; routeContent.addSubview(plainLabel)
        let menuBox = SceneBox(frame: rUnder.frame)
        menuBox.host = self; menuBox.tag = 19
        s.add(19, parent: 10, kind: .box, flags: 0, frame: menuBox.frame, opacity: 1, interactive: 1)
        views[19] = menuBox; routeContent.addSubview(menuBox)
        for (kind, makeMenu): (String, () -> UIInteraction) in [
            ("edit", { UIEditMenuInteraction(delegate: nil) }),
            ("context", { UIContextMenuInteraction(delegate: menuDelegate) }),
        ] {
            for (tag, target, name, baseFlags): (UInt32, UIView, String, UInt32) in [
                (15, rHover, "hover label", SceneFlag.nativeHover),
                (18, plainLabel, "plain label", 0),
                (19, menuBox, "box", 0),
            ] {
                let isBox = target is SceneBox
                plainLabel.isHidden = target !== plainLabel
                menuBox.isHidden = target !== menuBox
                rHover.isHidden = target !== rHover
                s.nodesMap[tag]?.flags = baseFlags
                s.effects[tag]?.interactive = 1
                applyNativeAppearance(tag)
                let pt = center(of: target, in: window)
                check(window.hitTest(pt, with: nil) === rUnder, "\(name) blocked button before \(kind) menu")
                let menu = makeMenu()
                target.addInteraction(menu)
                applyNativeAppearance(tag)
                check(window.hitTest(pt, with: nil) === target, "\(name) with \(kind) menu lost touch hit")
                s.effects[tag]?.interactive = 0
                applyNativeAppearance(tag)
                check(window.hitTest(pt, with: nil) === rUnder, "\(name) with interactive=0 and \(kind) menu stole touch")
                s.effects[tag]?.interactive = 1
                s.nodesMap[tag]?.flags = baseFlags | SceneFlag.disabled
                applyNativeAppearance(tag)
                check(window.hitTest(pt, with: nil) === rUnder, "disabled \(name) with \(kind) menu stole touch")
                s.nodesMap[tag]?.flags = baseFlags
                target.removeInteraction(menu)
                applyNativeAppearance(tag)
                check(window.hitTest(pt, with: nil) === rUnder, "\(name) kept stealing touch after removing \(kind) menu")
                if !isBox && baseFlags == 0 {
                    check(!target.isUserInteractionEnabled, "plain label kept interaction enabled after removing \(kind) menu")
                }
            }
        }
        plainLabel.removeFromSuperview(); menuBox.removeFromSuperview(); rHover.isHidden = false
        withExtendedLifetime(menuDelegate) {}
        let hitRouteRestored = window.hitTest(center(of: rRestored, in: window), with: nil)
        check(hitRouteRestored === rRestored || hitRouteRestored?.isDescendant(of: rRestored) == true,
              "route pointer-events:auto child inside pointer-events:none parent unhittable: got \(String(describing: hitRouteRestored))")

        // Case 2: Presented modal sheet whose root view is SceneContent mounted outside SessionView.
        let sheetVC = UIViewController()
        let sheetContent = SceneContent()
        sheetContent.host = self
        sheetContent.tag = 20
        sheetContent.backgroundColor = .systemBackground
        sheetVC.view = sheetContent
        let sheet = UINavigationController(rootViewController: sheetVC)
        sheet.setNavigationBarHidden(true, animated: false)
        sheet.modalPresentationStyle = .pageSheet
        modals.navigation[1] = sheet
        var entry = ExactSceneEntry()
        entry.node = 20
        entry.visit = 2
        entry.modal_group = 1
        s.entries = [entry]
        controllers[2] = sheetVC
        s.add(20, parent: -1, kind: .box, flags: 0, frame: bounds)
        let (sBtn, sField, sLink, sUnder, sHover, _, sRestored) = mountControls(in: sheetContent, base: 20, s: s)

        check(published().contains(rBtn), "an unpresented sheet hid the route")
        rootVC.present(sheet, animated: false) {
            window.layoutIfNeeded()
            check(published().isEmpty, "the sheet exposed its presenter to accessibility")
            s.entries[0].order = 1 << 30
            let caption = UIAccessibilityElement(accessibilityContainer: sheetContent)
            let route = self.rootAccessibility { [rBtn, sBtn, caption] }
            check(route.contains { $0 as? UIView === rBtn }, "an undimmed sheet hid the presenter")
            check(!route.contains { $0 as? UIView === sBtn || $0 as? UIAccessibilityElement === caption },
                  "the presenter repeated a sheet control or caption")
            s.entries[0].visit = 3
            check(published().isEmpty, "a stale sheet exposed the presenter")
            s.entries[0].visit = 2
            s.entries[0].order = 0
            check(published().isEmpty, "a raised sheet left the presenter accessible")
            check(!sheetContent.isDescendant(of: self), "sheet setup: expected sheet outside SessionView")
            let hitSheetBtn = window.hitTest(self.center(of: sBtn, in: window), with: nil)
            check(hitSheetBtn === sBtn || hitSheetBtn?.isDescendant(of: sBtn) == true,
                  "sheet opacity=0 SceneButton unhittable: got \(String(describing: hitSheetBtn))")
            let hitSheetField = window.hitTest(self.center(of: sField, in: window), with: nil)
            check(hitSheetField === sField || hitSheetField?.isDescendant(of: sField) == true,
                  "sheet opacity=0 UITextField unhittable: got \(String(describing: hitSheetField))")
            let hitSheetLink = window.hitTest(self.center(of: sLink, in: window), with: nil)
            check(hitSheetLink === sLink || hitSheetLink?.isDescendant(of: sLink) == true,
                  "sheet opacity=0 LinkTextControl unhittable: got \(String(describing: hitSheetLink))")
            let hitSheetUnder = window.hitTest(self.center(of: sHover, in: window), with: nil)
            check(hitSheetUnder === sUnder || hitSheetUnder?.isDescendant(of: sUnder) == true,
                  "sheet hover UILabel swallowed touch instead of hitting button behind: got \(String(describing: hitSheetUnder))")
            let hitSheetRestored = window.hitTest(self.center(of: sRestored, in: window), with: nil)
            check(hitSheetRestored === sRestored || hitSheetRestored?.isDescendant(of: sRestored) == true,
                  "sheet pointer-events:auto child unhittable: got \(String(describing: hitSheetRestored))")
            if #available(iOS 17, *), let owner = sheetContent.window,
               let presentation = sheet.presentationController {
                let original = owner.overrideUserInterfaceStyle
                defer { owner.overrideUserInterfaceStyle = original }
                owner.overrideUserInterfaceStyle = .light
                owner.updateTraitsIfNeeded()
                sheetContent.updateTraitsIfNeeded()
                owner.overrideUserInterfaceStyle = .dark
                check(gradientIsDark(sheetContent), "the sheet gradient missed the pending window override")
                owner.updateTraitsIfNeeded()
                sheetContent.updateTraitsIfNeeded()
                check(sheetContent.traitCollection.userInterfaceStyle == .dark, "the sheet did not inherit dark")
                presentation.traitOverrides.userInterfaceStyle = .light
                let dark = gradientIsDark(sheetContent)
                sheetContent.updateTraitsIfNeeded()
                check(dark == (sheetContent.traitCollection.userInterfaceStyle == .dark),
                      "the sheet gradient disagreed with UIKit’s presentation override")
                if owner === window { check(!dark, "the window overrode the sheet gradient") }
            }
            sheet.dismiss(animated: false) {
                check(published().contains(rBtn), "the dismissed sheet hid the route")
                nav.willMove(toParent: nil)
                nav.view.removeFromSuperview()
                nav.removeFromParent()
                report(failures)
            }
        }
    }
}
"#;
    let probe_swift = probe_swift.replace("// Gesture input", &gesture::swift());
    fs::write(dir.join("Probe.swift"), probe_swift).map_err(|e| e.to_string())?;

    let sdk = exact_apple_tool::sdk_tool(
        "xcrun",
        &exact_apple_tool::strings(&["--sdk", "iphonesimulator", "--show-sdk-path"]),
    )?;
    let triple = "arm64-apple-ios16.0-simulator";
    let stub_obj = dir.join("stubs.o");
    exact_apple_tool::run(
        "xcrun",
        &[
            "clang".into(),
            "-isysroot".into(),
            sdk.clone(),
            "-target".into(),
            triple.into(),
            "-c".into(),
            dir.join("stubs.c").display().to_string(),
            "-I".into(),
            dir.display().to_string(),
            "-o".into(),
            stub_obj.display().to_string(),
        ],
    )?;

    let source = |path: &str| root().join("apple").join(path).display().to_string();
    let executable = bundle.join("HitProbe");
    exact_apple_tool::run_swift(
        &[
            "swiftc".into(),
            "-parse-as-library".into(),
            "-sdk".into(),
            sdk,
            "-target".into(),
            triple.into(),
            "-swift-version".into(),
            "5".into(),
            "-module-name".into(),
            "HitProbe".into(),
            "-D".into(),
            "NAVIGATION".into(),
            "-D".into(),
            "ALERTS".into(),
            "-D".into(),
            "APPEARANCE".into(),
            "-D".into(),
            "VISUAL_STYLE".into(),
            "-D".into(),
            "HOVER".into(),
            "-D".into(),
            "BUTTON".into(),
            "-D".into(),
            "HREFS".into(),
            "-D".into(),
            "FIELD".into(),
            "-D".into(),
            "SCROLL".into(),
            "-import-objc-header".into(),
            dir.join("HitProbe.h").display().to_string(),
            dir.join("Scene.swift").display().to_string(),
            source("swift/App.swift"),
            source("swift/NoTestIdentifiers.swift"),
            source("swift/ScrollTouch.swift"),
            source("swift/ScrollButton.swift"),
            source("selection/ParagraphStorage.swift"),
            source("selection/ParagraphLinks.swift"),
            source("selection/SelectableParagraph.swift"),
            source("swift/Style.swift"),
            source("gradient/NativeGradient.swift"),
            source("gradient/UIKitGradient.swift"),
            source("swift/NativeAppearance.swift"),
            source("swift/Hover.swift"),
            source("swift/ButtonCaption.swift"),
            source("glass/ButtonConfiguration.swift"),
            source("swift/Button.swift"),
            source("swift/Href.swift"),
            source("transform/TransitionTiming.swift"),
            source("transform/TransformHost.swift"),
            source("transform/LayoutPan.swift"),
            source("transform/AxisLayoutPan.swift"),
            source("swift/GestureScroll.swift"),
            source("tool/tests/appearance/Gradient.swift"),
            source("tool/tests/appearance/TransitionChoices.swift"),
            dir.join("Probe.swift").display().to_string(),
            stub_obj.display().to_string(),
            "-o".into(),
            executable.display().to_string(),
        ],
        &dir,
    )?;
    exact_apple_tool::run(
        "/usr/bin/codesign",
        &[
            "--force".into(),
            "--sign".into(),
            "-".into(),
            bundle.display().to_string(),
        ],
    )?;

    let product = build::Product {
        bundle: bundle.clone(),
        executable,
        identifier: id,
        executable_bytes: 0,
        bundle_bytes: 0,
        ledger: Default::default(),
    };
    let mut device = Simulator::named(&format!("hit-probe-{}", std::process::id()))?;
    let outcome = (|| -> Result<()> {
        device.install(&product)?;
        let expected = serde_json::json!({
            "baseline": [],
            "stale-gradient": ["the gradient reversed or missed the box"],
            "flush-gesture": ["gesture drew before the rest of the frame"],
            "omit-fade-shadow": ["the outer shadows did not follow the highlight opacity"],
            "omit-translation-shadow": ["translation missed the shadow"],
            "omit-gesture-shadow": ["outer shadow missed the first gesture sample"],
            "scroll-surface-occludes": ["front scroller hides overflowing control behind it"],
            "unconditional-label-gate": ["plain label with edit menu lost touch hit", "plain label with context menu lost touch hit"],
        });
        let cases = expected
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        let (reports, pid) = device.launch(&product, "result.json", &["--hit-cases", &cases])?;
        device.stop(pid)?;
        assert_eq!(reports, expected);
        eprintln!("SceneContent hit-testing: {reports}");
        Ok(())
    })();
    let deleted = device.delete();
    let _ = fs::remove_dir_all(&dir);
    outcome?;
    deleted
}
