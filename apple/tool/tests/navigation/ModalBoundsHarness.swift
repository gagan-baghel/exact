import Foundation
import UIKit

enum ScenePresentation: UInt32 {
  case push = 0
  case sheet = 1
  case fullscreen = 2
  case inspector = 4
}
final class DraggingSheet: UINavigationController {
  var dragging = true
  override var isBeingDismissed: Bool { dragging || super.isBeingDismissed }
}
enum SceneTable: UInt32 { case paintorder = 1 }

struct ExactSceneHeader { var whole: UInt32 = 0 }
struct ExactSceneEntry {
  var visit: UInt64 = 0
  var node: UInt32 = 0
  var outlet: UInt32 = 0
  var order: UInt32 = 0
  var presentation: UInt32 = 0
  var route: UInt32 = 0
  var modal_group: UInt32 = 0
  var column: UInt32 = 0
  var backGuarded: Bool = false
  var stackOrder: UInt32 { order }
}

struct ProbeNode { let generation: UInt32 }
final class Snapshot {
  var generation: UInt32 = 1
  func node(_ id: UInt32) -> ProbeNode? { ProbeNode(generation: generation) }
  var header = ExactSceneHeader()
  var all: [UInt32] = []
  var entries: [ExactSceneEntry] = []
  func place(_ id: UInt32) -> Int? { all.firstIndex(of: id) }
}

struct ExactContentOwnerId {
  let node: UInt32
  let generation: UInt32
}

func exact_session_attach_inspector(
  _ raw: UnsafeMutableRawPointer?, _ visit: UInt64, _ id: ExactContentOwnerId, _ attached: Bool
) -> Int32 { 0 }

final class BoundsRecorder {
  var calls: [(group: UInt32, width: Float, height: Float)] = []
  var returnStatus: Int32 = 1
  var backs = 0
}

func exact_session_set_modal_bounds(
  _ raw: UnsafeMutableRawPointer?, _ group: UInt32, _ width: Float, _ height: Float
) -> Int32 {
  guard let raw else { return -1 }
  let rec = Unmanaged<BoundsRecorder>.fromOpaque(raw).takeUnretainedValue()
  rec.calls.append((group, width, height))
  return rec.returnStatus
}
func exact_session_dismiss_modal(_ raw: UnsafeMutableRawPointer?, _ visit: UInt64, _ count: UInt32)
  -> Bool
{ true }
func exact_session_back(_ raw: UnsafeMutableRawPointer?) -> Bool {
  guard let raw else { return false }
  Unmanaged<BoundsRecorder>.fromOpaque(raw).takeUnretainedValue().backs += 1
  return true
}

@MainActor @inline(__always)
func layoutSearchPanes(_ host: SessionView) {}
func searchSidebar(_ host: SessionView, _ outlet: UInt32, _ frame: CGRect) -> CGRect { frame }
func sceneContentDidLayoutHook(_ view: SessionView, _ content: UIView) {
  if let c = content as? SceneContent { view.sceneContentDidLayout(c) }
}
@MainActor @inline(__always)
func scheduleModalBoundsSyncHook(_ view: SessionView) {
  view.scheduleModalBoundsSync()
}
@MainActor @inline(__always)
func isRefreshControlHook(_: SessionView, _ view: UIView) -> Bool {
  view is UIRefreshControl
}
@MainActor
func routeInitialDetent(_: SessionView, _ route: UInt32)
  -> UISheetPresentationController.Detent.Identifier?
{ route == 5 ? .large : nil }

final class SessionView: UIView {
  var reportedColumns: [CGRect] = []
  var splitSpecs: [UInt32: (width: CGFloat, min: CGFloat, max: CGFloat)] = [:]
  func routeSplitWidths() -> [UInt32: (width: CGFloat, min: CGFloat, max: CGFloat)] { splitSpecs }
  var session: UnsafeMutableRawPointer?
  var snapshot: Snapshot?
  var views: [UInt32: UIView] = [:]
  var layers: [UInt32: CALayer] = [:]
  var navigation: [UInt32: UINavigationController] = [:]
  var controllers: [UInt64: UIViewController] = [:]
  let modals = ModalChain()
  var paintProbe = InspectorPaintProbe()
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
  var interactiveDriver: UIPercentDrivenInteractiveTransition?
  var interactiveAnimator: InteractivePopAnimator?
  var takeCount = 0
  var refused: String?

  func take() { takeCount += 1 }
  var posts = 0
  func runPosted() { posts += 1 }
  func sessionError() -> String { "err" }
  func refuse(_ msg: String) { refused = msg }
  func worked(_ name: String, _ id: UInt32) {}
  func placement(_ id: UInt32) -> (UIView, CGRect)? { nil }
  func mountOrder(_ ids: [UInt32]) -> [UInt32] { ids }
  func accessibleContent(_ root: UInt32?) -> [Any] { [] }
  func declaredRouteDetents(_ route: UInt32, visit: UInt64) -> [UISheetPresentationController
    .Detent]?
  { route == 5 ? [.medium(), .large()] : nil }
  func publishWindowActivity() {}
  func drainWindowIntents() {}
  var split: SplitHost?
  func syncSplitColumns(
    _ outlet: UInt32, _ entries: [ExactSceneEntry], animatePush: Bool,
    _ build: (ExactSceneEntry) -> UIViewController,
    _ makeNav: (UInt32) -> UINavigationController
  ) -> Bool {
    split?.syncColumns(
      self, outlet: outlet, entries: entries, animatePush: animatePush, buildController: build,
      makeNavController: makeNav)
      ?? false
  }
  var columns = 1
  func splitColumnCount(_ outlet: UInt32) -> Int { columns }
  func layoutSplitColumns(_ outlet: UInt32) {}
  var secondary: UINavigationController?
  func splitColumnNavs() -> [UINavigationController] { secondary.map { [$0] } ?? [] }
  func splitColumnOwner(_ nav: UINavigationController) -> (outlet: UInt32, column: UInt32)? {
    nav === secondary ? (100, 1) : nil
  }
  func splitColumnNav(_ outlet: UInt32, _ column: UInt32) -> UINavigationController? { nil }
  func teardownSplitColumns(_ outlet: UInt32) {}
}

@main
final class ProbeAppDelegate: UIResponder, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    configurationForConnecting connectingSceneSession: UISceneSession,
    options: UIScene.ConnectionOptions
  ) -> UISceneConfiguration {
    let config = UISceneConfiguration(name: "Exact", sessionRole: connectingSceneSession.role)
    config.delegateClass = SceneDelegate.self
    return config
  }
}

