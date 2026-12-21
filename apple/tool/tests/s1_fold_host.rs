#![cfg(target_os = "macos")]

//! LLP 1245.000 S1 and S3 on the iOS simulator, preferring Duo.
//! Compile the fold, controller and scroll hosts with navigation chrome.
//! Check segment and region changes at fixed size, controller-local insets,
//! route moves, keyboard overlap and native scroll adjustment. Negative
//! controls remove region presence, horizontal folds or local sampling.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct SimulatorLease {
    udid: String,
    name: String,
    runtime: String,
    booted_by_us: bool,
    _guard: std::sync::MutexGuard<'static, ()>,
}

static SIM_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Drop for SimulatorLease {
    fn drop(&mut self) {
        if self.booted_by_us {
            let _ = Command::new("xcrun")
                .args(["simctl", "shutdown", &self.udid])
                .output();
        }
    }
}

fn acquire_duo_or_ios_simulator() -> Option<SimulatorLease> {
    let guard = SIM_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let out = Command::new("xcrun")
        .args(["simctl", "list", "devices", "available", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let devices = json.get("devices")?.as_object()?;
    let mut runtimes: Vec<(&String, &serde_json::Value)> = devices
        .iter()
        .filter(|(rt, _)| rt.contains("iOS"))
        .collect();
    // Prefer newest iOS runtime first.
    runtimes.sort_by(|a, b| b.0.cmp(a.0));

    let mut booted_duo: Option<(String, String, String)> = None;
    let mut shutdown_duo: Option<(String, String, String)> = None;
    let mut booted_any: Option<(String, String, String)> = None;
    let mut fallback_iphone: Option<(String, String, String)> = None;

    for (rt, list) in runtimes {
        let Some(arr) = list.as_array() else {
            continue;
        };
        for dev in arr {
            if !dev
                .get("isAvailable")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                continue;
            }
            let Some(udid) = dev.get("udid").and_then(|v| v.as_str()) else {
                continue;
            };
            let state = dev.get("state").and_then(|v| v.as_str()).unwrap_or("");
            let name = dev.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let is_duo = name.contains("Duo");
            if state == "Booted" {
                if is_duo && booted_duo.is_none() {
                    booted_duo = Some((udid.to_owned(), name.to_owned(), rt.clone()));
                } else if booted_any.is_none() {
                    booted_any = Some((udid.to_owned(), name.to_owned(), rt.clone()));
                }
            } else if is_duo && shutdown_duo.is_none() {
                shutdown_duo = Some((udid.to_owned(), name.to_owned(), rt.clone()));
            } else if fallback_iphone.is_none() && name.contains("iPhone") {
                fallback_iphone = Some((udid.to_owned(), name.to_owned(), rt.clone()));
            }
        }
    }

    if let Some((udid, name, runtime)) = booted_duo {
        return Some(SimulatorLease {
            udid,
            name,
            runtime,
            booted_by_us: false,
            _guard: guard,
        });
    }
    if let Some((udid, name, runtime)) = shutdown_duo {
        let boot = Command::new("xcrun")
            .args(["simctl", "boot", &udid])
            .output()
            .ok();
        let ok = boot.as_ref().is_some_and(|b| {
            b.status.success()
                || String::from_utf8_lossy(&b.stderr)
                    .contains("Unable to boot device in current state: Booted")
        });
        if ok {
            let ready = Command::new("xcrun")
                .args(["simctl", "bootstatus", &udid, "-b"])
                .output()
                .ok();
            if ready.as_ref().is_some_and(|r| r.status.success()) {
                return Some(SimulatorLease {
                    udid,
                    name,
                    runtime,
                    booted_by_us: true,
                    _guard: guard,
                });
            }
            let _ = Command::new("xcrun")
                .args(["simctl", "shutdown", &udid])
                .output();
        }
    }
    if let Some((udid, name, runtime)) = booted_any {
        return Some(SimulatorLease {
            udid,
            name,
            runtime,
            booted_by_us: false,
            _guard: guard,
        });
    }
    let (udid, name, runtime) = fallback_iphone?;
    let boot = Command::new("xcrun")
        .args(["simctl", "boot", &udid])
        .output()
        .ok()?;
    if !boot.status.success()
        && !String::from_utf8_lossy(&boot.stderr)
            .contains("Unable to boot device in current state: Booted")
    {
        return None;
    }
    let ready = Command::new("xcrun")
        .args(["simctl", "bootstatus", &udid, "-b"])
        .output()
        .ok()?;
    if !ready.status.success() {
        let _ = Command::new("xcrun")
            .args(["simctl", "shutdown", &udid])
            .output();
        return None;
    }
    Some(SimulatorLease {
        udid,
        name,
        runtime,
        booted_by_us: true,
        _guard: guard,
    })
}

fn sim_sdk() -> String {
    let out = Command::new("xcrun")
        .args(["--sdk", "iphonesimulator", "--show-sdk-path"])
        .output()
        .expect("xcrun --sdk iphonesimulator --show-sdk-path");
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn sim_target() -> String {
    let arch = std::env::consts::ARCH;
    let swift_arch = if arch == "aarch64" { "arm64" } else { "x86_64" };
    format!("{swift_arch}-apple-ios16.0-simulator")
}

fn compile_with_bridge(dir: &Path, sdk: &str, files: &[&Path], out_bin: &Path) {
    let triple = sim_target();
    let root = repo_root();
    let stubs_o = fold_seeds::prepare_fold_bridge(dir, &root, sdk, &triple);
    let probe_h = dir.join("ProbeBridge.h");

    let mut swift = Command::new("xcrun");
    swift
        .args(["--sdk", "iphonesimulator", "swiftc", "-parse-as-library"])
        .args(["-sdk", sdk, "-target", &triple, "-swift-version", "5"])
        .args(["-Xcc", "-DNATIVE_HINTS", "-I"])
        .arg(dir)
        .arg("-I")
        .arg(root.join("apple/include"))
        .arg("-import-objc-header")
        .arg(&probe_h);
    for flag in [
        "VIEWPORT",
        "REFERENCE",
        "NAVIGATION",
        "SCROLL",
        "NAV_CHROME",
    ] {
        swift.args(["-D", flag]);
    }
    let out = swift
        .args(files)
        .arg(&stubs_o)
        .arg("-o")
        .arg(out_bin)
        .output()
        .expect("run swiftc");
    assert!(
        out.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn run_on_sim(sim: &SimulatorLease, bin: &Path) -> std::process::Output {
    Command::new("xcrun")
        .args(["simctl", "spawn", &sim.udid, bin.to_str().unwrap()])
        .output()
        .expect("simctl spawn")
}

const FOLD_HOST_HARNESS: &str = r#"
import Foundation
import UIKit

typealias LaunchAppDelegate = UIResponder
typealias LaunchScreen = UIViewController
func prepareAppTransport(_ screen: ScreenController) {}
func installAppTransport(_ screen: ScreenController, _ view: SessionView) {}
func observeLaunchForeground(_ screen: ScreenController) {}

final class FakeFoldKeyboardGuide: UIKeyboardLayoutGuide {
  var overrideFrame: CGRect = .zero
  override var layoutFrame: CGRect { overrideFrame }
}

final class FakeFoldSafeAreaGuide: UILayoutGuide {
  var overrideFrame: CGRect = .zero
  override var layoutFrame: CGRect { overrideFrame }
}

final class FakeFoldHostView: UIView {
  let fakeKeyboard = FakeFoldKeyboardGuide()
  let fakeSafeArea = FakeFoldSafeAreaGuide()
  var overrideSafeAreaInsets = UIEdgeInsets(top: 59, left: 0, bottom: 34, right: 0)
  override var safeAreaInsets: UIEdgeInsets { overrideSafeAreaInsets }
  override var safeAreaLayoutGuide: UILayoutGuide {
    fakeSafeArea.overrideFrame = bounds.inset(by: overrideSafeAreaInsets)
    return fakeSafeArea
  }
  override var keyboardLayoutGuide: UIKeyboardLayoutGuide { fakeKeyboard }
}

final class ProbeLayout: UICollectionViewCompositionalLayout {
  var invalidations = 0
  override func invalidateLayout(with context: UICollectionViewLayoutInvalidationContext) {
    invalidations += 1
    super.invalidateLayout(with: context)
  }
}

final class ProbeRows: NSObject, UICollectionViewDataSource {
  func collectionView(_ view: UICollectionView, numberOfItemsInSection section: Int) -> Int { 60 }
  func collectionView(_ view: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
    view.dequeueReusableCell(withReuseIdentifier: "row", for: path)
  }
}

final class ProbeScroll: UICollectionView {
  private var safeReads = 0
  private var adjustedReads = 0
  override var safeAreaInsets: UIEdgeInsets {
    safeReads += 1
    return super.safeAreaInsets
  }
  override var adjustedContentInset: UIEdgeInsets {
    adjustedReads += 1
    return super.adjustedContentInset
  }
  func checkGalleryReads(_ host: SessionView) {
    safeReads = 0
    adjustedReads = 0
    // UIKit can consult safeAreaInsets inside adjustedContentInset.
    _ = adjustedContentInset
    _ = safeAreaInsets
    let baseline = (safeReads, adjustedReads)
    safeReads = 0
    adjustedReads = 0
    host.applyReportedInsets()
    FoldHostProbeMain.check(
      (safeReads, adjustedReads) == baseline,
      "repeated parent inset reads for eight galleries, safe \(safeReads), adjusted \(adjustedReads)")
  }

  var contentWrites = 0
  var indicatorWrites = 0
  override var contentInset: UIEdgeInsets { didSet { contentWrites += 1 } }
  override var verticalScrollIndicatorInsets: UIEdgeInsets { didSet { indicatorWrites += 1 } }
  override var horizontalScrollIndicatorInsets: UIEdgeInsets { didSet { indicatorWrites += 1 } }
}

struct ProbeEntry {
  var column: UInt32 = 0
  var modal_group: UInt32 = 0
  var route: UInt32 = 1
  var visit: UInt64 = 42
}
@MainActor func observedKeyboardOverlap(_ host: UIView) -> CGRect? {
  (host.subviews.first { $0 is SessionView } as? SessionView)?.observed
}
@MainActor func usesOwnerKeyboard(_ view: SessionView) -> Bool { true }
@MainActor func usesDocumentRegions(_ view: SessionView) -> Bool { true }
@MainActor func usesOwnerRegions(_ view: SessionView) -> Bool { true }
@MainActor func acceptsOwner(_ view: SessionView, _ route: UInt32) -> Bool { route == 1 }
func bindLinkDestination(_: SessionView, _: UIView) {}
@MainActor func sceneContentDidLayoutHook(_ view: SessionView, _ content: UIView) {
  if let c = content as? SceneContent { view.scheduleOwnerReport(c) }
}
@MainActor func refreshScrollTerms(_ view: SessionView, within owner: UIView? = nil) {
  view.refreshes += 1
  view.onOwnerRefresh?(probe_owner().safe_area.top)
  view.applyReportedInsets(within: owner)
}
@MainActor func usesScrollPadding(_ view: SessionView) -> Bool { view.reportsPadding }
@MainActor func scrollPaddingHook(_ view: SessionView, _ revision: UInt64, _ node: UInt32) -> ExactScrollClearance? {
  view.paddingQueries += 1
  guard revision == 9 && view.views[node] is UIScrollView else { return nil }
  if node == 12, let paid = view.sideCredit { return ExactScrollClearance(padding: paid, credit: paid) }
  return ExactScrollClearance(padding: view.used ?? view.padding, credit: view.padding)
}
@MainActor func usesScrollTerms(_ view: SessionView) -> Bool { view.reportsTerms }
@MainActor func scrollTermsHook(_ view: SessionView, _ revision: UInt64, _ node: UInt32) -> ExactScrollTerms? {
  view.queries.append(node)
  return revision == 9 && view.views[node] is UIScrollView ? view.terms : nil
}

// UIKit can choose either edge inside the frame setter when travel returns.
class ViewportScrollBase: UIScrollView {
  var chooseEnd: Bool?
  override var frame: CGRect {
    didSet {
      if let chooseEnd { contentOffset.x = chooseEnd ? contentSize.width - bounds.width : 0 }
    }
  }
}
struct ReorderClearance: Equatable { let edges: UIEdgeInsets }
final class SessionView: UIView {
  var modals = ProbeSheets()
  var installing = false
  weak var pendingPushOwner: UIViewController?
  func isPushing(_: UIViewController) -> Bool { false }
  var observed: CGRect?
  var scrollInsets = ViewportScrollInsets()
  var policy: ViewportScrollInsets.Policy?
  var reportsTerms = true
  var reportsPadding = true
  var paddingQueries = 0
  var terms = ExactScrollTerms()
  var padding = ExactSafeAreaInsets()
  var sideCredit: ExactSafeAreaInsets?
  var used: ExactSafeAreaInsets?
  var views: [UInt32: UIView] = [:]
  var snapshot: ProbeSnapshot? = ProbeSnapshot()
  var entryByNode: [UInt32: ProbeEntry] = [7: ProbeEntry()]
  var navigation: [UInt32: UINavigationController] = [:]
  var controllers: [UInt64: UIViewController] = [:]
  var top: CGFloat = 106
  func accessibleContent(_ id: UInt32?) -> [Any] { [] }
  func entryContent(_ entry: ProbeEntry) -> CGRect {
    controllers[entry.visit]!.view.bounds.inset(by: UIEdgeInsets(top: top, left: 20, bottom: 34, right: 10))
  }
  let identity: UInt64 = 1
  var session: UnsafeMutableRawPointer? = UnsafeMutableRawPointer.allocate(byteCount: 8, alignment: 8)
  var viewport = CGSize.zero
  var font: Float = 16
  var rotatingFrom: CGSize?
  var applyingFieldRevision = false
  var viewportInsets = UIEdgeInsets.zero
  var viewportUpdatePending = false
  var acknowledgement: CFRunLoopObserver?
  var acknowledgeViewport: ((CFRunLoopObserver?, CFRunLoopActivity) -> Void)?
  var restoredPlacements: [CGSize] = []
  var contentRect: CGRect { bounds }
  var queries: [UInt32] = []
  var refreshes = 0
  var onOwnerRefresh: ((Float) -> Void)?
  var takes = 0
  var refusals: [String] = []

  init(
    frame: CGRect, identity: UInt64 = 1, openAtCreation: Bool = true,
    exactApp: UnsafeMutableRawPointer? = nil, isPrimary: Bool = true, rooted: Bool = false
  ) {
    super.init(frame: frame)
  }
  required init?(coder: NSCoder) { fatalError("unused") }
  deinit { session?.deallocate() }
  func resize(_ frame: CGRect) -> Bool { true }
  func open(_ location: String, launching: Bool = false) {}
  func dispose() {}
  func exportWindowRestorationActivity() -> NSUserActivity? { nil }
  func restoreWindowActivity(_ activity: NSUserActivity) -> Bool { false }
  func syncWindowAuthFence() {}
  func isWindowAtURL(_ url: String) -> Bool { false }
  var nextTake: (() -> Void)?
  func take() {
    takes += 1
    let callback = nextTake
    nextTake = nil
    callback?()
  }
  func sessionError() -> String { "session-error" }
  func refuse(_ msg: String) { refusals.append(msg) }
}

// Concrete Links.swift hooks matching apple/tool/src/build/swift_hooks.rs when fold_env == true.
@MainActor func prepareFoldHost(_ view: SessionView) { FoldHost.ensure(on: view) }
@MainActor func sendViewportSample(
  _ view: SessionView,
  _ session: UnsafeMutableRawPointer,
  _ size: CGSize,
  _ font: Float,
  _ insets: ExactSafeAreaInsets,
  _ changed: Bool
) -> Int32? {
  FoldHost.ensure(on: view).sendSample(
    session: session, view: view, size: size, font: font, insets: insets, changed: changed)
}
@MainActor func engineSplitColumnFrames(
  _ view: SessionView, activeCols: [UInt32], height: CGFloat
) -> [CGRect] {
  FoldHost.columnFrames(session: view.session, activeCols: activeCols, height: height)
}

@main
@MainActor
struct FoldHostProbeMain {
  static func check(_ cond: Bool, _ msg: String) {
    if !cond {
      fputs("FAIL: \(msg)\n", stderr)
      exit(2)
    }
  }

  static func main() {
    let os = UIDevice.current.systemVersion
    print("SIM_OS=\(os)")

    // 1. Continuous 1x1 fold (no divisions, not folded).
    let flat = FoldHost.computeFold(
      bounds: CGRect(x: 0, y: 0, width: 951, height: 669),
      divisions: [],
      hingeFolded: false
    )
    check(flat.posture == 0, "continuous posture must be 0")
    check(flat.cols == 1 && flat.rows == 1, "continuous must be 1x1")
    check(!flat.separating, "continuous must not be separating")
    check(flat.segment_count == 0, "1x1 fold must carry 0 segments")

    // A flat Duo still reports the inactive division. The hinge can change posture
    // before UIKit activates that division, without any change of bounds.
    let panel = CGRect(x: 0, y: 0, width: 951, height: 669)
    let bookBand = CGRect(x: 455.5, y: 0, width: 40, height: 669)
    for bent in [false, true] {
      let pending = FoldHost.computeFold(
        bounds: panel, divisions: [(frame: bookBand, active: false)], hingeFolded: bent)
      check(
        pending.posture == (bent ? 1 : 0) && !pending.separating
          && pending.cols == 1 && pending.rows == 1 && pending.segment_count == 0,
        "inactive division must leave one viewport, hinge bent = \(bent)"
      )
    }

    // UIKit can publish activity after the hinge, with no resize or second hinge event.
    var hinge = FoldHost.Hinge()
    check(!hinge.needsRetry(active: true), "no hinge must not poll")
    hinge.bent = true
    for _ in 0..<5 {
      check(hinge.needsRetry(active: false), "delayed activation requires a retry")
      hinge.bent = true
    }
    check(!hinge.needsRetry(active: false), "same posture cannot renew an exhausted retry budget")
    hinge.bent = false
    check(hinge.needsRetry(active: true), "unfold must retry until the division deactivates")
    check(!hinge.needsRetry(active: false), "stop rechecking when flat")
    hinge.bent = true
    check(hinge.needsRetry(active: false), "a new fold must reset the budget")
    check(!hinge.needsRetry(active: true), "stop rechecking on activation")
    hinge.bent = nil
    check(!hinge.needsRetry(active: true), "detached hinge must not poll")

    // 2. Vertical iPhone Duo fold 2x1 with fractional 455.5pt segments and 40pt hinge band.
    let duo = FoldHost.computeFold(
      bounds: panel, divisions: [(frame: bookBand, active: true)], hingeFolded: true
    )
    check(duo.posture == 1, "Duo fold posture must be 1 (folded)")
    check(duo.cols == 2 && duo.rows == 1, "Duo vertical fold must be 2x1")
    check(duo.separating, "Duo fold must be separating")
    check(duo.hinge_x == 455.5 && duo.hinge_w == 40.0, "Duo hinge_x/w mismatch: \(duo.hinge_x)/\(duo.hinge_w)")
    check(duo.segment_count == 2, "Duo 2x1 fold must emit 2 segments")
    check(
      duo.segments.0.x == 0 && duo.segments.0.y == 0
        && duo.segments.0.width == 455.5 && duo.segments.0.height == 669,
      "left Duo segment mismatch: \(duo.segments.0)"
    )
    check(
      duo.segments.1.x == 495.5 && duo.segments.1.y == 0
        && duo.segments.1.width == 455.5 && duo.segments.1.height == 669,
      "right Duo segment mismatch: \(duo.segments.1)"
    )

    // The scene can still be folded while the band misses a smaller viewport.
    let small = CGRect(x: 21, y: 34, width: 466, height: 678)
    for outside in [
      CGRect(x: 900, y: 34, width: 40, height: 678),
      CGRect(x: 200, y: 712, width: 40, height: 678),
      CGRect(x: 487, y: 360, width: 466, height: 40),
    ] {
      let missed = FoldHost.computeFold(
        bounds: small, divisions: [(frame: outside, active: true)], hingeFolded: false)
      check(!missed.separating && missed.posture == 1 && missed.segment_count == 0,
        "a band outside the viewport must not split it: \(outside)")
    }
    let clipped = FoldHost.computeFold(
      bounds: CGRect(x: 0, y: 0, width: 867, height: 635),
      divisions: [(frame: CGRect(x: 455.5, y: -40, width: 40, height: 740), active: true)],
      hingeFolded: true)
    check(clipped.segments.1.width == 371.5 && clipped.segments.1.height == 635,
      "non-cover viewport must clip the band")
    let partial = FoldHost.computeFold(
      bounds: small,
      divisions: [(frame: CGRect(x: 221, y: 34, width: 40, height: 200), active: true)],
      hingeFolded: true)
    check(partial.cols == 2 && partial.hinge_x == 200 && partial.segments.1.x == 240,
      "a short active division must split in the viewport's coordinates")

    // 3. Zero-width separating crease (width == 0 at x == 450).
    let crease = FoldHost.computeFold(
      bounds: CGRect(x: 0, y: 0, width: 900, height: 680),
      divisions: [(frame: CGRect(x: 450, y: 0, width: 0, height: 680), active: true)],
      hingeFolded: false
    )
    check(crease.posture == 1 && crease.separating, "zero-width crease must be separating & folded")
    check(crease.cols == 2 && crease.rows == 1 && crease.segment_count == 2, "crease must be 2x1")
    check(crease.hinge_x == 450 && crease.hinge_w == 0, "crease hinge must have width 0 at x=450")
    check(
      crease.segments.0.width == 450 && crease.segments.1.x == 450 && crease.segments.1.width == 450,
      "zero-width crease segments mismatch"
    )

    // 4. Horizontal tabletop fold 1x2.
    let tabletop = FoldHost.computeFold(
      bounds: CGRect(x: 0, y: 0, width: 520, height: 680),
      divisions: [
        (frame: bookBand, active: false),
        (frame: CGRect(x: 0, y: 320, width: 520, height: 40), active: true),
      ],
      hingeFolded: true
    )
    check(tabletop.posture == 1 && tabletop.separating, "tabletop must be folded & separating")
    check(tabletop.cols == 1 && tabletop.rows == 2 && tabletop.segment_count == 2, "tabletop must be 1x2; got \(tabletop.cols)x\(tabletop.rows)")
    check(tabletop.hinge_y == 320 && tabletop.hinge_h == 40, "tabletop hinge_y/h mismatch")
    check(
      tabletop.segments.0.y == 0 && tabletop.segments.0.height == 320
        && tabletop.segments.1.y == 360 && tabletop.segments.1.height == 320,
      "tabletop vertical segments mismatch: \(tabletop.segments.0) / \(tabletop.segments.1)"
    )

    let crossed = FoldHost.computeFold(
      bounds: CGRect(x: 0, y: 0, width: 520, height: 680),
      divisions: [(CGRect(x: 200, y: 0, width: 20, height: 680), true),
                  (CGRect(x: 0, y: 320, width: 520, height: 40), true)],
      hingeFolded: true)
    check(crossed.segment_count == 4 && crossed.segments.1.x == 220 && crossed.segments.1.y == 0
      && crossed.segments.2.x == 0 && crossed.segments.2.y == 360 && crossed.segments.3.x == 220
      && crossed.segments.3.y == 360 && crossed.segments.3.width == 300 && crossed.segments.3.height == 320,
      "crossed hinges must emit four segments in row-major order")

    // 5. Layout region sampling on real UIView (iOS 26+/27+ populates present == true).
    let view = SessionView(frame: CGRect(x: 0, y: 0, width: 951, height: 669))
    view.layoutMargins = UIEdgeInsets(top: 12, left: 16, bottom: 14, right: 18)
    view.preservesSuperviewLayoutMargins = false
    let regions = FoldHost.sampleRegions(of: view)
    if #available(iOS 26.0, *) {
      check(regions.present, "iOS 26+/27+ must set ExactLayoutRegions.present = true")
      check(
        regions.edges.1.0.isFinite && regions.edges.1.1.isFinite
          && regions.edges.1.2.isFinite && regions.edges.1.3.isFinite,
        "LayoutMargins region edges must be finite: got \(regions.edges.1)"
      )
      // Also verify fallback contract when a caller reports present == false.
      var fallback = ExactLayoutRegions()
      fallback.present = false
      check(!fallback.present, "fallback regions must report present == false")
    } else {
      check(!regions.present, "below iOS 26 must fall back to present == false")
    }

    // 6. An older SDK builds the continuous fallback even on a newer simulator.
    let divisions = FoldHost.divisions(of: view)
    let edge = FoldHost.verticalBarEdgeCode(of: view)
    let liveFold = FoldHost.ensure(on: view).sampleFold(of: view)
    if #available(iOS 27.1, *), hasHingeSDK {
      check(divisions != nil, "iOS 27.1 must read live divisions")
      check(liveFold.cols >= 1 && liveFold.rows >= 1, "live fold must be valid")
      print("IOS_27_1_APIS_EXECUTED=true")
    } else {
      check(divisions == nil && edge == 0, "continuous fallback must use no hinge APIs")
      check(liveFold.cols == 1 && liveFold.rows == 1, "continuous fallback must have one segment")
    }

    // 7. End-to-end Viewport.swift + FoldHost.swift plumbing through exact_session_resize_placed.
    // Attach FoldHost (installing UIHingeInteraction on iOS 27.1+) on a real UIWindow-backed view.
    let hostWindow = UIWindow(frame: CGRect(x: 0, y: 0, width: 951, height: 669))
    hostWindow.addSubview(view)
    hostWindow.layoutIfNeeded()
    func prepareViewport(_ calls: Int32, _ phase: String) {
      let error = view.prepareOpeningViewport()
      check(error == nil, "prepareOpeningViewport at \(phase): \(String(describing: error))")
      check(probe_sample_calls() == calls, "viewport samples at \(phase): \(probe_sample_calls()), expected \(calls)")
    }
    prepareViewport(1, "initial layout")
    check(probe_insets_calls() == 0, "FoldHost must bypass legacy resize_with_insets; got \(probe_insets_calls())")
    let sent = probe_last_sample()
    check(sent.width == 951 && sent.height == 669, "sent dimensions mismatch: \(sent.width)x\(sent.height)")
    if #available(iOS 26.0, *) {
      check(sent.regions.present, "sent ExactViewportSample must carry regions.present = true on iOS 26+")
    }
    prepareViewport(1, "unchanged geometry")

    view.layoutMargins = UIEdgeInsets(top: 24, left: 20, bottom: 22, right: 20)
    view.layoutIfNeeded()
    if #available(iOS 26.0, *) {
      prepareViewport(2, "new margins")
    }

    // 8. Column rects C ABI query through FoldHost.columnFrames.
    var cRects = [
      ExactColumnRect(column: 0, x_px: 0, width_px: 456, visible: true),
      ExactColumnRect(column: 1, x_px: 496, width_px: 455, visible: true),
    ]
    cRects.withUnsafeBufferPointer { probe_set_column_rects($0.baseAddress, $0.count) }
    let frames = engineSplitColumnFrames(view, activeCols: [0, 1], height: 669)
    check(frames.count == 2, "expected 2 split column frames")
    check(frames[0] == CGRect(x: 0, y: 0, width: 456, height: 669), "col 0 frame mismatch: \(frames[0])")
    check(frames[1] == CGRect(x: 496, y: 0, width: 455, height: 669), "col 1 frame mismatch: \(frames[1])")

    // A keyboard fit publishes this height inside the animation. A new width waits for layout.
    let original = view.frame
    view.frame.size.height = 441
    view.scheduleViewportUpdate()
    view.applyingFieldRevision = true
    view.publishPendingViewport(forKeyboard: true)
    check(view.viewportUpdatePending, "resize lost during an edit")
    view.applyingFieldRevision = false
    view.publishPendingViewport(forKeyboard: true)
    check(probe_last_sample().height == 441 && !view.viewportUpdatePending, "delayed keyboard viewport")
    view.frame.size = CGSize(width: 950, height: 486)
    view.scheduleViewportUpdate()
    view.publishPendingViewport(forKeyboard: true)
    check(probe_last_sample().width == 951 && view.viewportUpdatePending, "published a transient width")
    view.frame = original
    view.publishPendingViewport()
    check(probe_last_sample().height == 669, "lost the queued viewport")

    // 9. Sample the open keyboard and any gap left by the host.
    let kbHost = FakeFoldHostView(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let kbChild = UIView(frame: kbHost.bounds)
    kbHost.addSubview(kbChild)
    func sampleKeyboard(_ height: CGFloat) -> Float {
      kbHost.fakeKeyboard.overrideFrame = CGRect(x: 0, y: 844 - height, width: 390, height: height)
      return FoldHost.sampleKeyboardHeight(of: kbChild)
    }
    check(sampleKeyboard(34) == 0, "a keyboard resting on the safe area must report 0")
    check(sampleKeyboard(336) == 336, "open keyboard height mismatch")
    for paid in [0, 34, 336, 400] {
      kbChild.frame = CGRect(x: 0, y: 62, width: 390, height: 844 - 62 - CGFloat(paid))
      let height = FoldHost.sampleKeyboardHeight(of: kbChild)
      check(height == 336 && FoldHost.keyboardGap(of: kbChild, height: height) == min(336, Float(paid)),
        "only the keyboard overlap inside the placed session reaches readers")
    }
    kbHost.overrideSafeAreaInsets = .zero
    check(sampleKeyboard(0) == 0, "zero safe area and closed keyboard must report 0")

    // A real SceneContent callback reports the current controller after layout.
    probe_contain()
    let controller = UIViewController()
    let content = SceneContent(frame: CGRect(x:0,y:0,width:390,height:844))
    content.tag = 7
    controller.view = content
    view.controllers[42] = controller
    view.addSubview(content)
    content.host = view
    content.layoutSubviews()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() > 0, "layout did not report the mounted owner")
    check(probe_owner_keyboard() == 0, "dismissed controller keyboard \(probe_owner_keyboard()), guide \(content.keyboardLayoutGuide.layoutFrame), bounds \(content.bounds), host \(hostWindow.bounds)")
    let owner = probe_owner()
    check(owner.cover == 0 && owner.width == 390 && owner.height == 844, "owner allocation")
    check(owner.safe_area.top == 106 && owner.safe_area.bottom == 34 && owner.safe_area.left == 20 && owner.safe_area.right == 10, "owner edges")
    if #available(iOS 26.0, *) {
      content.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 0, leading: 37, bottom: 0, trailing: 53)
      view.scheduleOwnerReport(content)
      RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
      let actual = probe_regions()
      let expected = content.edgeInsets(for: .margins())
      check(actual.present && actual.edges.1.1 == Float(expected.right) &&
        actual.edges.1.3 == Float(expected.left), "wrong controller regions")
    }
    let minimum = controller.systemMinimumLayoutMargins
    let rtl = content.effectiveUserInterfaceLayoutDirection == .rightToLeft
    check(probe_min_left() == Float(rtl ? minimum.trailing : minimum.leading) &&
      probe_min_right() == Float(rtl ? minimum.leading : minimum.trailing), "controller minimums")
    verifyControllerMinimum(view, controller)
    verifyNativeChain(view, content)
    verifyDocumentChain()
    let beforeBurst = probe_owner_calls()
    let beforeTakes = view.takes
    for i in 0..<8 {
      view.top = 106 - CGFloat(i)
      content.layoutSubviews()
      content.safeAreaInsetsDidChange()
      view.scheduleOwnerReport(content)
    }
    // One final sample after acknowledgement, including changes after the last callback.
    view.top = 68
    view.observed = content.convert(CGRect(x:0, y:824, width:390, height:328), to:hostWindow)
    check(probe_owner_calls() == beforeBurst, "owner reentered during layout")
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    let burst = probe_owner_calls() - beforeBurst
    print("owner reports for 24 notifications: \(burst)")
    check(burst == 1 && view.takes == beforeTakes + 1, "duplicate owner reports: \(burst)")
    check(probe_owner().safe_area.top == 68, "owner used intermediate geometry")
    check(probe_owner_keyboard() == 20, "keyboard inside the controller band was lost")
    view.observed = .zero
    view.top = 47
    content.safeAreaInsetsDidChange()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_keyboard() == 0, "stale overlap after dismissal")
    check(probe_owner().safe_area.top == 47, "collapse at fixed bounds")
    let beforeNext = probe_owner_calls()
    view.nextTake = {
      view.top = 106
      content.safeAreaInsetsDidChange()
    }
    content.layoutSubviews()
    drainOwnerReports()
    check(probe_owner_calls() == beforeNext + 2 && probe_owner().safe_area.top == 106,
      "expected two owner reports ending at 106, got \(probe_owner_calls() - beforeNext) at \(probe_owner().safe_area.top)")

    sheetInsets()

    let other = SceneContent(frame: CGRect(x:0,y:0,width:220,height:500))
    other.tag = 8
    let secondary = UIViewController()
    secondary.view = other
    view.controllers[43] = secondary
    view.entryByNode[8] = ProbeEntry(visit: 43)
    view.addSubview(other)
    other.layoutIfNeeded()
    other.host = view
    let paired = probe_owner_calls()
    content.layoutSubviews()
    other.layoutSubviews()
    content.safeAreaInsetsDidChange()
    other.safeAreaInsetsDidChange()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() == paired + 1 && probe_second_calls() == 1,
      "one pane displaced another pane's report")
    other.host = nil
    other.removeFromSuperview()
    view.controllers[43] = nil
    view.entryByNode[8] = nil

    let remount = probe_owner_calls()
    view.snapshot?.generation = 1
    content.layoutSubviews()
    view.snapshot?.generation = 2
    content.safeAreaInsetsDidChange()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() == remount + 1, "retired generation masked the new mount")

    let calls = probe_owner_calls()
    content.layoutSubviews()
    view.entryByNode[7]?.route = 0
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() == calls, "disabled route reported an owner")
    view.entryByNode[7]?.route = 1
    content.layoutSubviews()
    content.host = nil
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() == calls, "detached host reported an owner")
    content.host = view
    content.layoutSubviews()
    view.entryByNode[7]?.visit = 44
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(probe_owner_calls() == calls, "retired visit reported an owner")
    view.entryByNode[7]?.visit = 42
    content.layoutSubviews()
    view.snapshot?.generation = 3
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    content.host = nil
    check(probe_owner_calls() == calls && view.refusals.isEmpty, "retired owner callback escaped")

    // A scrolling child of a controller receives the moving band directly from UIKit.
    let nativeWindow = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let parent = UIViewController()
    nativeWindow.rootViewController = parent
    parent.additionalSafeAreaInsets.right = 84
    let child = UIViewController()
    parent.addChild(child)
    let layout = ProbeLayout { _, environment in
      NSCollectionLayoutSection.list(using: .init(appearance: .insetGrouped), layoutEnvironment: environment)
    }
    let native = ProbeScroll(frame: nativeWindow.bounds, collectionViewLayout: layout)
    native.register(UICollectionViewListCell.self, forCellWithReuseIdentifier: "row")
    let rows = ProbeRows()
    defer { withExtendedLifetime(rows) {} }
    native.dataSource = rows
    child.view = native
    parent.view.addSubview(native)
    child.didMove(toParent: parent)
    nativeWindow.isHidden = false
    native.alwaysBounceVertical = true
    native.contentInset.top = 3
    let session = SessionView(frame: native.bounds)
    session.views[11] = native
    session.snapshot?.header.revision = 9
    session.locateScrollInset(11, under: session)
    nativeWindow.layoutIfNeeded()
    native.layoutIfNeeded()
    check(native.contentSize.height > native.bounds.height && native.safeAreaInsets.right >= 84,
      "grouped list must scroll under a side band")
    exerciseTitleLayout()
    appendedRows()
    appendedCards()
    nativeInsets(parent.view)
    exchangedInsets(parent.view)
    let initialTop = native.safeAreaInsets.top
    for depth: CGFloat in [8, 16, 24, 8] {
      child.additionalSafeAreaInsets.top = depth
      nativeWindow.layoutIfNeeded()
      native.layoutIfNeeded()
      let top = native.safeAreaInsets.top
      check(abs(top - initialTop - depth) < 0.5, "controller top did not move: \(top) base \(initialTop)")
      let automatic = native.adjustedContentInset.top - native.contentInset.top
      check(abs(automatic - top) < 0.5, "expected UIKit adjustment of \(top), got \(automatic)")
      session.terms.overlap.top = Float(top)
      let invalidations = layout.invalidations
      let writes = (native.contentWrites, native.indicatorWrites)
      session.applyReportedInsets()
      native.layoutIfNeeded()
      check(layout.invalidations == invalidations, "writer invalidated the grouped list")
      check(native.contentInsetAdjustmentBehavior == .automatic, "ordinary scroll lost automatic adjustment")
      check(native.automaticallyAdjustsScrollIndicatorInsets && native.verticalScrollIndicatorInsets == .zero,
        "UIKit owns the ordinary indicator")
      check(native.contentInset.top == 3 && native.adjustedContentInset.top == top + 3, "top counted twice")
      check(writes == (native.contentWrites, native.indicatorWrites), "moving native edge rewrote insets")
    }
    nestedStrip(native, controller: child)
    let paid = native.safeAreaInsets.top
    session.padding.top = 4
    session.applyReportedInsets()
    check(native.adjustedContentInset.top == paid - 1, "document padding cleared twice")
    check(session.scrollInsets.applied[11]?.reorder.edges.top == 4,
      "automatic inset lost the credited part")
    check(native.verticalScrollIndicatorInsets == .zero, "padding changed the automatic indicator")
    let writes = native.contentWrites
    session.applyReportedInsets()
    check(native.contentWrites == writes, "unchanged padding rewrote insets")
    session.padding.top = 0
    session.applyReportedInsets()
    check(native.contentInset.top == 3, "removing padding lost the app contribution")
    session.terms.overlap.top = Float(paid + 15)
    session.applyReportedInsets()
    check(native.contentInset.top == 18 && native.adjustedContentInset.top == paid + 18,
      "only extra clearance over the native inset is written")
    check(native.verticalScrollIndicatorInsets.top == 15, "indicator lost extra clearance")
    native.contentInset.top += 4
    session.retireScrollInset(11, native, keepingDisplay: false)
    check(native.contentInset.top == 7 && native.verticalScrollIndicatorInsets == .zero,
      "withdrawal must preserve a later authored inset")
    check(native.contentInsetAdjustmentBehavior == .automatic && native.automaticallyAdjustsScrollIndicatorInsets,
      "reused scroll lost its native policies")
    native.contentInsetAdjustmentBehavior = .never
    native.automaticallyAdjustsScrollIndicatorInsets = false
    native.horizontalScrollIndicatorInsets.right = 2
    session.locateScrollInset(11, under: session)
    session.terms.overlap.right = 84
    session.applyReportedInsets()
    check(native.contentInset.top == paid + 22 && native.horizontalScrollIndicatorInsets.right == 86,
      "explicit manual policies must receive full overlap")
    session.retireScrollInset(11, native, keepingDisplay: false)
    check(native.contentInset.top == 7 && native.horizontalScrollIndicatorInsets.right == 2,
      "withdrawal did not restore the horizontal indicator")
    check(native.contentInsetAdjustmentBehavior == .never && !native.automaticallyAdjustsScrollIndicatorInsets,
      "manual adjustment was overridden")
    nativeWindow.isHidden = true

    // The document can absorb all keyboard clearance. The final row
    // should follow the keyboard only when the user was at the end.
    let typing = SessionView(frame:.zero)
    typing.snapshot?.header.revision = 9
    let messages = UIScrollView(frame:CGRect(x:0,y:0,width:360,height:400))
    messages.contentSize = CGSize(width:1000,height:1000)
    typing.views[11] = messages
    typing.locateScrollInset(11, under:typing)
    for start: CGFloat in [500,600] {
      messages.contentOffset = CGPoint(x: start + 40, y:start)
      for height: CGFloat in [280,0] {
        let saved = ViewportScrollInsets.Position(messages)
        typing.terms.keyboard.bottom = Float(height)
        typing.padding.bottom = Float(height)
        typing.terms.overlap.right = Float(height / 10)
        typing.padding.right = Float(height / 10)
        messages.contentSize = CGSize(width:1000 + height / 10,height:1000 + height)
        typing.applyReportedInsets([11:saved])
        let expected = start == 600 ? CGPoint(x:640 + height / 10, y:600 + height) : CGPoint(x:540,y:500)
        check(messages.contentOffset == expected, "trailing padding lost the reading position")
        check(messages.contentInset == .zero, "fully credited keyboard changed content insets")
        check(messages.verticalScrollIndicatorInsets.bottom == height, "keyboard obscured the indicator")
      }
    }

    // A style switch can change which edge is paying while leaving all
    // document frames unchanged. Only the native inset should move.
    let same = SessionView(frame:.zero)
    same.snapshot?.header.revision = 9
    let middle = UIScrollView(frame:CGRect(x:0,y:0,width:360,height:400))
    middle.contentSize = CGSize(width:1000,height:1000)
    same.views[11] = middle
    same.locateScrollInset(11, under:same)
    same.terms.overlap.top = 32
    same.terms.overlap.left = 32
    same.used = same.terms.overlap
    same.applyReportedInsets()
    let marker = UIView(frame:CGRect(x:532,y:532,width:20,height:20))
    middle.addSubview(marker)
    middle.contentOffset = CGPoint(x:500,y:500)
    for amount: Float in [32,0,32] {
      same.padding.top = amount
      same.padding.left = amount
      same.applyReportedInsets()
      check(middle.contentInset.top == CGFloat(32 - amount), "unchanged padding lost the source switch")
      check(marker.frame.origin.x - middle.contentOffset.x == 32 &&
        marker.frame.origin.y - middle.contentOffset.y == 32, "equal padding moved the reader")
    }

    // Removing a 32-point inset as another 8 points of content disappear can shorten
    // both final ranges beyond the saved reading position.
    let adjusted = SessionView(frame:.zero)
    let reader = UIScrollView(frame: CGRect(x:0,y:0,width:360,height:400))
    reader.contentSize = CGSize(width:1000,height:1000)
    adjusted.views[11] = reader
    adjusted.snapshot?.header.revision = 9
    adjusted.locateScrollInset(11, under: adjusted)
    adjusted.terms.overlap.top = 32
    adjusted.terms.overlap.left = 32
    adjusted.padding.top = 32
    adjusted.padding.left = 32
    adjusted.applyReportedInsets()
    reader.contentOffset = CGPoint(x:636,y:596)
    let saved = ViewportScrollInsets.Position(reader)
    reader.contentSize = CGSize(width:960,height:960)
    adjusted.padding = ExactSafeAreaInsets()
    adjusted.applyReportedInsets([11:saved])
    check(reader.contentOffset == CGPoint(x:600,y:560), "reader outside final range")

    let port = UIScrollView(frame: CGRect(x:0,y:0,width:360,height:400))
    port.contentSize = CGSize(width:360,height:1000)
    port.contentInset.bottom = 6
    port.verticalScrollIndicatorInsets.bottom = 2
    port.contentOffset.y = 120
    view.views[11] = port
    view.snapshot?.header.revision = 9
    let group = UIView(frame: content.bounds)
    content.addSubview(group)
    group.addSubview(port)
    view.locateScrollInset(11, under: group)
    let neighbor = UIScrollView(frame: port.frame)
    neighbor.contentSize = port.contentSize
    neighbor.contentOffset.y = 90
    view.addSubview(other)
    other.addSubview(neighbor)
    view.views[12] = neighbor
    view.locateScrollInset(12, under: other)
    content.layoutIfNeeded()
    probe_cover()
    content.host = view
    view.snapshot?.generation = 2
    // Mounting alone can move the offset by the top inset. The neighboring
    // controller must retain its own native adjustment throughout the reports.
    let nativeTop = port.adjustedContentInset.top
    let portOrigin = port.contentOffset
    check(portOrigin.y + nativeTop == 120, "list lost its initial position")
    let neighborTop = neighbor.adjustedContentInset.top
    let neighborOrigin = neighbor.contentOffset
    check(neighborOrigin.y + neighborTop == 90, "neighbor lost its initial position")
    let beforeOwner = view.takes
    for top: Float in [106, 47, 0] {
      let beforeRefresh = view.refreshes
      view.queries.removeAll()
      view.terms.overlap.top = top
      content.layoutSubviews()
      content.safeAreaInsetsDidChange()
      RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
      check(view.refreshes == beforeRefresh + 1, "idle owner repeated the scroll pass")
      print("scroll queries per local callback: \(view.queries.sorted())")
      check(view.queries == [11], "local callback read unrelated scrolls: \(view.queries.sorted())")
      check(neighbor.contentInset == .zero && neighbor.verticalScrollIndicatorInsets == .zero
          && neighbor.adjustedContentInset.top == neighborTop && neighbor.contentOffset == neighborOrigin,
        "one controller moved another controller's rows")
      check(view.takes == beforeOwner && probe_owner().cover == 1, "unexpected cover revision")
      check(port.adjustedContentInset.top == max(nativeTop, CGFloat(top)) && port.contentOffset == portOrigin,
        "idle owner changed the reading position or left stale content")
      check(port.verticalScrollIndicatorInsets.top == max(0, CGFloat(top) - port.safeAreaInsets.top),
        "idle owner left stale indicators")
    }
    // Reparent an ancestor without remounting the scroll view. The next
    // report must use the live view tree even when the scene is unchanged.
    other.addSubview(group)
    view.queries.removeAll()
    content.layoutSubviews()
    RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
    check(view.queries.isEmpty, "moved group still belonged to its old controller")
    check(view.scrollInsets.mounted[12] == true, "local pass cleared another pane's mount")
    let movedTop = max(neighbor.adjustedContentInset.top, port.adjustedContentInset.top) + 47
    view.terms.overlap.top = Float(movedTop)
    view.applyReportedInsets()
    check(view.scrollInsets.mounted.isEmpty, "window pass left pending mounts")
    check(view.queries.sorted() == [11, 12], "window refresh missed a pane")
    check(neighbor.adjustedContentInset.top == movedTop && port.adjustedContentInset.top == movedTop,
      "window refresh missed a moved group")
    view.terms.overlap.top = 0
    view.applyReportedInsets()
    view.retireScrollInset(12, neighbor, keepingDisplay: false)
    view.views[12] = nil
    port.removeFromSuperview()
    other.removeFromSuperview()
    content.host = nil
    // Controller clearance paid by the document scrolls away with the rows.
    let cards = SessionView(frame: CGRect(x:0,y:0,width:360,height:400))
    cards.frame.origin = CGPoint(x: 12, y: 132)
    nativeWindow.addSubview(cards)
    let list = ViewportScroll(frame: cards.bounds)
    list.tag = 11
    list.contentSize = CGSize(width:500,height:900)
    list.contentInsetAdjustmentBehavior = .never
    list.automaticallyAdjustsScrollIndicatorInsets = false
    cards.addSubview(list)
    cards.views[11] = list
    cards.snapshot?.header.revision = 9
    let whole = list.accessibilityFrame
    cards.locateScrollInset(11, under: cards)
    cards.terms.overlap.top = 64
    cards.terms.overlap.left = 24
    cards.terms.overlap.right = 16
    cards.terms.overlap.bottom = 34
    cards.terms.keyboard.bottom = 140
    cards.padding = cards.terms.overlap
    cards.padding.bottom = 140
    cards.used = cards.padding
    cards.used?.top = 110
    cards.applyReportedInsets()
    list.contentOffset = CGPoint(x:40,y:90)
    var g = [Double](repeating: 0, count: 9)
    func sampleList(_ top: Double = 64) {
      let queries = cards.queries.count
      let credit = cards.scrollInsets.applied[11]?.reorder.edges ?? .zero
      check(reorderViewport(list, in: cards, &g, credit: credit), "missing reorder list")
      let area = CGRect(x:24, y:top, width:320, height:260-top)
      let screen = UIAccessibility.convertToScreenCoordinates(cards.convert(area, to: nativeWindow), in: nativeWindow)
      check(list.accessibilityFrame == screen,
        "accessibility entered covered space: \(list.accessibilityFrame) expected \(screen)")
      check(cards.queries.count == queries, "drag or accessibility re-read scroll terms")
      check(g[0] == 24 && g[1] == top && g[2] == 320 && g[3] == 260 - top,
        "drag entered controller or keyboard coverage: \(g)")
      check(g[1] - g[8] - g[4] == -90 && g[7] == -40, "document moved with the drag edge")
    }
    sampleList()
    check(g[4] == 90 && g[5] == 500 && g[8] == 64, "credit invented scroll travel")
    cards.terms.overlap.top = 96
    cards.padding.top = 96
    cards.applyReportedInsets()
    sampleList(96)
    check(g[8] == 96 && g[4] == 90 && g[5] == 500, "stale credit at equal padding")
    cards.terms.overlap.top = 64
    cards.padding.top = 32
    cards.applyReportedInsets()
    sampleList()
    check(g[4] == 122 && g[8] == 32, "partial credit applied twice")
    cards.padding = ExactSafeAreaInsets()
    cards.applyReportedInsets()
    sampleList()
    check(g[4] == 154 && g[5] == 704 && g[8] == 0, "lost native travel after padding switched")
    exerciseSignedClearance(cards, list)
    // The nested port owns its own clearance, even under the scrolled list.
    let inner = SessionView(frame: CGRect(x: 80, y: 180, width: 180, height: 120))
    list.addSubview(inner)
    let strip = ViewportScroll(frame: inner.bounds)
    strip.tag = 11
    strip.contentInsetAdjustmentBehavior = .never
    strip.contentInset.top = 8
    strip.verticalScrollIndicatorInsets.bottom = 9
    inner.addSubview(strip)
    inner.views[11] = strip
    inner.snapshot?.header.revision = 9
    inner.locateScrollInset(11, under: inner)
    inner.terms.overlap.right = 18
    inner.terms.keyboard.bottom = 20
    inner.applyReportedInsets()
    let usable = CGRect(x: 0, y: 0, width: 162, height: 100)
    let placed = inner.convert(usable, to: nativeWindow)
    let expected = UIAccessibility.convertToScreenCoordinates(placed, in: nativeWindow)
    check(strip.accessibilityFrame == expected,
      "nested accessibility used outer clearance or unrelated margins: \(strip.accessibilityFrame) expected \(expected)")
    inner.removeFromSuperview()
    cards.terms.keyboard.bottom = 360
    cards.padding.bottom = 360
    cards.used?.bottom = 360
    cards.applyReportedInsets()
    let covered = cards.scrollInsets.applied[11]?.reorder.edges ?? .zero
    check(reorderViewport(list, in: cards, &g, credit: covered) && g[3] == 0,
      "a keyboard covering the last row left an active target")
    check(list.accessibilityFrame == .zero, "a fully covered list still had an accessibility frame")
    cards.retireScrollInset(11, list, keepingDisplay: false)
    check(cards.scrollInsets.applied[11] == nil, "reused list retained reorder clearance")
    check(list.accessibilityFrame == whole, "retired scroll kept its owner's coverage")
    cards.removeFromSuperview()
    let embedded = SessionView(frame: CGRect(x:0, y:59, width:390, height:751))
    kbHost.addSubview(embedded)
    embedded.snapshot?.header.revision = 9
    // Mount under the new owner so UIKit drops the previous controller’s safe area.
    embedded.addSubview(port)
    embedded.views[11] = port
    embedded.locateScrollInset(11, under: embedded)
    // The placed-session report already deducted the 34-point host gap.
    embedded.terms.keyboard.bottom = 294
    embedded.applyScrollInsets(cover:false,barChanges:[])
    check(port.contentInset.bottom == 300, "host already cleared 34 points beneath the session")
    embedded.padding.bottom = 294
    embedded.applyScrollInsets(cover:false,barChanges:[])
    check(port.contentInset.bottom == 6, "keyboard padding counted twice")
    check(port.verticalScrollIndicatorInsets.bottom == 296, "padding consumed the indicator clearance")
    embedded.padding.bottom = 0
    embedded.terms.keyboard.bottom = 0
    embedded.applyScrollInsets(cover:false,barChanges:[])
    embedded.removeFromSuperview()
    view.terms.reach.bottom = 34
    let keyboardOrigin = port.contentOffset
    let keyboardTop = port.adjustedContentInset.top
    check(keyboardOrigin.y + keyboardTop == 120, "lost position before keyboard update")
    for keyboard: Float in [328, 328, 0] {
      view.terms.keyboard.bottom = keyboard
      view.applyScrollInsets(cover:true,barChanges:[])
      let delta: CGFloat = keyboard == 0 ? 0 : 294
      check(port.contentInset.bottom == 6 + delta, "keyboard delta or duplicated clearance")
      check(port.verticalScrollIndicatorInsets.bottom == 2 + delta, "indicator delta")
      check(port.contentOffset == keyboardOrigin && port.adjustedContentInset.top == keyboardTop,
        "keyboard changed reading position")
    }
    port.contentOffset.y = 606
    view.terms.keyboard.bottom = 328
    view.applyScrollInsets(cover:true,barChanges:[])
    check(port.contentOffset.y == 900, "lost bottom anchor")
    view.snapshot?.header.revision = 10
    view.terms.keyboard.bottom = 0
    view.applyScrollInsets(cover:true,barChanges:[])
    check(port.contentInset.bottom == 300, "stale terms overwrote live scroll")
    view.retireScrollInset(11, port, keepingDisplay: true)
    check(port.contentInset.bottom == 300 && port.verticalScrollIndicatorInsets.bottom == 296
      && port.contentOffset.y == 900, "guarded pop changed the outgoing list before detachment")
    check(view.scrollInsets.applied.isEmpty && view.scrollInsets.routes.isEmpty,
      "outgoing list left a contribution on a reusable id")
    rotatingOwner()
    unchangedPlacement()
    movingScrollGroup()
    movingUnreportedGroup()
    headerSearchOrigin()
    movingTitle()
    foldLayoutAnimation()
    FoldHost.detach(from: view)
    print("S1_FOLD_HOST_SIM_PASSED")
    exit(0)
  }
}
"#;

