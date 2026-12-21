import UIKit

// Core Animation commits in a before-waiting observer. This observer runs after it.
@discardableResult
func afterFrameCommit(_ action: @escaping () -> Void) -> CFRunLoopObserver? {
  let observer = CFRunLoopObserverCreateWithHandler(
    nil, CFRunLoopActivity.beforeWaiting.rawValue, false, CFIndex.max
  ) { _, _ in action() }
  CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
  return observer
}

#if OBSERVATION
  import os
  // Simulator checks wait for these events; a fixed checkpoint can read the screen before delivery.
  let entryLog = Logger(subsystem: "org.exact.skeleton", category: "entry")
  func logEvent(_ fields: [String: Any]) {
    do {
      let bytes = try JSONSerialization.data(
        withJSONObject: fields, options: [.sortedKeys, .withoutEscapingSlashes])
      entryLog.log("\(String(decoding: bytes, as: UTF8.self), privacy: .public)")
    } catch { entryLog.error("event refused: \(String(describing: error), privacy: .public)") }
  }
#endif
// With a scene manifest, UIKit sends URLs only to the scene delegate.
@main
final class AppDelegate: LaunchAppDelegate, UIApplicationDelegate {
  // Keep UIKit's C entry point visible to tools that launch the stamped host.
  static func main() {
    UIApplicationMain(
      CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(AppDelegate.self))
  }

