import Foundation
import UIKit

struct ExactSceneRemoval { let table: UInt32, key: UInt64 }
enum SceneTable: UInt32 {
  case node = 0
  case chrome = 1
  case chromeitem = 2
  case covered = 3
  case paint = 4
}
enum SceneKind: UInt32 { case button, field, box, image, text }
enum SceneFlag { static let disabled: UInt32 = 1 << 1 }
enum SceneRole: UInt32 {
  case none = 0
  case group = 37
}
enum ScenePresentation: UInt32 {
  case stack = 0
  case sheet = 1
  case fullscreen = 2
  case form = 3
  case popover = 4
  case inspector = 5
}

struct ExactSceneHeader {
  var revision: UInt64 = 1
  var whole: UInt32 = 0
}
struct ExactSceneEntry {
  var visit: UInt64
  var node: UInt32
  var outlet: UInt32
  var presentation: UInt32 = 0
  var route: UInt32 = 0
  var modal_group: UInt32 = 0
  var presented_stack: UInt32 = 1
  var back_guarded: UInt32 = 0
  var column: UInt32 = 0
  var order: UInt32 = 0
  var stackOrder: UInt32 { order }
  var backGuarded: Bool { back_guarded != 0 }
}
struct ExactSceneChrome {
  var node: UInt32
  var bar: UInt32 = 1
  var mode: UInt32 = 0
  var large: UInt32 = 0
  var scroll: UInt32 = 0
  var header: UInt32 = 0
  var back: UInt32 = 0
  var title_weight: UInt32 = 0
  var subtitle: UInt32 = 0
}
struct ExactSceneChromeItem {
  var node: UInt32
  var route: UInt32
  var header: UInt32
  var ordinal: UInt32
  var flags: UInt32
}
struct ExactSceneCovered {
  var node: UInt32
  var whole: UInt32
}
struct ExactSceneNode {
  var kind = SceneKind.button.rawValue
  var node: UInt32
  var generation: UInt32 = 1
  var flags: UInt32 = 0
}

@MainActor func barMenu(_ host: SessionView, _ id: UInt32, _ item: UIBarButtonItem) -> UIMenu? {
  nil
}
@MainActor func refreshChromeBadges(_: SessionView, _: Set<UInt32>?, _: Set<UInt32>?) {}
@MainActor func projectChromeBadge(_ host: SessionView, _ id: UInt32, _ item: UIBarButtonItem) {}
@MainActor func allowZeroScrollSeed() -> Bool { false }
@MainActor func sceneContentDidLayoutHook(_ view: SessionView, _ content: UIView) {}
@MainActor func scheduleModalBoundsSyncHook(_ view: SessionView) {}
@MainActor func layoutSearchPanes(_ view: SessionView) {}
@MainActor func searchSidebar(_ view: SessionView, _ outlet: UInt32, _ frame: CGRect) -> CGRect {
  frame
}
func exact_session_set_modal_bounds(
  _ session: UnsafeMutableRawPointer?, _ group: UInt32, _ width: Float, _ height: Float
) -> Int32 { 0 }
func exact_session_dismiss_modal(
  _ session: UnsafeMutableRawPointer?, _ visit: UInt64, _ group: UInt32
) -> Bool { true }
func exact_session_back(_ session: UnsafeMutableRawPointer?) -> Bool { true }
func exact_snapshot_entries(
  _ raw: UnsafeMutableRawPointer?, _ count: UnsafeMutablePointer<Int>
) -> UnsafePointer<ExactSceneEntry>? {
  count.pointee = 0
  return nil
}

final class FakeSideTextStore {
  var texts: [UInt64: String] = [:]
}
func stringBytes(_ read: (UnsafeMutablePointer<Int>) -> UnsafePointer<UInt8>?) -> String {
  var count = 0
  guard let ptr = read(&count), count > 0 else { return "" }
  return String(decoding: UnsafeBufferPointer(start: ptr, count: count), as: UTF8.self)
}
func exact_snapshot_side_text(
  _ raw: UnsafeMutableRawPointer?, _ table: UInt32, _ key: UInt64, _ len: UnsafeMutablePointer<Int>
) -> UnsafePointer<UInt8>? {
  guard let raw else {
    len.pointee = 0
    return nil
  }
  let store = Unmanaged<FakeSideTextStore>.fromOpaque(raw).takeUnretainedValue()
  let bytes = Array((store.texts[key] ?? "").utf8)
  len.pointee = bytes.count
  let buf = UnsafeMutablePointer<UInt8>.allocate(capacity: max(1, bytes.count))
  if !bytes.isEmpty { buf.initialize(from: bytes, count: bytes.count) }
  return UnsafePointer(buf)
}