#[path = "navigation/fold_seeds.rs"]
mod fold_seeds;

#[test]
fn fold_host_and_viewport_verify_regions_segments_and_w1_seeds_on_simulator_1245() {
    let root = repo_root();
    let app_src = fs::read_to_string(root.join("apple/swift/App.swift"))
        .unwrap()
        .replacen(
            "@main\nfinal class AppDelegate",
            "final class AppDelegate",
            1,
        );
    let fold_src = fs::read_to_string(root.join("apple/swift/FoldHost.swift")).unwrap();
    let vp_src = fs::read_to_string(root.join("apple/swift/Viewport.swift")).unwrap();
    let search = include_str!("../../swift/HeaderSearch.swift")
        .split_once("\n#if SCROLL && VIEWPORT\n")
        .unwrap()
        .1
        .split_once("\n  @MainActor\n  private func headerSearchOrigin")
        .unwrap()
        .0;
    let probe = include_str!("navigation/HeaderSearchOrigin.swift");
    let bounds = include_str!("../../swift/Style.swift")
        .split_once("final class SceneScroll: SceneScrollBase {")
        .unwrap()
        .1
        .split_once("  override func layoutSubviews()")
        .unwrap()
        .0;
    use fold_seeds::{CLOCK, STRIPS};
    let reports = include_str!("../../swift/Reports.swift");
    let axis = &reports[reports.find("struct ScrollOrigins").unwrap()
        ..reports
            .find("extension SessionView: UIScrollViewDelegate")
            .unwrap()];
    let hooks = include_str!("../src/build/window_hooks.rs");
    let clip = &hooks[hooks.find("@MainActor func stripBacking").unwrap()
        ..hooks.find("@MainActor func scrollPaddingHook").unwrap()];
    let completion = &reports[..reports.find("struct ScrollReport").unwrap()];
    let axis =
        format!("typealias ReportingScrollBase = UIScrollView\ntypealias SceneContentBase = UIView\n{completion}\n{clip}\n{axis}");
    let backing = axis.replace("stripClipWidth(s as UIView, port.width)", "port.width");
    assert_ne!(backing, axis);
    let sheets = include_str!("navigation/SheetInsets.swift");
    let title = include_str!("navigation/TitleMotion.swift");
    let chain = concat!(
        include_str!("navigation/BackTransition.swift"),
        include_str!("navigation/NativeChain.swift"),
        include_str!("../../swift/KeyboardEdges.swift"),
        include_str!("../../swift/ScrollGeometry.swift"),
    );
    let anim = include_str!("navigation/FoldLayoutAnimation.swift");
    let (geometry, _) = include_str!("../../swift/GestureBridge.swift")
        .split_once("@MainActor\nprivate func resizeHeightDrag")
        .unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let app_path = tmp.path().join("App.swift");
    let fold_path = tmp.path().join("FoldHost.swift");
    let vp_path = tmp.path().join("Viewport.swift");
    let owner_path = tmp.path().join("ContentOwners.swift");
    let owners = concat!(
        include_str!("../../swift/ControllerSample.swift"),
        include_str!("../../swift/ContentOwners.swift")
    );
    fs::write(&owner_path, owners).unwrap();
    let harness_path = tmp.path().join("Harness.swift");
    let bin = tmp.path().join("s1_fold_host_bin");

    fs::write(&app_path, &app_src).unwrap();
    fs::write(&fold_path, &fold_src).unwrap();
    fs::write(&vp_path, &vp_src).unwrap();
    let sdk = sim_sdk();
    let source = exact_apple_tool::build::fold_sdk_source(&sdk).unwrap();
    let hinge = source.ends_with("FoldHinge.swift");
    let sidebar = if hinge {
        include_str!("../../swift/TabSidebar.swift")
    } else {
        ""
    };
    fs::write(
        &harness_path,
        format!("{geometry}\n{FOLD_HOST_HARNESS}\n{search}\n{probe}\n{axis}\nclass MountedScroll: ViewportScroll {{{bounds}}}\n{STRIPS}\n{CLOCK}\n{sheets}\n{title}\n{chain}\n{sidebar}\n{anim}\nprivate let hasHingeSDK = {hinge}\n"),
    )
    .unwrap();
    let compile = |fold: &Path, out: &Path| {
        compile_with_bridge(
            tmp.path(),
            &sdk,
            &[
                &source,
                &app_path,
                fold,
                &vp_path,
                &owner_path,
                &root.join("apple/swift/SessionChain.swift"),
                &root.join("apple/swift/NativeChain.swift"),
                &root.join("apple/swift/AdjacentBar.swift"),
                &root.join("apple/swift/ViewGeometry.swift"),
                &root.join("apple/swift/ViewMargins.swift"),
                &root.join("apple/swift/ControllerMargins.swift"),
                &harness_path,
            ],
            out,
        );
    };
    compile(&fold_path, &bin);
    let harness = fs::read_to_string(&harness_path).unwrap();
    fs::write(&harness_path, harness.replace(&axis, &backing)).unwrap();
    let backing_bin = tmp.path().join("backing_axis");
    compile(&fold_path, &backing_bin);
    let stale = harness
        .replace(
            "pendingSample = true",
            "let queued = readerRevision\n    pendingSample = true",
        )
        .replace(
            "let host = self.readerHost,",
            "let host = self.readerHost, self.readerRevision == queued,",
        );
    fs::write(&harness_path, stale).unwrap();
    let remount_bin = tmp.path().join("scroll_remount");
    compile(&fold_path, &remount_bin);
    fs::write(&harness_path, harness).unwrap();

    let viewport_seed = |name: &str, target: &str, replacement: &str| {
        let changed = vp_src.replace(target, replacement);
        assert_ne!(changed, vp_src, "missing {name} mutation");
        fs::write(&vp_path, changed).unwrap();
        let path = tmp.path().join(name);
        compile(&fold_path, &path);
        path
    };
    // Credited content can have zero insets underneath an obstructing keyboard.
    let paid_bin = viewport_seed(
        "credited_accessibility",
        "owner.scrollInsets.applied[id]?.indicators",
        "owner.scrollInsets.applied[id]?.content",
    );
    let clipped_bin = viewport_seed(
        "clipped_strip",
        "let sides = stripSides(port, lists)",
        "let sides = UIEdgeInsets.zero",
    );
    let late_bin = viewport_seed("late_strip", "rememberStripReader(.init(self))", "");
    let lost_bin = viewport_seed("clamped_strip", "port.stripPosition(sides, &returning)", "");
    let compact_bin = viewport_seed(
        "compact_strip",
        "guard moved || previous != nil else { return }",
        "_ = moved\n          return",
    );
    let replay_bin = viewport_seed(
        "replayed_strip",
        "abs(contentOffset.x + inset.left - saved.expected) <= halfPixel",
        "true",
    );
    let cards = viewport_seed("cards", "position.right = false", "position.right = true");
    let follow_bin = viewport_seed(
        "follow_rows",
        "position.bottom = false",
        "position.bottom = true",
    );
    let stale_bin = viewport_seed(
        "stale_origin",
        "shift.y += position.leading.y - before.top",
        "",
    );
    let doubled_bin = viewport_seed(
        "double_bar",
        "if followTop {",
        "if followTop && shift.y == 0 {",
    );
    let viewport_seeds = fold_seeds::viewport_seeds(&viewport_seed);
    let animated = fold_seeds::animated_scroll_seeds(&viewport_seed);
    let end_bin = viewport_seed(
        "lost_end",
        "prior.bottom ? !live.bottom",
        "prior.bottom ? false",
    );
    let band_bin = viewport_seed(
        "interim_band",
        "prior == next || (paid == 0 && prior >= 0 && next >= 0)",
        "prior == next",
    );
    fs::write(&vp_path, &vp_src).unwrap();

    let mut seeds = fold_seeds::compile_seeds(
        tmp.path(),
        &fold_src,
        &fold_path,
        owners,
        &owner_path,
        &compile,
    );
    seeds.extend(viewport_seeds);
    let extra_seeds = [
        (stale_bin, "trailing clearance undid the native adjustment"),
        (doubled_bin, "top padding counted the bar twice"),
        (end_bin, "the returning bar lost the end"),
        (follow_bin, "clearance followed appended rows"),
        (band_bin, "an interim owner band undid UIKit's move"),
        (paid_bin, "accessibility entered covered space"),
        (clipped_bin, "the safe-width strip clipped the next card"),
        (
            lost_bin,
            "the interim strip width became the reading position",
        ),
        (late_bin, "a simultaneous width change lost the reader"),
        (replay_bin, "a new scroll lost to an earlier position"),
        (compact_bin, "compact strip lost the reader"),
        (backing_bin, "the wider backing hid horizontal travel"),
        (remount_bin, "pending adjustment masked the new mount"),
        (cards, "clearance followed appended cards"),
    ];
    seeds.extend(extra_seeds.into_iter().map(|(b, e)| (b, e, false)));

    let triple = sim_target();
    let (applier_bin, applier_seeds) =
        fold_seeds::compile_applier_probe(tmp.path(), &root, &sdk, &triple, &fold_path);
    seeds.extend(applier_seeds);

    let Some(sim) = acquire_duo_or_ios_simulator() else {
        eprintln!("no iOS Simulator runtime available; verified compilation only");
        return;
    };
    eprintln!(
        "Running S1 FoldHost probe on simulator: {} ({}) [{}]",
        sim.name, sim.runtime, sim.udid
    );

    let check = |path: &Path, markers: &[&str]| {
        let result = run_on_sim(&sim, path);
        let stdout = String::from_utf8_lossy(&result.stdout);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            result.status.success() && markers.iter().all(|&s| stdout.contains(s)),
            "{path:?} expected {markers:?}, got {}:\n{stdout}\n{stderr}",
            result.status
        );
        stdout.into_owned()
    };
    let stdout = check(&bin, &["S1_FOLD_HOST_SIM_PASSED"]);
    eprintln!("s1_fold_host stdout:\n{stdout}");
    let has_ios_27_1 = stdout.contains("IOS_27_1_APIS_EXECUTED=true");
    if stdout.contains("ANIMATED_SCROLL_EXECUTED") {
        seeds.extend(animated);
    }
    let markers = ["DIRECT_ROWS_PASSED", "FOLD_APPLIER_PASSED"];
    let required = if has_ios_27_1 { 2 } else { 1 };
    check(&applier_bin, &markers[..required]);
    let mut failures = 0;
    for (seed, expected, ios_27_1_only) in seeds {
        if ios_27_1_only && !has_ios_27_1 {
            continue;
        }
        let result = run_on_sim(&sim, &seed);
        let stderr = String::from_utf8_lossy(&result.stderr);
        let status = result.status;
        if status.success() || !stderr.contains(expected) {
            eprintln!("{seed:?} expected {expected:?}, got {status}: {stderr}");
            failures += 1;
        }
    }
    assert_eq!(failures, 0, "unexpected fold probe results");
}