  private var exactApp: UnsafeMutableRawPointer?
  private var nextSessionId: UInt64 = 0
  private var didConnectWindow = false
  func takeLaunchURL() -> String? {
    guard !didConnectWindow else { return nil }
    didConnectWindow = true
    guard let url = argument("--url"), !url.isEmpty else { return nil }
    return url
  }
  func sharedExactApp() -> UnsafeMutableRawPointer? {
    ensureSharedExactApp(self, &exactApp)
  }
  func allocateSessionId() -> UInt64 {
    nextSessionId &+= 1
    return nextSessionId
  }
  deinit { destroySharedExactApp(self, &exactApp) }
  func application(
    _ application: UIApplication, configurationForConnecting session: UISceneSession,
    options: UIScene.ConnectionOptions
  ) -> UISceneConfiguration {
    let configuration = UISceneConfiguration(name: "Exact", sessionRole: session.role)
    configuration.delegateClass = appSceneDelegate(SceneDelegate.self)
    return configuration
  }
}
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?
  private func activityLocation(_ activity: NSUserActivity) -> String? {
    if let raw = activity.userInfo?["exactUrl"] as? String, !raw.isEmpty { return raw }
    guard let web = activity.webpageURL,
      let parts = URLComponents(url: web, resolvingAgainstBaseURL: true)
    else { return nil }
    var path = parts.percentEncodedPath
    if path.isEmpty { path = "/" }
    if let query = parts.percentEncodedQuery, !query.isEmpty { path += "?\(query)" }
    if let fragment = parts.percentEncodedFragment, !fragment.isEmpty { path += "#\(fragment)" }
    return path
  }
  // A launch by URL carries it here, never to scene(_:openURLContexts:).
  func scene(
    _ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions
  ) {
    let activity = options.userActivities.first
    let url =
      options.urlContexts.first?.url.absoluteString ?? activity.flatMap(activityLocation)
    guard let scene = scene as? UIWindowScene else { return }
    let controller = makeWindowScreen(scene)
    let restorable = supportsWindowRestoration(controller)
    let incoming: String?
    if restorable {
      // Consume the process argument even when this window has its own destination.
      let launchURL = (UIApplication.shared.delegate as? AppDelegate)?.takeLaunchURL()
      incoming = url ?? launchURL
    } else {
      incoming = url ?? argument("--url") ?? "exact3:///"
    }
    let location = sceneLocation(controller, incoming ?? "exact3:///", options.urlContexts.count)
    controller.location = location ?? "exact3:///"
    #if OBSERVATION
      logEvent([
        "event": "entry", "via": "willConnectTo", "url": location == nil ? "" : (url ?? ""),
      ])
    #endif
    let rooted =
      (activity?.userInfo?["rooted"] as? Bool) ?? (activity?.userInfo?["exactUrl"] != nil)
    controller.rootedLaunch = rooted
    controller.isPrimaryScene = !rooted && UIApplication.shared.connectedScenes.count <= 1
    if restorable, incoming == nil || location == nil {
      controller.restorationActivity = session.stateRestorationActivity
      if controller.restorationActivity?.userInfo?["rooted"] as? Bool == true {
        controller.rootedLaunch = true
        controller.isPrimaryScene = false
      } else if incoming == nil, controller.restorationActivity == nil {
        controller.location = freshWindowLocation(controller)
      }
    }
    prepareAppTransport(controller)
    observeWallClock(controller)
    #if FIELD_KEYS
      let window = KeyWindow(windowScene: scene)
    #else
      let window = UIWindow(windowScene: scene)
    #endif
    applyWindowAccent(window)
    #if ACCEPTANCE
      configureAcceptanceWindow(window)
    #endif
    window.rootViewController = controller
    self.window = window
    window.makeKeyAndVisible()
  }
  func stateRestorationActivity(for scene: UIScene) -> NSUserActivity? {
    (window?.rootViewController as? ScreenController)?.sessions.first?
      .exportWindowRestorationActivity()
  }
  func scene(_ scene: UIScene, continue userActivity: NSUserActivity) {
    guard let controller = window?.rootViewController as? ScreenController else { return }
    controller.sessions.forEach { $0.syncWindowAuthFence() }
    if let target = activityLocation(userActivity) {
      let reusedSameURL =
        (userActivity.userInfo?["reuse"] as? Bool) == true
        && controller.sessions.contains { $0.isWindowAtURL(target) }
      if !reusedSameURL { controller.open(target) }
    }
  }
  func sceneWillEnterForeground(_ scene: UIScene) {
    guard let screen = window?.rootViewController as? ScreenController else { return }
    refreshWallClock(screen)
    screen.sessions.forEach { $0.syncWindowAuthFence() }
    observeLaunchForeground(screen)
  }
  func sceneDidDisconnect(_ scene: UIScene) {
    (window?.rootViewController as? ScreenController)?.sessions.forEach { $0.dispose() }
  }
  func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
    guard let url = contexts.first?.url,
      let controller = window?.rootViewController as? ScreenController,
      let location = sceneLocation(controller, url.absoluteString, contexts.count)
    else { return }
    #if OBSERVATION
      logEvent([
        "event": "entry", "via": "openURLContexts", "url": url.absoluteString,
        "connected": window != nil,
      ])
    #endif
    controller.open(location)
  }
  #if DEVELOPMENT
    // The system routes an app's open of its own URL to scene(_:openURLContexts:) without the
    // confirmation it asks of a person for an open from another process; checks qualify the entry so.
    var ownURL = argument("--open-own-url")
    func sceneDidBecomeActive(_ scene: UIScene) {
      guard let text = ownURL else { return }
      ownURL = nil
      guard let url = URL(string: text) else {
        NSLog("Exact refused: --open-own-url %@ is not a URL; pass one such as exact3:///", text)
        return
      }
      // The launch location is handled before the URL leaves the app.
      window?.layoutIfNeeded()
      #if OBSERVATION
        logEvent(["event": "openOwnURL", "url": text])
      #endif
      UIApplication.shared.open(url) { opened in
        #if OBSERVATION
          logEvent(["event": "ownURLOpened", "url": text, "opened": opened])
        #endif
        if !opened {
          NSLog(
            "Exact refused: the system did not open %@; check the URL scheme in Info.plist", text)
        }
      }
    }
  #endif
}
func argument(_ name: String) -> String? {
  guard let index = CommandLine.arguments.firstIndex(of: name),
    index + 1 < CommandLine.arguments.count
  else { return nil }
  return CommandLine.arguments[index + 1]
}
/// A reported docked rectangle can be smaller than the bottom safe area.
/// Only the unobserved guide needs its resting safe-area band filtered out.
@MainActor
func dockedKeyboardFrame(in host: UIView) -> CGRect? {
  guard #available(iOS 15.0, *) else { return nil }
  if let observed = observedKeyboardOverlap(host) {
    return observed.isEmpty ? nil : observed
  }
  let kb = host.keyboardLayoutGuide.layoutFrame
  let safeBottom = max(0, host.safeAreaInsets.bottom)
  // During rotation UIKit can move the resting portrait guide to the new
  // bottom before updating its size. Only a docked guide occludes the window.
  let safe = host.safeAreaLayoutGuide.layoutFrame
  let safeMaxY = safe.maxY
  guard !safe.isEmpty, kb.height.isFinite, kb.minY.isFinite, safeMaxY.isFinite,
    kb.minX.isFinite, kb.maxX.isFinite, kb.minX <= safe.minX + 1, kb.maxX >= safe.maxX - 1,
    kb.maxY >= host.bounds.maxY - 1,
    kb.height > safeBottom + 0.5, kb.minY < safeMaxY - 0.5
  else { return nil }
  return kb
}