final class SceneContent: UIView { weak var host: SessionView? }

final class Snapshot {
  let sideTexts = FakeSideTextStore()
  var raw: UnsafeMutableRawPointer? { Unmanaged.passUnretained(sideTexts).toOpaque() }
  var header = ExactSceneHeader()
  var all: [UInt32] = []
  var entries: [ExactSceneEntry] = []
  var chromes: [UInt32: ExactSceneChrome] = [:]
  var chromeItems: [UInt32: ExactSceneChromeItem] = [:]
  var nodes: [UInt32: ExactSceneNode] = [:]
  var kids: [UInt32: [UInt32]] = [:]
  var names: [UInt32: String] = [:]
  func node(_ id: UInt32) -> ExactSceneNode? { nodes[id] }
  func children(_ id: UInt32) -> [UInt32] { kids[id] ?? [] }
  func name(_ id: UInt32) -> String { names[id] ?? "" }
  func text(_ id: UInt32) -> String { "" }
  func acceptsTarget(_ id: UInt32, generation: UInt32) -> Bool { true }
  func role(_ id: UInt32) -> SceneRole { .none }
  func place(_ id: UInt32) -> Int? { all.firstIndex(of: id) }
  func row<T>(_ id: UInt32, _ table: SceneTable) -> T? {
    switch table {
    case .chrome: return chromes[id] as? T
    case .chromeitem: return chromeItems[id] as? T
    default: return nil
    }
  }
}

@MainActor func chromeReadoutCacheEnabled(_ cache: ChromeBarCache) -> Bool { true }
@MainActor func chromeReadoutRoute(_ host: SessionView, _ id: UInt32, _ scene: Snapshot) -> UInt32?
{
  scene.chromeItems[id]?.route
}

@MainActor
func projectNativeNavigationItem(_ host: SessionView, _ controller: UIViewController) {
  guard let menu = host.menu, controller === host.controllers[2] else { return }
  let item = controller.navigationItem
  item.leftBarButtonItems = [menu] + (item.leftBarButtonItems ?? []).filter { $0 !== menu }
}

@MainActor func usesOwnerViewport(_ host: SessionView) -> Bool { host.ownerViewport }

final class SessionView: UIView {
  var ownerViewport = false
  var viewport = CGSize.zero
  var menu: UIBarButtonItem?
  var session: UnsafeMutableRawPointer?
  var snapshot: Snapshot?
  var views: [UInt32: UIView] = [:]
  var navigation: [UInt32: UINavigationController] = [:]
  var controllers: [UInt64: UIViewController] = [:]
  let modals = ModalChain()
  var routeDetents: [UInt32: [UISheetPresentationController.Detent]] = [:]
  var entryByNode: [UInt32: ExactSceneEntry] = [:]
  var installing = false
  var departingLayers: Set<CALayer> = []
  var pendingPops: [UInt32: UIViewController] = [:]
  var pendingModalPops: Set<UInt32> = []
  var pendingBarHidden: [UInt32: Bool] = [:]
  var pendingModalBarHidden: [UInt32: Bool] = [:]
  var interactiveReconcileOutlets: [UInt32: ObjectIdentifier] = [:]
  var interactiveReconcileModals: [UInt32: ObjectIdentifier] = [:]
  var postedPops: [ObjectIdentifier: ObjectIdentifier] = [:]
  var interactiveDivergedNavs: [ObjectIdentifier: ObjectIdentifier] = [:]
  var interactiveChromeCoords: [ObjectIdentifier: ObjectIdentifier] = [:]