#[test]
fn configured_hatched_buttons_stay_stable_across_fold_and_reversal() {
    let root = repo_root();
    let sdk = sim_sdk();
    let triple = sim_target();
    let tmp = tempfile::tempdir().unwrap();
    let _stubs_o = fold_seeds::prepare_fold_bridge(tmp.path(), &root, &sdk, &triple);
    let fold_path = root.join("apple/swift/FoldHost.swift");
    let (probe_bin, seeds) =
        fold_seeds::compile_button_hatch_fold_probe(tmp.path(), &root, &sdk, &triple, &fold_path);

    let Some(sim) = acquire_duo_or_ios_simulator() else {
        eprintln!("no iOS Simulator runtime available; verified compilation only");
        return;
    };
    let result = run_on_sim(&sim, &probe_bin);
    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        result.status.success() && stdout.contains("FOLD_BUTTON_HATCH_PASSED"),
        "FoldButtonHatchProbe failed ({}):\n{stdout}\n{stderr}",
        result.status
    );
    let has_ios_27_1 = stdout.contains("IOS_27_1_APIS_EXECUTED=true");
    for (seed, expected, ios_27_1_only) in seeds {
        if ios_27_1_only && !has_ios_27_1 {
            continue;
        }
        let res = run_on_sim(&sim, &seed);
        let err = String::from_utf8_lossy(&res.stderr);
        assert!(
            !res.status.success() && err.contains(expected),
            "{seed:?} expected {expected:?}, got {}:\n{err}",
            res.status
        );
    }
}