@MainActor
func openKeyboardMinY(in host: UIView) -> CGFloat? {
  dockedKeyboardFrame(in: host)?.minY
}

@MainActor private func observeWallClock(_: some UIViewController) {}
@MainActor private func refreshWallClock(_: some UIViewController) {}

@MainActor private func makeWindowScreen<T: UIScene>(_: T) -> ScreenController {
  ScreenController()
}

class ScreenController: LaunchScreen {
  var location = "exact3:///"
  var isPrimaryScene = true
  var rootedLaunch = false
  var restorationActivity: NSUserActivity?
  var sessions: [SessionView] = []
  // The first session can paint before its sibling has been added.
  var soleSession: SessionView? { count == 1 && sessions.count == 1 ? sessions.first : nil }
  #if RESIDENT
    var listener: ResidentListener?
  #endif
  #if ACCEPTANCE
    var acceptanceChecks: [AnyObject] = []
    private var appearedForAcceptance = false
    override func viewDidAppear(_ animated: Bool) {
      super.viewDidAppear(animated)
      guard !appearedForAcceptance else { return }
      appearedForAcceptance = true
      runAcceptanceAfterAppear()
    }
  #endif
  private var count = 1
  #if OBSERVATION
    var firstSlot = 0
    var observer: FrameObserver?
  #endif
  override func loadView() {
    view = UIView()
    view.backgroundColor = .systemBackground
  }
  private func keyboardAdjustedArea(_ base: CGRect) -> CGRect {
    let kbMinY = openKeyboardMinY(in: view)
    recordKeyboardLayout(self, base, kbMinY)
    if let kbMinY, kbMinY < base.maxY, kbMinY > base.minY {
      return CGRect(x: base.minX, y: base.minY, width: base.width, height: kbMinY - base.minY)
    }
    return base
  }
  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    prepareKeyboardHost(self)
    let area = keyboardAdjustedArea(view.safeAreaLayoutGuide.layoutFrame)
    guard area.width > 0 && area.height > 0 else { return }
    // Every later layout carries the platform's size, safe area and text size to the sessions.
    guard sessions.isEmpty else {
      #if VIEWPORT
        for session in sessions {
          let size = session.bounds.size
          fitViewport(session, cover: session.viewportCover)
          if session.bounds.size != size { flushWindowOwner(session) }
        }
        return
      #else
        return resized(
          sessions.enumerated().map { idx, s in s.resize(slot(idx, of: area)) }.contains(true))
      #endif
    }
    count = CommandLine.arguments.contains("--two") ? 2 : 1
    let appDelegate = UIApplication.shared.delegate as? AppDelegate
    let sharedApp = appDelegate?.sharedExactApp()
    for i in 0..<count {
      let sessionId = appDelegate?.allocateSessionId() ?? UInt64(i + 1)
      let session = SessionView(
        frame: slot(i, of: area), identity: sessionId, openAtCreation: false,
        exactApp: sharedApp, isPrimary: isPrimaryScene && i == 0, rooted: rootedLaunch)
      sessions.append(session)
      #if ACCEPTANCE
        session.prepareAcceptanceTraitsOnMount()
      #endif
      view.addSubview(session)
      installAppTransport(self, session)
      installIbexCarrier(self, session)
      #if !RESIDENT
        session.open(location, launching: true)
        if i == 0, let activity = restorationActivity {
          restorationActivity = nil
          _ = session.restoreWindowActivity(activity)
        }
      #endif
    }
    #if RESIDENT
      if let first = sessions.first, first.session != nil, let path = argument("--host-socket") {
        do { listener = try ResidentListener(first, path) } catch {
          first.refuse(String(describing: error))
        }
      } else if let first = sessions.first {
        first.openInteractive(location)
      }
    #endif
    #if ACCEPTANCE
      attachScreenAcceptanceSuites(in: area)
    #endif
    handled(location)
    #if NOTES && DEVELOPMENT && !RESIDENT
      if CommandLine.arguments.contains("--notes-suite"), let first = sessions.first {
        notes = NotesDrive(first)
        notes?.start()
      }
    #endif
  }
  #if NOTES && DEVELOPMENT && !RESIDENT
    var notes: NotesDrive?
  #endif
  // Re-fit sessions when safe-area insets settle or change (e.g. Dynamic Island / home indicator).
  override func viewSafeAreaInsetsDidChange() {
    super.viewSafeAreaInsetsDidChange()
    view.setNeedsLayout()
  }
  // A text size change asks for a layout, which resizes the sessions.
  override func traitCollectionDidChange(_ previous: UITraitCollection?) {
    super.traitCollectionDidChange(previous)
    if previous?.preferredContentSizeCategory != traitCollection.preferredContentSizeCategory {
      view.setNeedsLayout()
    }
  }
  #if VIEWPORT
    // Document regions read this controller's layout margins.
    override func viewLayoutMarginsDidChange() {
      super.viewLayoutMarginsDidChange()
      view.setNeedsLayout()
    }
    override func viewWillTransition(
      to size: CGSize, with coordinator: UIViewControllerTransitionCoordinator
    ) {
      super.viewWillTransition(to: size, with: coordinator)
      guard view.bounds.size != size else { return }
      guard
        rotatesViewport(from: view.bounds.size, to: size, transform: coordinator.targetTransform)
      else {
        coordinator.animate(alongsideTransition: { [weak self] _ in
          self?.sessions.forEach { flushWindowResize($0) }
        })
        return
      }
      for session in sessions where usesOwnerViewport(session) {
        let prior = session.bounds.size
        session.rotatingFrom = prior
        coordinator.animate(alongsideTransition: nil) { [weak session] _ in
          if session?.rotatingFrom == prior { session?.rotatingFrom = nil }
        }
      }
    }

    func fitViewport(_ session: SessionView, cover: Bool) {
      let raw =
        cover || usesOwnerViewport(session) ? view.bounds : view.safeAreaLayoutGuide.layoutFrame
      let area = keepsViewportHeight(session) ? raw : keyboardAdjustedArea(raw)
      let idx = sessions.firstIndex(where: { $0 === session }) ?? 0
      _ = session.resize(slot(idx, of: area))
    }
  #endif
  private func slot(_ index: Int, of area: CGRect) -> CGRect {
    #if OBSERVATION
      let index = firstSlot + index
    #endif
    let h = area.height / CGFloat(count)
    return CGRect(x: area.minX, y: area.minY + h * CGFloat(index), width: area.width, height: h)
  }
  func open(_ location: String) {
    sessions.forEach { $0.open(location) }
    handled(location)
  }
  private func resized(_ changed: Bool) {
    #if OBSERVATION
      guard changed else { return }
      logEvent([
        "event": "resized", "contentSize": traitCollection.preferredContentSizeCategory.rawValue,
        "sessions": sessions.map { $0.observation() },
      ])
    #endif
  }
  private func handled(_ location: String) {
    #if OBSERVATION
      logEvent([
        "event": "handled", "location": location, "main": Thread.isMainThread,
        "sessions": sessions.map { s -> [String: Any] in
          let o = s.observation()
          let nodes = o["nodes"] as? [[String: Any]] ?? []
          return [
            "session": o["session"] ?? 0, "revision": o["revision"] ?? 0,
            "label": nodes.first?["text"] ?? "", "refusal": o["refusal"] ?? "",
          ]
        },
      ])
      #if NOTES && DEVELOPMENT && !RESIDENT
        if CommandLine.arguments.contains("--notes-suite") { return }
      #endif
      if argument("--tree") != nil {
        if argument("--navigation-walk") != nil && observer != nil { return }
        observer = FrameObserver(controller: self)
        observer?.start()
      }
      armLaunchMark()
    #endif
  }
}
#if !REFERENCE
  extension SessionView {
    @inline(__always)
    func rootAccessibility(_ content: () -> [Any]) -> [Any] {
      #if ALERTS
        if dialogues.coversAccessibility(of: dialogues.hostController()) { return [] }
      #endif
      guard let elements = rootAccessibilityCore(content) else { return [] }
      return appendTabBarAccessibility(self, elements)
    }
    @inline(__always)
    private func rootAccessibilityCore(_ content: () -> [Any]) -> [Any]? {
      #if NAVIGATION
        // A sheet can leave its presenter interactive. Use the mounted visit's
        // published state, including any blocking sheet below an undimmed one.
        lazy var entries = self.snapshot?.entries
        var sheets = [UIView]()
        for (group, nav) in modals.navigation where !nav.isBeingDismissed {
          guard nav.presentingViewController?.presentedViewController === nav else { continue }
          guard let root = nav.viewControllers.first, let sheet = nav.viewIfLoaded,
            entries?.first(where: {
              $0.modal_group == group && controllers[$0.visit] === root
            })?.presenterLive == true
          else { return nil }
          sheets.append(sheet)
        }
        // UIKit asks each sheet for its own controls and viewless elements.
        func page() -> [Any] {
          if sheets.isEmpty { return content() }
          return content().filter { element in
            let container = (element as? UIAccessibilityElement)?.accessibilityContainer
            guard let view = element as? UIView ?? container as? UIView else { return true }
            return !sheets.contains { view.isDescendant(of: $0) }
          }
        }
        if !navigation.isEmpty, let snapshot {
          let controllers =
            mountOrder(snapshot.all).compactMap { navigation[$0] } + splitColumnNavs()
          // UIKit can place controls next to the page, including on the
          // enclosing split. The session publishes the page itself.
          var bars: [Any] = []
          var visitedSplitParents = Set<ObjectIdentifier>()
          func visible(_ view: UIView) -> Bool {
            !view.isHidden && !view.accessibilityElementsHidden && view.alpha > 0.01
          }
          func mounted(_ view: UIView) -> Bool {
            sequence(first: view, next: \.superview).first { $0 === self || !visible($0) } === self
          }
          for controller in controllers {
            guard let root = controller.viewIfLoaded, mounted(root) else { continue }
            guard let page = controller.topViewController?.viewIfLoaded,
              page.isDescendant(of: root)
            else {
              if visible(controller.navigationBar) { bars.append(controller.navigationBar) }
              continue
            }
            let editor = floatingSearchEditor(controller)
            for child in root.subviews where visible(child) {
              if page.isDescendant(of: child) {
                if let editor, editor.isDescendant(of: child) { bars.append(editor) }
              } else {
                bars.append(child)
              }
            }
            // A split can own the detail's buttons. Follow its column up to
            // the split root, leaving sibling columns to their own publishers.
            guard let split = controller.parent as? UISplitViewController,
              let container = split.viewIfLoaded, root.isDescendant(of: container)
            else { continue }
            let columns = split.children.compactMap(\.viewIfLoaded)
            var branch = root
            while branch !== container, let parent = branch.superview {
              // Beyond a shared parent both columns reach the same controls.
              guard visitedSplitParents.insert(ObjectIdentifier(parent)).inserted else { break }
              for sibling in parent.subviews where sibling !== branch && visible(sibling) {
                if !columns.contains(where: { $0.isDescendant(of: sibling) }) {
                  bars.append(sibling)
                }
              }
              branch = parent
            }
          }
          return bars + page()
        }
        return page()
      #else
        return content()
      #endif
    }
    #if !ACCESSIBILITY
      @inline(__always)
      func baseAccessibility(_ root: UInt32?, forAutomation: Bool) -> [Any] {
        guard let snapshot else { return [] }
        // Viewless identifiers must not intercept their controls in the flat list either.
        var markers = [UIAccessibilityElement]()
        let content = snapshot.order.compactMap { id -> Any? in
          if let root {
            var at = Int64(id)
            while at >= 0 && at != Int64(root) { at = snapshot.parent(at) }
            if at < 0 { return nil }
          }
          if spokenByParagraph(self, id, forAutomation) { return nil }
          let role = snapshot.role(id)
          // The button already speaks its caption, even through layout-only wrappers.
          if hasButtonCaptions(snapshot) && !forAutomation && (role == .text || role == .heading) {
            var parent = snapshot.parent(id)
            while let ancestor = UInt32(exactly: parent) {
              if snapshot.role(ancestor) == .button { return nil }
              parent = snapshot.parent(ancestor)
            }
          }
          if role == .none {
            if let view = views[id], isNativeViewHook(self, view) || isSystemPicker(self, view) {
              return view
            }
            let entry = identifiedContainer(id, forAutomation: forAutomation, children: { [] })?
              .first
            if let marker = entry as? UIAccessibilityElement {
              markers.append(marker)
              return nil
            }
            return entry
          }
          if let view = views[id] { return view }
          guard let node = snapshot.node(id), let (parent, frame) = placement(id) else {
            return nil
          }
          #if NOTES && DEVELOPMENT && !RESIDENT
            let element = ComparedAccessibilityElement(id, parent: parent)
          #else
            let element = rowAccessElement(self, node, parent)
          #endif
          element.isAccessibilityElement = role != .list && role != .listitem
          element.accessibilityIdentifier = testIdentifier(id) ?? String(id)
          element.accessibilityLabel = snapshot.name(id)
          element.accessibilityTraits = role.traits(for: node.kind)
          element.accessibilityFrameInContainerSpace =
            frame.origin.x.isFinite && frame.origin.y.isFinite && frame.size.width.isFinite
              && frame.size.height.isFinite ? frame : .zero
          return element
        }
        if !markers.isEmpty { return content + markers }
        return content
      }
    #endif
  }