  func take() {}
  var posts = 0
  func runPosted() { posts += 1 }
  func sessionError() -> String { "err" }
  func refuse(_ msg: String) {}
  func worked(_ name: String, _ id: UInt32) {}
  var rotatingFrom: CGSize?
  var viewportCover = true
  var placed: (UIView, CGRect)?
  func placement(_ id: UInt32) -> (UIView, CGRect)? { id == 100 ? placed : nil }
  func mountOrder(_ ids: [UInt32]) -> [UInt32] { ids }
  func accessibleContent(_ root: UInt32?) -> [Any] { [] }
  func declaredRouteDetents(_ route: UInt32, visit: UInt64) -> [UISheetPresentationController
    .Detent]?
  { nil }
  func publishWindowActivity() {}
  func drainWindowIntents() {}
  func dispatchPress(_ node: UInt32, generation: UInt32, snapshot: Snapshot) {}
  func symbolImage(_ key: String, points: CGFloat = 17) -> UIImage? { nil }
  func testIdentifier(_ id: UInt32) -> String? { menu != nil && id == 22 ? "back" : nil }
  func projectBackTestIdentifier(_ id: UInt32, native: Bool) {}
  func syncSplitColumns(
    _ outlet: UInt32, _ entries: [ExactSceneEntry], animatePush _: Bool,
    _ build: (ExactSceneEntry) -> UIViewController,
    _ makeNav: (UInt32) -> UINavigationController
  ) -> Bool { false }
  func splitColumnCount(_ outlet: UInt32) -> Int { 1 }
  func layoutSplitColumns(_ outlet: UInt32) {}
  func splitColumnNavs() -> [UINavigationController] { [] }
  func splitColumnOwner(_ nav: UINavigationController) -> (outlet: UInt32, column: UInt32)? { nil }
  func splitColumnNav(_ outlet: UInt32, _ column: UInt32) -> UINavigationController? { nil }
  func teardownSplitColumns(_ outlet: UInt32) {}
}

func gestureScrollAxes(_: UIScrollView) -> UInt32 { 0 }

@MainActor func restoreBarEdge(_ nav: UINavigationController) {
  (nav as? PopNav)?.edgeRestored = true
}

private final class PopNav: UINavigationController {
  var edgeRestored = false
  var transition: BackTransition?
  override var transitionCoordinator: UIViewControllerTransitionCoordinator? { transition }
  var barNeedsLayout = false
  var lastAnimation: Bool?
  override func setNavigationBarHidden(_ hidden: Bool, animated: Bool) {
    lastAnimation = animated
    super.setNavigationBarHidden(hidden, animated: false)
    barNeedsLayout = true
    view.setNeedsLayout()
  }
  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    barNeedsLayout = false
  }
}

private final class SpyNav: UINavigationController {
  var itemsAtPush: Int = -1
  var trailingItemAtPush: UIBarButtonItem?
  var hidesBackAtPush = false
  var leadingDisabledBackAtPush = false
  override func pushViewController(_ viewController: UIViewController, animated: Bool) {
    let item = viewController.navigationItem
    itemsAtPush = item.rightBarButtonItems?.count ?? 0
    trailingItemAtPush = item.rightBarButtonItems?.first
    hidesBackAtPush = item.hidesBackButton
    leadingDisabledBackAtPush = item.leftBarButtonItems?.contains { !$0.isEnabled } ?? false
    super.pushViewController(viewController, animated: animated)
  }
}