@MainActor
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene, willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    guard let ws = scene as? UIWindowScene else { return }
    let window = UIWindow(windowScene: ws)
    let rootVC = UIViewController()
    let recorder = BoundsRecorder()
    let host = SessionView(frame: window.bounds)
    host.session = Unmanaged.passUnretained(recorder).toOpaque()
    rootVC.view = host
    window.rootViewController = rootVC
    window.makeKeyAndVisible()
    self.window = window

    let onlyCase = CommandLine.arguments.first(where: { $0.hasPrefix("--only=") })?
      .replacingOccurrences(of: "--only=", with: "")
    let shouldRun: (String) -> Bool = { name in onlyCase == nil || onlyCase == name }

    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
      Task { @MainActor in
        await Self.runChecks(window: window, host: host, recorder: recorder, shouldRun: shouldRun)
      }
    }
  }

  static func writeReport(failures: [String]) {
    let dir = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    let out = dir.appendingPathComponent("modal-sheet-bounds.json")
    let data = try! JSONSerialization.data(withJSONObject: ["failures": failures])
    try! data.write(to: out, options: .atomic)
  }

  static func runChecks(
    window: UIWindow, host: SessionView, recorder: BoundsRecorder,
    shouldRun: (String) -> Bool
  ) async {
    var failures: [String] = []
    func check(_ cond: Bool, _ msg: String) {
      if !cond { failures.append(msg) }
    }
    func present(_ step: String) {
      do {
        try host.presentEntries()
      } catch {
        check(false, "\(step) presentEntries threw: \(error)")
      }
    }
    func waitUntil(timeoutMs: UInt64 = 2000, _ predicate: () -> Bool) async -> Bool {
      let deadline = Date(timeIntervalSinceNow: Double(timeoutMs) / 1000.0)
      while !predicate() && Date() < deadline {
        try? await Task.sleep(nanoseconds: 10_000_000)
      }
      return predicate()
    }
    func drainPendingMainTurns() async {
      for _ in 0..<3 {
        await withCheckedContinuation { cont in
          DispatchQueue.main.async { cont.resume() }
        }
      }
    }

    let home = ExactSceneEntry(
      visit: 1, node: 10, outlet: 100, order: 0,
      presentation: ScenePresentation.push.rawValue, route: 1, modal_group: 0, column: 0)
    let sheet = ExactSceneEntry(
      visit: 2, node: 20, outlet: 100, order: 1,
      presentation: ScenePresentation.sheet.rawValue, route: 2, modal_group: 2, column: 0)
    let full = ExactSceneEntry(
      visit: 3, node: 30, outlet: 100, order: 1,
      presentation: ScenePresentation.fullscreen.rawValue, route: 3, modal_group: 3, column: 0)

    if shouldRun("collapse") && !shouldRun("present") {
      if #available(iOS 26, *) {
        let parent = window.rootViewController!
        let snap = Snapshot()
        var gallery = home
        gallery.column = 1
        let detail = ExactSceneEntry(visit: 3, node: 30, outlet: 100, order: 1, column: 1)
        var info = sheet
        info.presentation = ScenePresentation.inspector.rawValue
        info.column = 3
        info.modal_group = 0
        snap.entries = [gallery, detail, info]
        host.snapshot = snap
        host.entryByNode = [10: gallery, 30: detail, 20: info]
        let nav = UINavigationController()
        host.secondary = nav
        nav.delegate = host
        let stack = [gallery, detail].map { host.modalEntryController($0) }
        nav.setViewControllers(stack, animated: false)
        let split = makeColumnContainer(host, nav) as! UISplitViewController
        split.traitOverrides.horizontalSizeClass = .regular
        parent.addChild(split)
        host.addSubview(split.view)
        split.view.frame = CGRect(x: 0, y: 0, width: 1050, height: 700)
        split.didMove(toParent: parent)
        split.view.layoutIfNeeded()
        host.modalEntryController(info).view.backgroundColor = .systemGroupedBackground
        let attached = syncInspector(host, snap.entries)
        check(attached == info.visit && !split.isCollapsed, "missing initial inspector")
        let panel = host.controllers[info.visit]
        func checkMaterial() {
          host.checkInspectorPaint(info, check)
          check(
            panel?.view.backgroundColor == .clear && panel?.view.isOpaque == false,
            "inspector masks column material")
          check(stack.last?.view.backgroundColor == .systemBackground, "detail lost its background")
        }
        checkMaterial()
        await drainPendingMainTurns()
        let scroll = UIScrollView()
        stack.last?.view.addSubview(scroll)
        let button = UIButton()
        panel?.view.addSubview(button)
        func ordered(_ content: [Any]) -> [Any] {
          inspectorAutomation(host, content, container: accessibilityContainerView)
        }
        let group = UIAccessibilityElement(accessibilityContainer: button)
        func checkOrder() {
          for item: NSObject in [button, group] {
            let roots = host.rootAutomationList(ordered([scroll, item]))
            check(
              roots.count == 2 && roots.first as? UIView === inspectorChrome(host)?.0.viewIfLoaded
                && roots[1] as? UIView === scroll, "flat inspector automation")
          }
        }
        checkOrder()
        check(
          ordered([scroll, host]).count == 2, "exposed excluded inspector")
        button.accessibilityViewIsModal = true
        check(ordered([button]).count == 1, "expanded a modal scope")
        button.accessibilityViewIsModal = false
        let column = inspectorChrome(host)?.0.viewIfLoaded
        column?.accessibilityElementsHidden = true
        check(ordered([scroll, button]).count == 2, "exposed hidden inspector")
        column?.accessibilityElementsHidden = false
        split.traitOverrides.horizontalSizeClass = .compact
        split.view.layoutIfNeeded()
        let collapsed = await waitUntil { split.isCollapsed && split.transitionCoordinator == nil }
        await drainPendingMainTurns()
        check(collapsed, "compact size class did not collapse")
        check(
          ordered([scroll, button]).count == 2, "exposed collapsed inspector")
        check(host.posts == 0 && host.refused == nil, "collapse posted Back")
        check(
          panel != nil && panel?.navigationController == nil
            && split.presentedViewController == nil,
          "inspector unavailable for sheet handoff")
        check(
          panel?.view.backgroundColor == .systemGroupedBackground && panel?.view.isOpaque == true,
          "sheet retained column transparency")
        host.checkSheetPaint(info, check)
        check(nav.viewControllers == stack && nav.view.window === window, "lost compact detail")
        panel?.view.backgroundColor = .secondarySystemGroupedBackground
        panel?.view.isOpaque = false
        split.traitOverrides.horizontalSizeClass = .regular
        split.view.layoutIfNeeded()
        let expanded = await waitUntil {
          !split.isCollapsed && split.transitionCoordinator == nil
            && mountedInspector(host) == info.visit
        }
        check(
          expanded && nav.viewControllers == stack && host.controllers[info.visit] === panel
            && panel?.view.window === window && host.posts == 0,
          "lost detail or inspector on expansion")
        checkOrder()
        checkMaterial()
        host.checkInspectorTransfer(info, check)
        // A later reconciliation can hide a second presentation.
        _ = split.delegate?.splitViewController?(
          split, topColumnForCollapsingToProposedTopColumn: .secondary)
        check(
          panel?.navigationController == nil && split.viewController(for: .inspector) == nil,
          "late inspector release")
        check(
          panel?.view.backgroundColor == .secondarySystemGroupedBackground
            && panel?.view.isOpaque == false, "second handoff lost sheet appearance")
        let sidebar = ReenteringSidebar(rootViewController: UIViewController())
        parent.addChild(sidebar)
        host.addSubview(sidebar.view)
        sidebar.didMove(toParent: parent)
        let leading = CGRect(x: 0, y: 0, width: 320, height: 700)
        let trailing = CGRect(x: 320, y: 0, width: 730, height: 700)
        func pair(_ frames: [CGRect]) -> Bool {
          shareSplitColumns(sidebar, nav, frames)
        }
        var keptParent = false
        sidebar.onRemoval = {
          keptParent = pair([leading, trailing]) && sidebar.parent === parent
        }
        check(
          pair([leading, trailing]) && split.viewController(for: .primary) === sidebar,
          "sidebar outside inspector split")
        check(
          keptParent && sidebar.onRemoval == nil && sidebar.parent === split,
          "sidebar lost its parent during nested layout")
        check(
          !pair([leading, trailing.offsetBy(dx: 1, dy: 0)]) && sidebar.parent === parent
            && sidebar.view.superview === host, "split crossed hinge")
        check(
          pair([trailing, leading]) && split.view.frame == leading.union(trailing),
          "split lost reversed columns")
        check(
          pair([leading, trailing]) && nav.viewControllers == stack,
          "changed detail on repeated placement")
        split.traitOverrides.horizontalSizeClass = .compact
        split.view.layoutIfNeeded()
        let settled = await waitUntil { split.isCollapsed && split.transitionCoordinator == nil }
        check(
          settled && pair([leading, trailing]) && split.viewController(for: .primary) === sidebar,
          "released sidebar for stale wide frames")
        let compact = host.bounds.width
        let left = CGRect(x: 0, y: 0, width: compact / 2, height: host.bounds.height)
        let right = left.offsetBy(dx: left.width, dy: 0)
        check(
          !pair([left, right]) && sidebar.parent === parent && !pair([left, right]),
          "shared a settled compact pair")
        split.traitOverrides.horizontalSizeClass = .regular
        split.view.layoutIfNeeded()
        let restored = await waitUntil { !split.isCollapsed && split.transitionCoordinator == nil }
        check(
          restored && pair([leading, trailing]) && nav.viewControllers == stack && host.posts == 0,
          "lost detail during sidebar handoff")
        check(syncInspector(host, snap.entries) == info.visit, "paired inspector unavailable")
        split.willMove(toParent: nil)
        split.view.removeFromSuperview()
        split.removeFromParent()
        check(
          panel?.navigationController == nil
            && panel?.view.backgroundColor == .secondarySystemGroupedBackground
            && panel?.view.isOpaque == false, "teardown retained the inspector")
        check(
          sidebar.parent === parent && sidebar.view.superview === host, "lost sidebar on teardown")

        let columns = SplitHost()
        host.navigation[100] = sidebar
        let initial = CGRect(x: 0, y: 0, width: 120, height: 300)
        let other = CGRect(x: 140, y: 0, width: 180, height: 300)
        host.reportedColumns = [initial, other]
        let pages = [UIViewController(), UIViewController()]
        pages[1].view = SceneContent()
        func installColumns() {
          _ = columns.syncColumns(
            host, outlet: 100, entries: [home, detail],
            buildController: { pages[Int($0.column)] },
            makeNavController: { _ in UINavigationController() })
        }
        installColumns()
        check(
          pages[1].navigationController?.isNavigationBarHidden == true, "new detail reserved a bar")
        check(sidebar.view.frame == initial, "missed reported columns")
        host.reportedColumns = []
        columns.layoutColumns(host, outlet: 100)
        check(sidebar.view.frame == initial, "invented columns during collapse")
        columns.teardownSecondaryColumns(outlet: 100)
        installColumns()
        let fallback = sidebar.view.frame
        check(fallback.width > 0 && fallback != initial, "missing fallback on first placement")
        host.reportedColumns = [initial, other]
        columns.layoutColumns(host, outlet: 100)
        check(sidebar.view.frame == initial, "missed authoritative frames after fallback")
        let page = pages[1]
        let body = UIView(frame: page.view.bounds)
        let sibling = UIView()
        page.view.addSubview(sibling)
        let editor = UITextField(frame: CGRect(x: 4, y: 8, width: 132, height: 40))
        body.addSubview(editor)
        page.view.addSubview(body)
        var ended = 0
        editor.addAction(UIAction { _ in ended += 1 }, for: .editingDidEnd)
        var compactDetail = detail
        compactDetail.column = 0
        func collapse(_ entries: [ExactSceneEntry]) {
          func pageFor(_ entry: ExactSceneEntry) -> UIViewController {
            entry.visit == detail.visit ? page : pages[0]
          }
          if !columns.syncColumns(
            host, outlet: 100, entries: entries, buildController: pageFor,
            makeNavController: { _ in UINavigationController() })
          {
            sidebar.setViewControllers(entries.map(pageFor), animated: false)
            sidebar.view.layoutIfNeeded()
          }
        }
        func checkEditor(_ direction: String) {
          check(
            editor.isFirstResponder && editor.window === window && ended == 0,
            "lost editing on " + direction)
          check(
            editor.markedTextRange.map { editor.text(in: $0) } == "xyz",
            "lost composition on " + direction)
          check(
            editor.selectedTextRange.map {
              editor.offset(from: editor.beginningOfDocument, to: $0.start) == 1
                && editor.offset(from: $0.start, to: $0.end) == 1
            } == true, "lost selection on " + direction)
          check(
            page.view.subviews.first === sibling && page.view.subviews.last === body,
            "misplaced content on " + direction)
        }
        check(editor.becomeFirstResponder(), "editor did not focus")
        editor.setMarkedText("xyz", selectedRange: NSRange(location: 1, length: 1))
        checkEditor("initial focus")
        for _ in 0..<2 {
          collapse([home, compactDetail])
          checkEditor("collapse")
          installColumns()
          checkEditor("expansion")
        }
        collapse([home])
        check(!editor.isFirstResponder && ended == 1, "retained a dismissed editor")

        // Removing the outgoing stack before moving the content must end the edit.
        installColumns()
        check(editor.becomeFirstResponder(), "missing teardown control")
        columns.teardownSecondaryColumns(outlet: 100)
        collapse([home, compactDetail])
        check(!editor.isFirstResponder && ended == 2, "teardown control did not end editing")
        columns.teardownSecondaryColumns(outlet: 100)

        sidebar.setViewControllers([pages[0]], animated: false)
        host.checkEmptyDetail(home, detail, leading, trailing, check)
      } else {
        failures.append("requires iOS 26")
      }
      writeReport(failures: failures)
      return
    }
    if shouldRun("push") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      var secondary = detail
      secondary.column = 1
      check(!SessionView.changesNavigation(from: detail, to: detail), "unchanged visit moved")
      check(SessionView.changesNavigation(from: secondary, to: detail), "missed collapse")
      check(SessionView.changesNavigation(from: detail, to: secondary), "missed expansion")
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      host.snapshot = snap
      snap.all = [100, 10, 40, 50]
      func install(_ stack: [ExactSceneEntry]) {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      }
      install([home])
      let nav = host.navigation[100]!
      check(nav.transitionCoordinator == nil, "initial installation animated")
      host.columns = 2
      install([home, detail])
      check(nav.transitionCoordinator == nil, "split collapse animated an existing detail")
      _ = await waitUntil { nav.transitionCoordinator == nil }
      host.columns = 1
      let previous = nav.topViewController!
      install([home, detail, next])
      let transition = nav.transitionCoordinator
      check(
        transition?.isAnimated == true && transition?.viewController(forKey: .from) === previous
          && transition?.viewController(forKey: .to) === nav.topViewController,
        "missing native push between retained and new controllers")
      host.navigationController(nav, didShow: previous, animated: true)
      check(host.posts == 0 && host.refused == nil, "late push completion posted Back")
      let finished = await waitUntil { nav.transitionCoordinator == nil }
      check(finished && nav.viewControllers.count == 3, "push failed to settle")
      host.checkColumnPush(home, check)
      let settled = await waitUntil { host.secondary?.transitionCoordinator == nil }
      check(settled && host.posts == 0, "split push did not settle cleanly")
      host.checkColumnPop(check)
      let returned = await waitUntil { host.secondary?.transitionCoordinator == nil }
      check(returned && host.posts == 0 && host.refused == nil, "split pop posted another Back")
      writeReport(failures: failures)
      return
    }
    if shouldRun("sheet_drag") && !shouldRun("present") {
      // A resize can request attachment before a sheet drag settles.
      let snap = Snapshot()
      var requested = sheet
      requested.presentation = ScenePresentation.inspector.rawValue
      snap.all = [100, 10, 20]
      snap.entries = [home, requested]
      host.snapshot = snap
      host.entryByNode = [10: home, 20: requested]
      let info = UIViewController()
      let moving = DraggingSheet(rootViewController: info)
      host.modals.navigation[2] = moving
      host.modals.order = [2]
      host.modals.outlets[2] = 100
      let pc = UIPresentationController(presentedViewController: moving, presenting: nil)
      host.presentationControllerWillDismiss(pc)
      for item in [requested, sheet] {
        snap.entries = [home, item]
        host.entryByNode[20] = item
        do { try host.presentEntries() } catch { check(false, "drag interrupted") }
        check(
          host.modals.group(of: moving) == 2 && moving.topViewController === info,
          "a fold during dismissal lost the registered sheet")
      }
      let child = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 2, modal_group: 2)
      snap.all.append(40)
      snap.entries.append(child)
      host.entryByNode[40] = child
      do { try host.presentEntries() } catch { check(false, "push during drag failed") }
      check(moving.topViewController === info, "a push interrupted the drag")
      moving.dragging = false
      host.cancelledSheetDrag(pc)
      await drainPendingMainTurns()
      check(
        moving.topViewController?.view.tag == 40 && host.posts == 0,
        "a cancelled drag lost a deferred push or posted Back")
      snap.generation += 1
      host.presentationControllerDidDismiss(pc)
      check(
        host.posts == 0 && host.modals.navigation[2] === moving,
        "a late completion after cancellation removed the surviving sheet")
      moving.dragging = true
      host.presentationControllerWillDismiss(pc)
      snap.generation += 1
      moving.dragging = false
      moving.dismiss(animated: false)
      host.presentationControllerDidDismiss(pc)
      check(host.posts == 0, "a stale dismissal popped replacement content")
      host.modals.retire(keeping: [])
      var guarded = sheet
      guarded.backGuarded = true
      snap.entries = [home, guarded]
      host.modals.navigation[2] = moving
      host.modals.order = [2]
      host.modals.outlets[2] = 100
      check(
        !host.presentationControllerShouldDismiss(pc) && host.posts == 0,
        "asking permission must not post a guarded Back")
      host.presentationControllerDidAttemptToDismiss(pc)
      check(host.posts == 1 && recorder.backs == 1, "a guarded drag must deliver exactly one Back")

      // A guarded child can arrive after the root has accepted the drag.
      snap.entries = [home, sheet]
      moving.dragging = true
      host.presentationControllerWillDismiss(pc)
      var edited = child
      edited.backGuarded = true
      snap.entries.append(edited)
      host.entryByNode[40] = edited
      do { try host.presentEntries() } catch { check(false, "guarded push during drag failed") }
      moving.dragging = false
      host.presentationControllerDidDismiss(pc)
      host.presentationControllerDidDismiss(pc)
      await drainPendingMainTurns()
      check(
        host.posts == 2 && recorder.backs == 2,
        "a completed drag bypassed the new guard: \(host.posts) posts and \(recorder.backs) backs")
      let restored = await waitUntil {
        host.modals.navigation[2]?.topViewController?.view.tag == 40
      }
      check(restored, "the guarded child was not restored")
      check(
        host.modals.navigation[2]?.isModalInPresentation == true, "the new guard was not restored")
      host.modals.retire(keeping: [])
      await drainPendingMainTurns()
      writeReport(failures: failures)
      return
    }
    if shouldRun("interactive") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      host.snapshot = snap
      snap.all = [100, 10, 20, 40, 50]
      func syncInstall(_ stack: [ExactSceneEntry]) {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: false) }
      }
      func startInteractivePop(_ nav: UINavigationController, progress: CGFloat) async {
        let animator = InteractivePopAnimator()
        let driver = UIPercentDrivenInteractiveTransition()
        host.interactiveAnimator = animator
        host.interactiveDriver = driver
        nav.popViewController(animated: true)
        _ = await waitUntil(timeoutMs: 500) { nav.transitionCoordinator?.isInteractive == true }
        driver.update(progress)
      }

      syncInstall([home, detail])
      let nav = host.navigation[100]!
      let homeVC = host.controllers[home.visit]!
      let detailVC = host.controllers[detail.visit]!

      // 1. Unchanged stack with repeated concurrent revisions during drag, then CANCEL -> 0 Backs.
      await startInteractivePop(nav, progress: 0.35)
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive pop did not enter interactive state before cancel check"
      )
      for _ in 0..<3 {
        UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1
          && Set(host.interactiveReconcileOutlets.keys) == [100],
        "interactive swipe-back overwritten mid-drag (cancel case)"
      )
      let cancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      cancelDriver?.cancel()
      let cancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        cancelSettled && nav.viewControllers == [homeVC, detailVC] && host.posts == 0
          && host.refused == nil,
        "cancelled interactive swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 2. Unchanged stack with concurrent revision during drag, then FINISH -> 1 Back, no snap-back.
      await startInteractivePop(nav, progress: 0.65)
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (finish case)"
      )
      let finishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      finishDriver?.finish()
      let finishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        finishSettled && nav.viewControllers == [homeVC] && host.posts == 1
          && host.refused == nil,
        "completed interactive swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 3. Divergent push during drag, then CANCEL -> reconciles to [home, detail, next], 0 Backs.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.3)
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (divergent cancel case)"
      )
      let divCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      divCancelDriver?.cancel()
      let divCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        divCancelSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "divergent cancelled swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 4. Divergent push during drag, then FINISH -> reconciles to [home, detail, next], 0 Backs, no refuse.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.7)
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.transitionCoordinator?.isInteractive == true && nav.viewControllers.count == 1,
        "interactive swipe-back overwritten mid-drag (divergent finish case)"
      )
      let divFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      divFinishDriver?.finish()
      let divFinishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        divFinishSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "divergent finished swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 5. Modal sheet presented during interactive swipe -> FINISH -> 0 Backs, sheet intact, main reconciles.
      host.posts = 0
      syncInstall([home, detail])
      await startInteractivePop(nav, progress: 0.7)
      snap.entries = [home, detail, sheet]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      let sheetPresentedMidSwipe = await waitUntil(timeoutMs: 1200) {
        host.modals.navigation[2]?.presentingViewController != nil
      }
      check(
        sheetPresentedMidSwipe && nav.transitionCoordinator?.isInteractive == true
          && nav.viewControllers.count == 1,
        "modal sheet mid-swipe setup failed (presented=\(sheetPresentedMidSwipe), interactive=\(nav.transitionCoordinator?.isInteractive == true))"
      )
      let modalFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      modalFinishDriver?.finish()
      let modalFinishSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        modalFinishSettled && host.posts == 0 && host.refused == nil
          && nav.viewControllers == [homeVC, detailVC]
          && host.modals.navigation[2]?.presentingViewController != nil
          && host.modals.navigation[2]?.viewIfLoaded?.window != nil
          && host.interactiveDivergedNavs.isEmpty,
        "modal presented during interactive swipe failed (posts=\(host.posts), mainCount=\(nav.viewControllers.count), modalUp=\(host.modals.navigation[2]?.presentingViewController != nil), refused=\(host.refused ?? "nil"))"
      )
      let retiring = host.modals.navigation[2]
      syncInstall([home, detail])
      let detached = await waitUntil { retiring?.viewIfLoaded?.window == nil }
      check(detached && host.modals.navigation[2] == nil, "sheet still attached before next swipe")
      await drainPendingMainTurns()

      // 6. Concurrent route removal at mid-swipe retains .from content through transition completion/cancellation.
      host.posts = 0
      syncInstall([home, detail])
      let draggedDetailVC = host.controllers[detail.visit]!
      let draggedChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      draggedDetailVC.view.addSubview(draggedChild)
      await startInteractivePop(nav, progress: 0.45)
      check(
        nav.transitionCoordinator?.isInteractive == true
          && nav.transitionCoordinator?.viewController(forKey: .from) === draggedDetailVC,
        "interactive .from setup failed before concurrent removal check"
      )
      snap.entries = [home]
      host.entryByNode = [10: home]
      host.retainDepartingLayers([detail.visit], replacing: [], with: snap, animated: true)
      let retainedFromMidSwipe = host.retireNavigationView(draggedChild)
      host.departingLayers.removeAll()
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        retainedFromMidSwipe && draggedChild.superview === draggedDetailVC.view
          && nav.transitionCoordinator?.isInteractive == true,
        "concurrent removal mid-swipe dropped .from departing view (retained=\(retainedFromMidSwipe))"
      )
      let removeCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      removeCancelDriver?.cancel()
      let removeCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        removeCancelSettled && nav.viewControllers == [homeVC] && host.posts == 0
          && host.refused == nil,
        "concurrent removal mid-swipe failed to reconcile after cancel (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 7. Chrome-only (!navChanged) navigation bar visibility update deferred during interactive swipe applies on cancel.
      host.posts = 0
      syncInstall([home, detail])
      nav.setNavigationBarHidden(false, animated: false)
      await startInteractivePop(nav, progress: 0.35)
      let deferredInteractiveBar = deferPendingNavigationBarHidden(host, outlet: 100, hidden: true)
      host.finishPendingPops()
      check(
        deferredInteractiveBar && !nav.isNavigationBarHidden && host.pendingBarHidden[100] == true
          && host.interactiveChromeCoords.count == 1,
        "chrome-only interactive bar deferral failed mid-swipe"
      )
      let chromeCancelDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      chromeCancelDriver?.cancel()
      let chromeCancelSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveChromeCoords.isEmpty
      }
      await drainPendingMainTurns()
      check(
        chromeCancelSettled && nav.isNavigationBarHidden && host.pendingBarHidden.isEmpty
          && host.posts == 0 && host.refused == nil,
        "chrome-only deferred bar visibility dropped on cancelled swipe (hidden=\(nav.isNavigationBarHidden), pending=\(host.pendingBarHidden.count))"
      )
      nav.setNavigationBarHidden(false, animated: false)

      // 8. Post-lift interactive swipe (isInteractive == false && initiallyInteractive == true):
      func startPostLiftPop(_ nav: UINavigationController) async -> Bool {
        await startInteractivePop(nav, progress: 0.2)
        let d = host.interactiveDriver
        host.interactiveDriver = nil
        host.interactiveAnimator = nil
        d?.finish()
        try? await Task.sleep(nanoseconds: 25_000_000)
        return nav.transitionCoordinator?.isInteractive == false
          && nav.transitionCoordinator?.initiallyInteractive == true
      }

      // 8a. Divergent push [home, detail, next] post-lift -> reconciles cleanly, 0 Backs, no refuse.
      host.posts = 0
      syncInstall([home, detail])
      let postLiftPushReady = await startPostLiftPop(nav)
      check(
        postLiftPushReady,
        "post-lift push did not reach non-interactive initiallyInteractive state")
      snap.entries = [home, detail, next]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.viewControllers.count == 1 && Set(host.interactiveReconcileOutlets.keys) == [100],
        "post-lift push overwrote in-flight interactive pop"
      )
      let postLiftPushSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftPushSettled && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[next.visit] && host.posts == 0
          && host.refused == nil && host.interactiveDivergedNavs.isEmpty,
        "post-lift push failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 8b. Unchanged stack post-lift -> posts 1 Back, no snap-back restore.
      host.posts = 0
      syncInstall([home, detail])
      let postLiftSameReady = await startPostLiftPop(nav)
      check(
        postLiftSameReady,
        "post-lift unchanged did not reach non-interactive initiallyInteractive state")
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        nav.viewControllers.count == 1 && Set(host.interactiveReconcileOutlets.keys) == [100],
        "post-lift unchanged revision restored detail mid-flight"
      )
      let postLiftSameSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftSameSettled && nav.viewControllers == [homeVC] && host.posts == 1
          && host.refused == nil,
        "post-lift unchanged failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 8c. Concurrent detail removal post-lift -> retains .from view and settles on [home].
      host.posts = 0
      syncInstall([home, detail])
      let postLiftDetailVC = host.controllers[detail.visit]!
      let postLiftChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      postLiftDetailVC.view.addSubview(postLiftChild)
      let postLiftRemReady = await startPostLiftPop(nav)
      check(
        postLiftRemReady,
        "post-lift removal did not reach non-interactive initiallyInteractive state")
      snap.entries = [home]
      host.entryByNode = [10: home]
      host.retainDepartingLayers([detail.visit], replacing: [], with: snap, animated: true)
      let retainedPostLift = host.retireNavigationView(postLiftChild)
      host.departingLayers.removeAll()
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        retainedPostLift && postLiftChild.superview === postLiftDetailVC.view,
        "post-lift concurrent removal dropped .from departing view (retained=\(retainedPostLift))"
      )
      let postLiftRemSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        postLiftRemSettled && nav.viewControllers == [homeVC] && host.posts == 0
          && host.refused == nil,
        "post-lift removal failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )

      // 9. Split-column column-0 interactive swipe ignores column-1 entries when checking divergence.
      host.posts = 0
      let col1 = ExactSceneEntry(visit: 9, node: 90, outlet: 100, order: 2, column: 1)
      syncInstall([home, detail])
      host.columns = 2
      snap.entries = [home, detail, col1]
      host.entryByNode = Dictionary(uniqueKeysWithValues: snap.entries.map { ($0.node, $0) })
      await startInteractivePop(nav, progress: 0.6)
      UIView.performWithoutAnimation { try! host.presentEntries(animatePush: true) }
      check(
        host.interactiveDivergedNavs.isEmpty,
        "split column-0 swipe falsely diverged on column-1 entries"
      )
      let splitFinishDriver = host.interactiveDriver
      host.interactiveDriver = nil
      host.interactiveAnimator = nil
      splitFinishDriver?.finish()
      let splitSettled = await waitUntil(timeoutMs: 1500) {
        nav.transitionCoordinator == nil && host.posts == 1
          && host.interactiveReconcileOutlets.isEmpty
      }
      await drainPendingMainTurns()
      check(
        splitSettled && nav.viewControllers == [homeVC] && host.posts == 1 && host.refused == nil,
        "split column-0 swipe failed (count=\(nav.viewControllers.count), posts=\(host.posts), refused=\(host.refused ?? "nil"))"
      )
      host.columns = 1

      writeReport(failures: failures)
      return
    }
    if shouldRun("pop") && !shouldRun("present") {
      let snap = Snapshot()
      let detail = ExactSceneEntry(visit: 4, node: 40, outlet: 100, order: 1)
      let next = ExactSceneEntry(visit: 5, node: 50, outlet: 100, order: 2)
      let other = ExactSceneEntry(visit: 6, node: 60, outlet: 100, order: 2)
      let extra = ExactSceneEntry(visit: 7, node: 70, outlet: 100, order: 3)
      let sheetDetail = ExactSceneEntry(
        visit: 8, node: 80, outlet: 100, order: 2,
        presentation: ScenePresentation.sheet.rawValue, route: 4, modal_group: 2, column: 0)
      host.snapshot = snap
      snap.all = [100, 10, 20, 40, 50, 60, 70, 80]
      @discardableResult func applyStack(
        _ stack: [ExactSceneEntry], removed: Set<UInt64> = [],
        replacing old: [ExactSceneEntry] = [],
        animate: Bool = true, retireCheck: (() -> Void)? = nil, beforeFinish: (() -> Void)? = nil
      ) -> Bool {
        snap.entries = stack
        host.entryByNode = Dictionary(uniqueKeysWithValues: stack.map { ($0.node, $0) })
        host.retainDepartingLayers(
          removed, replacing: old, with: snap,
          animated: animate && !UIAccessibility.isReduceMotionEnabled)
        retireCheck?()
        var retained = false
        func finish() {
          retained = !host.departingLayers.isEmpty
          beforeFinish?()
          host.departingLayers.removeAll()
          host.finishPendingPops()
        }
        UIView.performWithoutAnimation {
          try! host.presentEntries(animatePush: animate)
          if !animate { finish() }
        }
        if animate { finish() }
        return retained
      }

      // Initial install stays synchronous and keeps interactivePopGestureRecognizer enabled.
      applyStack([home])
      let nav = host.navigation[100]!
      check(nav.transitionCoordinator == nil, "initial installation animated")
      check(
        nav.interactivePopGestureRecognizer?.isEnabled == true,
        "interactivePopGestureRecognizer disabled on non-guarded UINavigationController"
      )

      // Multi-route install stays synchronous; replacement stays synchronous and does not retain layers.
      applyStack([home, detail, next])
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 3,
        "multi-route install animated")
      let replacementRetained = applyStack([home, detail, other], removed: [next.visit])
      check(!replacementRetained, "replacement retained departingLayers unexpectedly")
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 3
          && nav.topViewController === host.controllers[other.visit],
        "replacement animated unexpectedly"
      )

      // performWithoutAnimation (animatePush: false) pop stays synchronous and does not retain layers.
      applyStack([home, detail, other, extra], animate: false)
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 4,
        "suppressed push animated")
      let suppressedRetained = applyStack(
        [home, detail, other], removed: [extra.visit], animate: false)
      check(
        !suppressedRetained, "performWithoutAnimation pop retained departingLayers unexpectedly")
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 3,
        "performWithoutAnimation pop animated unexpectedly"
      )

      // Multi-route pop stays synchronous and does not retain layers.
      applyStack([home, detail, other, extra], animate: false)
      let multiPopRetained = applyStack([home, detail], removed: [other.visit, extra.visit])
      check(!multiPopRetained, "multi-route pop retained departingLayers unexpectedly")
      check(
        nav.transitionCoordinator == nil && nav.viewControllers.count == 2,
        "multi-route pop animated")
      applyStack([home, detail, other], animate: false)

      // Visible single-route unguarded pop retains departing hierarchy, defers nav bar hide, animates, and settles.
      nav.setNavigationBarHidden(false, animated: false)
      let popped = host.controllers[other.visit]!
      let destination = host.controllers[detail.visit]!
      let departingChild = UIView(frame: CGRect(x: 0, y: 0, width: 20, height: 20))
      popped.view.addSubview(departingChild)
      var retainedDuringRemove = false
      var deferredBar = false
      var barVisibleBeforePop = false
      applyStack(
        [home, detail], removed: [other.visit],
        retireCheck: {
          retainedDuringRemove = host.retireNavigationView(departingChild)
        },
        beforeFinish: {
          deferredBar = deferPendingNavigationBarHidden(host, outlet: 100, hidden: true)
          barVisibleBeforePop = !nav.isNavigationBarHidden
        })
      check(
        retainedDuringRemove && departingChild.superview === popped.view,
        "departing view was not retained during pop")
      check(
        deferredBar && barVisibleBeforePop && nav.isNavigationBarHidden
          && host.pendingBarHidden.isEmpty,
        "pending pop bar-hidden state snapped early or did not apply")
      let popTransition = nav.transitionCoordinator
      check(
        popTransition?.isAnimated == true
          && popTransition?.viewController(forKey: .from) === popped
          && popTransition?.viewController(forKey: .to) === destination,
        "missing native pop between outgoing and destination controllers"
      )
      let popSettled = await waitUntil { nav.transitionCoordinator == nil }
      nav.setNavigationBarHidden(false, animated: false)
      check(
        popSettled && nav.viewControllers.count == 2 && nav.topViewController === destination
          && host.posts == 0 && host.refused == nil,
        "pop failed to settle cleanly"
      )

      // Publish the destination while UIKit is still sliding the detail away.
      nav.popViewController(animated: true)
      nav.view.layoutIfNeeded()
      let slide = nav.transitionCoordinator
      check(slide != nil && host.posts == 1, "Back waited for the slide to end")
      let retained = applyStack([home], removed: [detail.visit])
      check(retained, "native Back lost the departing page")
      check(
        nav.transitionCoordinator === slide && nav.viewControllers.count == 1,
        "revision during UIKit-driven pop replaced the transition")
      let finished = await waitUntil { nav.transitionCoordinator == nil }
      check(
        finished && host.posts == 1 && host.refused == nil,
        "UIKit-driven pop failed to settle with one Back")

      // Already-presented modal UINavigationController animates visible single-route push and pop.
      applyStack([home, sheet])
      let modalReady = await waitUntil(timeoutMs: 1500) {
        guard let m = host.modals.navigation[2] else { return false }
        return m.viewIfLoaded?.window != nil && m.transitionCoordinator == nil
          && !m.isBeingPresented
      }
      check(modalReady, "modal sheet failed to present")
      if let modalNav = host.modals.navigation[2], let sheetVC = host.controllers[sheet.visit] {
        check(
          modalNav.interactivePopGestureRecognizer?.isEnabled == true,
          "interactivePopGestureRecognizer disabled on modal UINavigationController"
        )
        let cover = UIViewController()
        modalNav.present(cover, animated: false)
        let coverUp = await waitUntil(timeoutMs: 1000) {
          modalNav.presentedViewController === cover && modalNav.transitionCoordinator == nil
            && !cover.isBeingPresented
        }
        check(coverUp, "cover controller failed to present over modalNav")
        applyStack([home, sheet, sheetDetail])
        check(
          modalNav.transitionCoordinator == nil && modalNav.viewControllers.count == 2,
          "covered modal animated push behind presented controller (coord=\(modalNav.transitionCoordinator != nil), count=\(modalNav.viewControllers.count))"
        )
        let coveredModalRetained = applyStack([home, sheet], removed: [sheetDetail.visit])
        check(
          !coveredModalRetained && modalNav.transitionCoordinator == nil
            && modalNav.viewControllers.count == 1,
          "covered modal animated pop or retained layers behind presented controller (retained=\(coveredModalRetained), coord=\(modalNav.transitionCoordinator != nil), count=\(modalNav.viewControllers.count))"
        )
        modalNav.dismiss(animated: false)
        _ = await waitUntil(timeoutMs: 1000) {
          modalNav.presentedViewController == nil && modalNav.transitionCoordinator == nil
        }

        applyStack([home, sheet, sheetDetail])
        let modalPush = modalNav.transitionCoordinator
        check(
          modalPush?.isAnimated == true
            && modalPush?.viewController(forKey: .from) === sheetVC
            && modalPush?.viewController(forKey: .to) === modalNav.topViewController,
          "missing modal native push between root and detail controllers"
        )
        let modalPushSettled = await waitUntil { modalNav.transitionCoordinator == nil }
        check(
          modalPushSettled && modalNav.viewControllers.count == 2, "modal push failed to settle")

        modalNav.setNavigationBarHidden(false, animated: false)
        let modalPopped = host.controllers[sheetDetail.visit]!
        var deferredModalBar = false
        var modalBarVisibleBeforePop = false
        applyStack(
          [home, sheet], removed: [sheetDetail.visit],
          beforeFinish: {
            deferredModalBar = deferPendingModalBarHidden(host, group: 2, hidden: true)
            modalBarVisibleBeforePop = !modalNav.isNavigationBarHidden
          })
        check(
          deferredModalBar && modalBarVisibleBeforePop && modalNav.isNavigationBarHidden
            && host.pendingModalBarHidden.isEmpty,
          "pending modal pop bar-hidden state snapped early or did not apply"
        )
        let modalPop = modalNav.transitionCoordinator
        check(
          modalPop?.isAnimated == true
            && modalPop?.viewController(forKey: .from) === modalPopped
            && modalPop?.viewController(forKey: .to) === sheetVC,
          "missing modal native pop between outgoing and destination controllers"
        )
        let modalPopSettled = await waitUntil { modalNav.transitionCoordinator == nil }
        check(
          modalPopSettled && modalNav.viewControllers.count == 1 && host.refused == nil,
          "modal pop failed to settle"
        )

        let posts = host.posts
        modalNav.presentingViewController?.dismiss(animated: true)
        let detached = await waitUntil { modalNav.view.window == nil }
        check(detached, "UIKit did not detach the sheet")
        await drainPendingMainTurns()
        check(
          host.modals.navigation[2] == nil && host.posts == posts + 1,
          "a sheet detached without a delegate callback must deliver one dismissal")
        applyStack([home], removed: [sheet.visit])
        _ = await waitUntil(timeoutMs: 1000) { host.modals.navigation[2] == nil }
      }
      writeReport(failures: failures)
      return
    }
    if shouldRun("bar_refresh") {
      await Self.runBarRefresh(
        host: host, home: home, check: check,
        waitUntil: { timeoutMs, pred in await waitUntil(timeoutMs: timeoutMs, pred) })
      if CommandLine.arguments.contains("--only=bar_refresh") {
        writeReport(failures: failures)
        return
      }
    }
    if shouldRun("detent_order") {
      await Self.checkLargeFirstDetents(
        host: host, home: home, check: check,
        waitUntil: { timeoutMs, pred in await waitUntil(timeoutMs: timeoutMs, pred) })
      await drainPendingMainTurns()
      if CommandLine.arguments.contains("--only=detent_order") {
        writeReport(failures: failures)
        return
      }
    }
    if shouldRun("present") || shouldRun("detent_layout") {
      recorder.calls.removeAll()
      host.takeCount = 0
      let snap = Snapshot()
      snap.all = [100, 10, 20]
      snap.entries = [home, sheet]
      host.snapshot = snap
      host.entryByNode = [10: home, 20: sheet]
      present("sheet")
      _ = await waitUntil(timeoutMs: 1200) {
        host.modals.navigation[2]?.viewIfLoaded?.window != nil
          && recorder.calls.contains { $0.group == 2 }
      }
      await drainPendingMainTurns()

      if let nav = host.modals.navigation[2], let vc = host.controllers[2] {
        let reference = UINavigationController(rootViewController: UIViewController())
        check(
          nav.modalPresentationStyle == reference.modalPresentationStyle,
          "a sheet without an explicit size must follow UIKit’s navigation controller sizing")
        check(!recorder.calls.isEmpty, "presenting a sheet must report modal container bounds")
        if let lastInitial = recorder.calls.last {
          let expectedInitial = host.entryContent(sheet).size
          check(
            lastInitial.group == 2
              && abs(CGFloat(lastInitial.width) - expectedInitial.width) < 0.5
              && abs(CGFloat(lastInitial.height) - expectedInitial.height) < 0.5,
            "reported sheet bounds \(lastInitial) must match entryContent \(expectedInitial)"
          )
        }
        check(host.takeCount > 0, "changed modal bounds must invoke take()")

        // P1: syncing again at identical bounds produces zero extra calls and schedules no pending sync.
        let countBeforeNoop = recorder.calls.count
        let takesBeforeNoop = host.takeCount
        let body = CGRect(origin: .zero, size: CGSize(width: vc.view.bounds.width, height: 100))
        let layer = CALayer()
        for colour in [UIColor.blue, UIColor.yellow] {
          layer.backgroundColor = colour.cgColor
          applyFitSheetGround(vc.view, body, layer)
          check(vc.view.backgroundColor?.cgColor == colour.cgColor, "stale fit sheet ground")
        }
        applyFitSheetGround(vc.view, body.insetBy(dx: 16, dy: 0), layer)
        check(vc.view.backgroundColor == .systemBackground, "inset card painted the sheet")
        layer.backgroundColor = UIColor.blue.withAlphaComponent(0.5).cgColor
        applyFitSheetGround(vc.view, body, layer)
        check(vc.view.backgroundColor == .systemBackground, "translucent fill painted twice")
        layer.backgroundColor = UIColor.blue.cgColor
        applyFitSheetGround(vc.view, body, layer)
        applyFitSheetGround(vc.view, body, nil)
        check(vc.view.backgroundColor == .systemBackground, "removed fill stayed on the sheet")
        host.syncModalContainerBounds()
        if let content = vc.view as? SceneContent { host.sceneContentDidLayout(content) }
        check(
          !host.modals.boundsUpdatePending,
          "unchanged SceneContent layout must not schedule an extra async sync"
        )
        check(
          recorder.calls.count == countBeforeNoop && host.takeCount == takesBeforeNoop,
          "unchanged modal bounds must not re-invoke exact_session_set_modal_bounds or take()"
        )

        if shouldRun("detent_layout") {
          let beforeResizeCalls = recorder.calls.count
          let beforeResizeTakes = host.takeCount
          nav.view.frame = CGRect(x: 40, y: 200, width: 320, height: 340)
          vc.view.frame = CGRect(x: 0, y: 0, width: 320, height: 340)
          vc.view.setNeedsLayout()
          vc.view.layoutIfNeeded()
          _ = await waitUntil(timeoutMs: 1000) { recorder.calls.count > beforeResizeCalls }
          await drainPendingMainTurns()

          check(
            recorder.calls.count > beforeResizeCalls,
            "SceneContent.layoutSubviews resize must propagate updated modal bounds"
          )
          if let resized = recorder.calls.last {
            let expectedResized = host.entryContent(sheet).size
            check(
              resized.group == 2
                && abs(CGFloat(resized.width) - expectedResized.width) < 0.5
                && abs(CGFloat(resized.height) - expectedResized.height) < 0.5,
              "resized sheet bounds \(resized) must match new entryContent \(expectedResized)"
            )
          }
          check(host.takeCount > beforeResizeTakes, "resized sheet bounds must invoke take()")
        }

        // Dismiss sheet and verify reportedBounds cleared.
        snap.entries = [home]
        host.entryByNode = [10: home]
        present("dismiss")
        _ = await waitUntil(timeoutMs: 2500) {
          host.modals.navigation[2] == nil
            && window.rootViewController?.presentedViewController == nil
        }
        await drainPendingMainTurns()
        check(host.modals.reportedBounds[2] == nil, "retiring modal must clear reportedBounds")
      } else {
        check(false, "expected presented sheet navigation controller")
      }
    }

    if shouldRun("fullscreen") {
      recorder.calls.removeAll()
      let snap = Snapshot()
      snap.all = [100, 10, 30]
      snap.entries = [home, full]
      host.snapshot = snap
      host.entryByNode = [10: home, 30: full]
      present("fullscreen")
      let presented = await waitUntil(timeoutMs: 1500) {
        host.modals.navigation[3]?.viewIfLoaded?.window != nil
      }
      check(presented, ".fullScreen modal must enter window before checking zero bounds reports")
      await drainPendingMainTurns()
      check(
        recorder.calls.isEmpty,
        ".fullScreen modal must not report modal sheet bounds, got \(recorder.calls)"
      )
      snap.entries = [home]
      host.entryByNode = [10: home]
      try? host.presentEntries()
      _ = await waitUntil(timeoutMs: 2500) {
        host.modals.navigation[3] == nil
          && window.rootViewController?.presentedViewController == nil
      }
      await drainPendingMainTurns()
    }

    if shouldRun("animated_modal") {
      // 1. A modal presented over a visible root view with NO navigation stack (`navigation.isEmpty`)
      //    must still animate when `whole == 0` and animations are enabled.
      recorder.calls.removeAll()
      let rootOnlySnap = Snapshot()
      rootOnlySnap.all = [20]
      rootOnlySnap.entries = []
      host.snapshot = rootOnlySnap
      host.entryByNode = [:]
      UIView.performWithoutAnimation { try? host.presentEntries(animatePush: false) }
      check(host.navigation.isEmpty, "expected empty navigation stack for root-only modal test")
      rootOnlySnap.entries = [sheet]
      host.entryByNode = [20: sheet]
      UIView.performWithoutAnimation {
        try? host.presentEntries(animatePush: true)
      }
      if let rootModalNav = host.modals.navigation[2] {
        check(
          rootModalNav.transitionCoordinator?.isAnimated == true,
          "modal presented with navigation.isEmpty must still animate"
        )
        _ = await waitUntil(timeoutMs: 2500) {
          rootModalNav.transitionCoordinator == nil && rootModalNav.viewIfLoaded?.window != nil
        }
        rootOnlySnap.entries = []
        host.entryByNode = [:]
        UIView.performWithoutAnimation { try? host.presentEntries(animatePush: false) }
        _ = await waitUntil(timeoutMs: 1500) {
          rootModalNav.presentingViewController == nil && host.modals.navigation[2] == nil
        }
        await drainPendingMainTurns()
      } else {
        check(false, "expected modal navigation controller when presenting with navigation.isEmpty")
      }

      // 2. Animated sheet presentation, bounds sync, departing layer retention, and animated dismiss.
      recorder.calls.removeAll()
      let snap = Snapshot()
      snap.all = [100, 10, 20]
      snap.entries = [home]
      host.snapshot = snap
      host.entryByNode = [10: home]
      present("animated modal home")
      _ = await waitUntil(timeoutMs: 1200) { host.navigation[100]?.viewIfLoaded?.window != nil }
      await drainPendingMainTurns()

      snap.entries = [home, sheet]
      host.entryByNode = [10: home, 20: sheet]
      UIView.performWithoutAnimation {
        do {
          try host.presentEntries(animatePush: true)
        } catch {
          check(false, "animated modal presentEntries threw: \(error)")
        }
      }
      if let modalNav = host.modals.navigation[2] {
        let presentCoord = modalNav.transitionCoordinator
        check(
          presentCoord?.isAnimated == true,
          "missing animated modal sheet presentation"
        )
        let settled = await waitUntil(timeoutMs: 2500) {
          modalNav.transitionCoordinator == nil && modalNav.viewIfLoaded?.window != nil
            && !recorder.calls.isEmpty
        }
        await drainPendingMainTurns()
        check(settled, "animated modal sheet presentation failed to settle")
        if let lastBounds = recorder.calls.last {
          let expected = host.entryContent(sheet).size
          check(
            lastBounds.group == 2
              && abs(CGFloat(lastBounds.width) - expected.width) < 0.5
              && abs(CGFloat(lastBounds.height) - expected.height) < 0.5,
            "animated sheet bounds \(lastBounds) must match entryContent \(expected)"
          )
        }

        if let modalVC = host.controllers[2] {
          let childLabel = UILabel(frame: CGRect(x: 12, y: 12, width: 120, height: 24))
          childLabel.text = "Sheet body"
          modalVC.view.addSubview(childLabel)

          snap.entries = [home]
          host.entryByNode = [10: home]
          host.retainDepartingLayers([sheet.visit], replacing: [], with: snap, animated: true)
          if !host.retireNavigationView(childLabel) { childLabel.removeFromSuperview() }
          UIView.performWithoutAnimation {
            do {
              try host.presentEntries(animatePush: true)
            } catch {
              check(false, "animated modal dismiss presentEntries threw: \(error)")
            }
          }
          host.departingLayers.removeAll()

          let dismissCoord = modalNav.transitionCoordinator
          check(
            dismissCoord?.isAnimated == true,
            "missing animated modal sheet dismissal"
          )
          check(
            modalNav.viewControllers.contains(modalVC),
            "modal root controller must stay attached while dismissing"
          )
          check(
            modalVC.view.superview != nil,
            "modal root view must stay present while dismissing"
          )
          check(
            childLabel.superview === modalVC.view,
            "departing modal child view must stay attached while dismissing"
          )
          let dismissed = await waitUntil(timeoutMs: 2500) {
            modalNav.presentingViewController == nil && modalNav.transitionCoordinator == nil
              && modalNav.viewControllers.isEmpty
          }
          await drainPendingMainTurns()
          check(dismissed, "animated modal dismissal failed to settle and clear viewControllers")
          check(
            modalNav.viewControllers.isEmpty,
            "modal viewControllers must be cleared after animated dismissal completes"
          )
          check(
            host.modals.navigation[2] == nil && host.modals.reportedBounds[2] == nil,
            "retiring animated modal must clear modal state and reportedBounds"
          )
        } else {
          check(false, "expected modal root controller for animated dismissal")
        }
      } else {
        check(false, "expected presented modal navigation controller for animated_modal")
      }
    }

    _ = window
    writeReport(failures: failures)
  }
}