#endif
#if NAVIGATION || ALERTS
  extension UIViewController {
    var inPresentedSheet: Bool {
      // UIKit can supply sheet configuration before anything is presented.
      guard let nav = navigationController else { return false }
      return nav.presentingViewController?.presentedViewController === nav
        && nav.presentationController is UISheetPresentationController
    }
  }

  final class SceneContent: SceneContentBase {
    weak var host: SessionView? {
      didSet {
        if let host { bindLinkDestination(host, self) }
      }
    }
    #if COLOUR_SCOPES
      // An adopted route or presented sheet can inherit its controller's style after host layout.
      override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        if previous?.userInterfaceStyle != traitCollection.userInterfaceStyle {
          host?.scheduleAppearanceRefresh()
        }
      }
    #endif
    #if APPEARANCE
      override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        sceneHit(self, point, event)
      }
    #endif
    #if NAVIGATION
      override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window == nil, let host,
          let nav = (next as? UIViewController)?.navigationController,
          let group = host.modals.group(of: nav),
          let root = host.snapshot?.entries.first(where: { $0.modal_group == group }),
          root.presentation == ScenePresentation.sheet.rawValue,
          let generation = host.snapshot?.node(root.node)?.generation
        else { return }

        // UIKit can detach a sheet without reporting dismissal. A covered sheet also
        // leaves the window, but keeps its presenter after the transition.
        let owner = host.modals.dismissalOwners[group] ?? (root.visit, root.node, generation)
        DispatchQueue.main.async { [weak host, weak nav] in
          guard let host, let nav, host.modals.navigation[group] === nav,
            nav.presentingViewController == nil, nav.viewIfLoaded?.window == nil
          else { return }
          host.finishSheetDismissal(group, owner)
        }
      }

      override func layoutSubviews() {
        super.layoutSubviews()
        if let host { sceneContentDidLayoutHook(host, self) }
      }
      override func layoutMarginsDidChange() {
        super.layoutMarginsDidChange()
        if let host { sceneContentDidLayoutHook(host, self) }
      }
      override func safeAreaInsetsDidChange() {
        super.safeAreaInsetsDidChange()
        if let host { sceneContentDidLayoutHook(host, self) }
      }
    #endif
    private func exposedElements(_ read: (SessionView) -> [Any]) -> [Any]? {
      #if ALERTS
        if host?.dialogues.coversAccessibility(of: next as? UIViewController) == true { return [] }
      #endif
      return host.map(read)
    }
    override var accessibilityElements: [Any]? {
      get { exposedElements { $0.accessibleContent(UInt32(tag)) } }
      set { super.accessibilityElements = newValue }
    }
    #if TEST_IDENTIFIERS
      @available(iOS 17.0, *)
      override var automationElements: [Any]? {
        get {
          exposedElements {
            containerAutomationList(self, $0.accessibleContent(UInt32(tag), forAutomation: true))
          }
        }
        set { super.automationElements = newValue }
      }
    #endif
  }