@main
@MainActor
struct PrePushAndInsetProbeMain {
  static func main() async {
    var failures: [String] = []
    func check(_ ok: Bool, _ msg: String) { if !ok { failures.append(msg) } }

    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    let rootOwner = UIViewController()
    window.rootViewController = rootOwner
    window.isHidden = false

    let host = SessionView(frame: window.bounds)
    rootOwner.view.addSubview(host)

    let snap = Snapshot()
    let home = ExactSceneEntry(visit: 1, node: 10, outlet: 100)
    let detail = ExactSceneEntry(visit: 2, node: 20, outlet: 100)
    snap.all = [100, 10, 20, 25, 21, 22]
    snap.entries = [home]
    snap.nodes[21] = ExactSceneNode(node: 21)
    snap.nodes[22] = ExactSceneNode(node: 22, flags: SceneFlag.disabled)
    snap.kids[25] = [21]
    snap.chromes[10] = ExactSceneChrome(node: 10)
    snap.chromes[20] = ExactSceneChrome(node: 20, header: 25, back: 22)
    snap.chromeItems[21] = ExactSceneChromeItem(
      node: 21, route: 20, header: 25, ordinal: 0, flags: 1)
    snap.sideTexts.texts[21] = "5:Share0:0:"
    snap.names[10] = "Home"
    snap.names[20] = "Detail"
    host.snapshot = snap

    // The old detail still extends 75 points past the resized session.
    do {
      final class DetailGuide: UILayoutGuide {
        override var layoutFrame: CGRect { CGRect(x: 0, y: 20, width: 274, height: 412) }
      }
      final class DetailView: UIView {
        override var safeAreaLayoutGuide: UILayoutGuide { DetailGuide() }
      }
      let session = SessionView(frame: CGRect(x: 0, y: 0, width: 594, height: 432))
      let scene = Snapshot()
      scene.entries = [home, ExactSceneEntry(visit: 2, node: 20, outlet: 100, column: 1)]
      session.snapshot = scene
      session.viewportCover = false
      session.navigation[100] = UINavigationController()
      let page = UIViewController()
      page.view = DetailView(frame: CGRect(x: 320, y: 0, width: 349, height: 432))
      session.addSubview(page.view)
      session.controllers[2] = page
      check(session.nativeContentRect?.width == 594, "detail clipping reduced the window width")
      check(session.nativeContentRect?.minY == 20, "window lost the bar inset")
    }

    // 1. pushAnimated projects destination chrome bar items AND disabled Back item before
    //    pushViewController starts, preserving item identity across settled reconciliation (B4).
    let homeVC = host.modalEntryController(home)
    let spyNav = SpyNav(rootViewController: homeVC)
    spyNav.delegate = host
    rootOwner.addChild(spyNav)
    host.addSubview(spyNav.view)
    spyNav.view.frame = host.bounds
    spyNav.didMove(toParent: rootOwner)
    host.navigation[100] = spyNav
    spyNav.view.layoutIfNeeded()

    snap.header.revision = 2
    snap.entries = [home, detail]
    try! host.presentEntries(animatePush: true)
    check(
      spyNav.itemsAtPush == 1,
      "pushAnimated must install destination bar items before pushViewController (got \(spyNav.itemsAtPush))"
    )
    check(
      spyNav.hidesBackAtPush && spyNav.leadingDisabledBackAtPush,
      "pushAnimated must install disabled Back item before pushViewController"
    )
    host.applyNavigationChrome(changed: true, coverage: [])
    let detailVC = host.controllers[2]!
    check(
      detailVC.navigationItem.rightBarButtonItems?.first === spyNav.trailingItemAtPush,
      "settled chrome reconciliation must preserve pre-push trailing bar button identity"
    )

    // A module can prepend its own menu while preserving the host's Back action.
    do {
      let session = SessionView()
      let nav = GuardedNavigationController(outlet: 100)
      let root = UIViewController()
      let page = UIViewController()
      nav.setViewControllers([root, page], animated: false)
      nav.loadViewIfNeeded()
      session.controllers = [1: root, 2: page]
      session.navigation[100] = nav
      let scene = Snapshot()
      scene.entries = [home, detail]
      session.snapshot = scene
      let menu = UIBarButtonItem(title: "Options", menu: UIMenu(children: []))
      session.menu = menu
      let item = page.navigationItem
      scene.chromes[20] = ExactSceneChrome(node: 20, title_weight: 500)
      session.applyNavigationChrome(changed: true, coverage: [])
      check(
        item.leftBarButtonItem === menu && item.leftItemsSupplementBackButton
          && !item.hidesBackButton,
        "a module menu displaced native Back")
      scene.chromes[20] = ExactSceneChrome(node: 20, header: 25, back: 22, title_weight: 500)
      scene.kids[25] = [28]
      scene.nodes[28] = ExactSceneNode(node: 28)
      scene.chromeItems[28] = ExactSceneChromeItem(
        node: 28, route: 20, header: 25, ordinal: 0, flags: chromeReadoutFlag)
      let status = UILabel()
      session.views[28] = status
      scene.nodes[22] = ExactSceneNode(node: 22, flags: SceneFlag.disabled)
      func canSwipe() -> Bool {
        nav.updatePopGuard()
        guard let edge = nav.interactivePopGestureRecognizer else { return true }
        return edge.delegate?.gestureRecognizerShouldBegin?(edge) != false
      }
      session.applyNavigationChrome(changed: true, coverage: [])
      check(!canSwipe(), "a leading menu bypassed disabled Back")
      check(item.leftBarButtonItems?.dropFirst().first === menu, "Back displaced the module menu")
      scene.nodes[22]?.flags = 0
      session.applyNavigationChrome(changed: false, coverage: [], gates: [22])
      check(canSwipe(), "an enabled Back button blocked a swipe")
      var guarded = 0
      let action = UIAction { _ in guarded += 1 }
      item.routeBackAction = action
      // Pruning a leading readout on an inactive page must keep the same guarded Back item.
      let before = item.leftBarButtonItems ?? []
      check(before.contains { $0.customView === status }, "missing leading readout")
      scene.chromeItems[28] = nil
      ChromeBarCache.ensure(on: session).prune(
        liveControllers: session.controllers, in: scene, on: session)
      check(item.leftBarButtonItems?.count == 2, "stale leading item survived readout removal")
      check(
        item.leftBarButtonItem === before.first && item.routeBackAction === action,
        "removing the leading readout erased the Back guard")
      session.refreshChromeTitles(nil)
      check(!canSwipe(), "a title refresh bypassed guarded Back")
      let back = item.leftBarButtonItems?.first { $0.accessibilityIdentifier == "back" }
      back?.primaryAction?.performWithSender(nil, target: nil)
      check(guarded == 1 && nav.topViewController === page, "decorated Back lost its guard")
      scene.nodes[22]?.flags = SceneFlag.disabled
      session.applyNavigationChrome(changed: false, coverage: [], gates: [22])
      check(item.routeBackAction === action, "a button rebuild discarded the Back guard")
    }

    func nextMainTurn() async {
      await withCheckedContinuation { next in
        DispatchQueue.main.async { next.resume() }
      }
    }
    func checkNativeBack(
      interactive: Bool, switchTab: Bool, rootHidden: Bool, cancel: Bool = false,
      publish: Bool = true, retry: Bool = false, present: Bool = false, removeChrome: Bool = false,
      replace: Bool = false, revise: Bool = false, diverge: Bool = false, leaveAfter: Bool = false
    ) async {
      let page = UIViewController()
      let leaving = UIViewController()
      let nav = PopNav(rootViewController: page)
      let session = SessionView()
      let scene = Snapshot()
      session.session = scene.raw
      scene.entries = [home, detail]
      scene.chromes[10] = ExactSceneChrome(node: 10, bar: rootHidden ? 2 : 1)
      scene.chromes[20] = ExactSceneChrome(node: 20, bar: rootHidden ? 1 : 2)
      session.controllers = [1: page, 2: leaving]
      session.navigation[100] = nav
      session.snapshot = scene
      nav.setNavigationBarHidden(!rootHidden, animated: false)
      session.navigationController(nav, willShow: page, animated: false)
      check(
        nav.isNavigationBarHidden == rootHidden && nav.lastAnimation == false,
        "unanimated Back missed the destination bar")
      check(session.posts == 0, "Back posted without a transition")
      nav.transition = BackTransition(from: UIViewController(), to: page, interactive: false)
      session.navigationController(nav, willShow: page, animated: true)
      check(session.posts == 0, "a different source posted Back")
      nav.setNavigationBarHidden(!rootHidden, animated: false)
      let change = BackTransition(from: leaving, to: page, interactive: interactive)
      nav.transition = change
      session.navigationController(nav, willShow: page, animated: true)
      if !interactive { session.navigationController(nav, willShow: page, animated: true) }
      check(
        session.posts == (interactive ? 0 : 1),
        interactive ? "swipe posted Back before completion" : "Back waited for the slide to end")
      check(nav.isNavigationBarHidden == rootHidden, "native Back missed the destination bar")
      check(nav.lastAnimation == true, "native Back did not follow the UIKit transition")
      if revise { scene.chromes[20]?.bar = rootHidden ? 2 : 1 }
      if diverge { scene.entries = [home] }
      if publish { session.applyNavigationChrome(changed: true, coverage: []) }
      check(nav.isNavigationBarHidden == rootHidden, "a revision undid the native Back transition")
      if switchTab {
        session.switchPrimaryNavigation(outlet: 100, to: UINavigationController())
      }
      if replace {
        nav.setViewControllers([UIViewController()], animated: false)
      }
      if interactive {
        // UIKit reports the finger lifting before it restores the old top on cancellation.
        change.isCancelled = cancel
        change.changes.forEach { $0(change) }
        check(
          nav.isNavigationBarHidden == rootHidden, "bar changed before UIKit restored its owner")
        if cancel && !replace { nav.setViewControllers([page, leaving], animated: false) }
      }
      nav.edgeRestored = false
      change.completions.forEach { $0(change) }
      nav.transition = nil
      // Delay the scene revision until both delegate callbacks have run.
      session.navigationController(nav, didShow: cancel ? leaving : page, animated: true)
      check(session.posts == (cancel ? 0 : 1), "Back delivery count differs at completion")
      if cancel {
        check(
          !nav.edgeRestored && nav.isNavigationBarHidden == rootHidden,
          "cancelled Back wrote the bar before UIKit finished restoring it")
        // UIKit can write the destination visibility as completion unwinds.
        nav.setNavigationBarHidden(rootHidden, animated: false)
        if leaveAfter { scene.entries = [home] }
        if removeChrome { scene.chromes[20] = nil }
        if retry || present {
          let next = BackTransition(
            from: retry ? leaving : UIViewController(), to: retry ? page : nav, interactive: true)
          nav.transition = next
          if retry {
            nav.setViewControllers([page], animated: false)
            session.navigationController(nav, willShow: page, animated: true)
          }
          await nextMainTurn()
          check(
            nav.isNavigationBarHidden == rootHidden, "a cancelled Back overwrote a new transition")
          next.isCancelled = true
          next.changes.forEach { $0(next) }
          if retry { nav.setViewControllers([page, leaving], animated: false) }
          next.completions.forEach { $0(next) }
          nav.transition = nil
          nav.setNavigationBarHidden(rootHidden, animated: false)
        }
        await nextMainTurn()
      }
      if removeChrome {
        check(!nav.isNavigationBarHidden, "cancelled Back ignored the current depth without chrome")
        return
      }
      if revise || diverge || leaveAfter {
        check(nav.isNavigationBarHidden == rootHidden, "cancelled Back revived an obsolete bar")
        return
      }
      if cancel && !replace {
        check(
          nav.edgeRestored == rootHidden,
          rootHidden
            ? "cancelled Back missed the restored scroll edge"
            : "cancelled Back requested a hidden scroll edge")
        check(!nav.barNeedsLayout, "cancelled Back left the destination safe area in place")
      }
      check(
        nav.isNavigationBarHidden == (cancel && !replace ? !rootHidden : rootHidden),
        retry
          ? "a second cancelled Back lost its bar"
          : switchTab
            ? "tab switch lost cancelled Back recovery" : "the bar was wrong at Back completion")
    }
    func checkInheritedCancellation(hidden: Bool, replaceModal: Bool = false) async {
      let page = UIViewController()
      let nav = PopNav(rootViewController: page)
      let session = SessionView()
      let scene = Snapshot()
      var entry = home
      if replaceModal {
        entry.modal_group = 5
        session.modals.navigation[5] = nav
        session.modals.outlets[5] = 100
      } else {
        session.navigation[100] = nav
      }
      scene.entries = [entry]
      scene.chromes[10] = ExactSceneChrome(node: 10, bar: hidden ? 2 : 1)
      session.controllers = [1: page]
      session.snapshot = scene
      nav.setNavigationBarHidden(!hidden, animated: false)
      // A child navigation controller can inherit its presenter’s coordinator.
      let change = BackTransition(from: UIViewController(), to: nav, interactive: true)
      nav.transition = change
      session.applyNavigationChrome(changed: true, coverage: [])
      check(nav.isNavigationBarHidden != hidden, "an inherited transition lost its deferral")
      if replaceModal { nav.setViewControllers([UIViewController()], animated: false) }
      change.isCancelled = true
      change.changes.forEach { $0(change) }
      change.completions.forEach { $0(change) }
      nav.transition = nil
      await nextMainTurn()
      check(
        nav.isNavigationBarHidden == (replaceModal ? !hidden : hidden),
        replaceModal
          ? "a cancelled presentation changed a replaced modal stack"
          : "a cancelled presentation lost the pending bar")
    }
    func checkSharedCoordinator(hidden: Bool, replacePrimary: Bool, cancel: Bool) async {
      let root = UIViewController()
      let page = UIViewController()
      let nav = PopNav(rootViewController: root)
      let modal = PopNav(rootViewController: page)
      let session = SessionView()
      let scene = Snapshot()
      var sheet = detail
      sheet.modal_group = 5
      scene.entries = [home, sheet]
      scene.chromes[10] = ExactSceneChrome(node: 10, bar: hidden ? 2 : 1)
      scene.chromes[20] = ExactSceneChrome(node: 20, bar: hidden ? 2 : 1)
      session.controllers = [1: root, 2: page]
      session.navigation[100] = nav
      session.modals.navigation[5] = modal
      session.modals.outlets[5] = 100
      session.snapshot = scene
      let change = BackTransition(from: modal, to: nav, interactive: true)
      for candidate in [nav, modal] {
        candidate.setNavigationBarHidden(!hidden, animated: false)
        candidate.transition = change
      }
      session.applyNavigationChrome(changed: true, coverage: [])
      let replaced = replacePrimary ? nav : modal
      let unchanged = replacePrimary ? modal : nav
      replaced.setViewControllers([UIViewController()], animated: false)
      change.isCancelled = cancel
      change.changes.forEach { $0(change) }
      change.completions.forEach { $0(change) }
      nav.transition = nil
      modal.transition = nil
      await nextMainTurn()
      check(
        unchanged.isNavigationBarHidden == hidden,
        "a shared coordinator lost the owner's pending update")
      check(
        replaced.isNavigationBarHidden != hidden,
        cancel
          ? "a sibling replayed onto a replaced bar"
          : "a completed presentation changed a replaced bar")
    }
    for hidden in [false, true] {
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false,
        removeChrome: true)
      for cancel in [true, false] {
        await checkSharedCoordinator(hidden: hidden, replacePrimary: false, cancel: cancel)
        await checkSharedCoordinator(hidden: hidden, replacePrimary: true, cancel: cancel)
      }
      await checkInheritedCancellation(hidden: hidden)
      await checkInheritedCancellation(hidden: hidden, replaceModal: true)
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false,
        retry: true)
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false,
        present: true)
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false)
      for switched in [false, true] {
        await checkNativeBack(
          interactive: true, switchTab: switched, rootHidden: hidden, cancel: true, revise: true)
      }
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false,
        diverge: true)
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, publish: false,
        leaveAfter: true)
      await checkNativeBack(interactive: false, switchTab: false, rootHidden: hidden)
      await checkNativeBack(interactive: true, switchTab: false, rootHidden: hidden)
      await checkNativeBack(interactive: true, switchTab: false, rootHidden: hidden, cancel: true)
      await checkNativeBack(interactive: true, switchTab: true, rootHidden: hidden, cancel: true)
      await checkNativeBack(
        interactive: true, switchTab: false, rootHidden: hidden, cancel: true, replace: true)
    }

    // 2. A new tab must not inherit the old stack's transition.
    let token = ObjectIdentifier(NSObject())
    let navId = ObjectIdentifier(spyNav)
    host.interactiveDivergedNavs[navId] = token
    host.interactiveChromeCoords[navId] = token
    host.postedPops[navId] = token
    let altNav = host.makePrimaryNavigationController(outlet: 100)
    host.switchPrimaryNavigation(outlet: 100, to: altNav)
    check(host.postedPops[navId] == nil, "the old tab kept a posted Back")
    check(
      host.interactiveDivergedNavs[navId] == nil,
      "switchPrimaryNavigation must clear interactiveDivergedNavs")
    check(
      host.interactiveChromeCoords[navId] == nil,
      "switchPrimaryNavigation must clear interactiveChromeCoords")

    // 3. updateBackGuard resolves inactive realized tab against controller.navigationController.
    let tab0Nav = host.makePrimaryNavigationController(outlet: 100)
    let tab0Root = UIViewController()
    tab0Nav.setViewControllers([tab0Root], animated: false)
    let tab1Root = UIViewController()
    altNav.setViewControllers([tab1Root], animated: false)
    host.controllers[10] = tab0Root
    host.controllers[20] = tab1Root
    host.navigation[100] = altNav
    host.updateBackGuard(ExactSceneEntry(visit: 10, node: 101, outlet: 100, back_guarded: 1))
    check(
      tab0Root.navigationItem.routeBackAction == nil,
      "inactive tab root must not gain routeBackAction")

    // 4. layoutEntries(containersOnly: true) leaves fixed-bounds outlet nav frame untouched,
    //    while layoutEntries(containersOnly: false) resizes it to session bounds.
    let sentinel = CGRect(x: 11, y: 22, width: 33, height: 44)
    altNav.view.frame = sentinel
    host.addSubview(altNav.view)
    host.layoutEntries(containersOnly: true)
    check(
      altNav.view.frame == sentinel,
      "containersOnly layout must skip non-container outlet relayout")
    host.layoutEntries(containersOnly: false)
    check(
      altNav.view.frame == host.bounds,
      "full layoutEntries must still resize outlet nav to bounds")

    // UIKit has the new bounds before the scene receives the window sample.
    let portrait = CGRect(x: 0, y: 0, width: 390, height: 844)
    let landscape = CGRect(x: 0, y: 0, width: 844, height: 390)
    for (old, next) in [(portrait, landscape), (landscape, portrait)] {
      host.rotatingFrom = old.size
      host.placed = (host, old)
      host.frame = next
      host.layoutEntries()
      // A status bar update can lay out the old placement again.
      host.layoutEntries()
      check(altNav.view.frame == next, "rotation combined two different window sizes")
      check(tab1Root.view.bounds.size == next.size, "rotation delivered an intermediate page")

      // Only the root that filled both old axes follows the window.
      let partial = CGRect(x: 0, y: 0, width: old.width, height: 160)
      host.placed = (host, partial)
      host.layoutEntries()
      check(altNav.view.frame == partial.intersection(next), "rotation expanded a partial outlet")

      host.rotatingFrom = nil
      host.placed = (host, old)
      host.layoutEntries()
      check(altNav.view.frame == old.intersection(next), "new placement lost to the window")
    }

    let closed = CGRect(x: 0, y: 0, width: 466, height: 678)
    let open = CGRect(x: 0, y: 0, width: 951, height: 669)
    for (old, next) in [(closed, open), (open, closed)] {
      host.viewport = old.size
      host.frame = next
      host.placed = (host, old)
      host.ownerViewport = false
      host.layoutEntries()
      check(altNav.view.frame == old.intersection(next), "a content viewport grew to the display")
      host.ownerViewport = true
      host.layoutEntries()
      host.layoutEntries()
      check(altNav.view.frame == next, "display change combined two window sizes")
      check(tab1Root.view.bounds.size == next.size, "display change delivered an intermediate page")
      host.viewport = next.size
      settleWindowPlacement(host, from: old.size)
      check(altNav.view.frame == old.intersection(next), "fixed outlet kept the new window size")
      host.viewport = old.size
      let partial = CGRect(x: 0, y: 0, width: old.width, height: 160)
      host.placed = (host, partial)
      host.layoutEntries()
      check(
        altNav.view.frame == partial.intersection(next), "display change expanded a partial outlet")
      host.viewport = next.size
      host.placed = (host, old)
      host.layoutEntries()
      check(altNav.view.frame == old.intersection(next), "resized scene lost its own placement")
    }

    if failures.isEmpty {
      print("PRE_PUSH_AND_INSET_PASSED")
      exit(0)
    }
    for f in failures { fputs("FAIL: \(f)\n", stderr) }
    exit(2)
  }
}