#endif

@inline(__always)
private func appSceneDelegate<T: UIResponder>(_ ordinary: T.Type) -> AnyClass { ordinary }
private func ensureSharedExactApp(_: some UIResponder, _ slot: inout UnsafeMutableRawPointer?)
  -> UnsafeMutableRawPointer?
{ nil }
private func destroySharedExactApp(_: some UIResponder, _ slot: inout UnsafeMutableRawPointer?) {}
private func floatingSearchEditor(_: some UIViewController) -> UIView? { nil }
private func appendTabBarAccessibility(_: some UIView, _ base: [Any]) -> [Any] { base }
@MainActor
private func rowAccessElement<T: UIView, N>(_: T, _: N, _ parent: UIView) -> UIAccessibilityElement
{
  UIAccessibilityElement(accessibilityContainer: parent)
}
private func applyWindowAccent(_: some UIView) {}
private func sceneContentDidLayoutHook(_: some UIView, _: UIView) {}
private func keepsViewportHeight(_: some UIView) -> Bool { false }
private func installIbexCarrier<S: UIViewController, V: UIView>(_: S, _: V) {}
private func flushWindowResize(_: some UIView) {}
private func flushWindowOwner(_: some UIView) {}
private func usesOwnerViewport(_: some UIView) -> Bool { false }
private func prepareKeyboardHost<S: UIViewController>(_: S) {}
private func recordKeyboardLayout<S: UIViewController>(_: S, _: CGRect, _: CGFloat?) {}
private func observedKeyboardOverlap<V: UIView>(_: V) -> CGRect? { nil }

private func hasButtonCaptions<T>(_: T) -> Bool { false }
private func isNativeViewHook(_: some UIView, _: UIView) -> Bool { false }
private func spokenByParagraph(_: some UIView, _: UInt32, _: Bool) -> Bool { false }

@inline(__always) private func sceneLocation<T: UIViewController>(
  _ controller: T, _ raw: String, _ entries: @autoclosure () -> Int
) -> String? { raw }
private func isSystemPicker(_: some UIView, _: UIView) -> Bool { false }
private func supportsWindowRestoration(_: some UIViewController) -> Bool { false }

@inline(__always) private func freshWindowLocation<T: UIViewController>(_: T) -> String {
  "exact3:///"
}
