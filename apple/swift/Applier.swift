import CoreText
import UIKit

@inline(never)
func loadBundledPlan() throws -> Data {
  guard let url = Bundle.main.url(forResource: "hello", withExtension: "plan") else {
    throw NSError(domain: "embed a compiled plan; rebuild the bundle", code: 1)
  }
  return try Data(contentsOf: url, options: .mappedIfSafe)
}
func clampBaseline(_ baseline: CGFloat, height: Float) -> Float {
  let b = Float(baseline)
  guard b.isFinite, height.isFinite, height > 0 else { return 0 }
  return min(max(0, b), height)
}
@inline(__always)
func measureSingleLineCoreText(
  _ raw: UnsafeBufferPointer<UInt8>, _ font: UIFont, _ width: Float
) -> ExactSceneMetrics? {
  guard !raw.isEmpty, width > 0, !raw.contains(where: { $0 < 0x20 })
  else { return nil }
  let line = CTLineCreateWithAttributedString(
    NSAttributedString(string: String(decoding: raw, as: UTF8.self), attributes: [.font: font]))
  let w = ceil(CTLineGetTypographicBounds(line, nil, nil, nil))
  guard w + 1 <= CGFloat(width) else { return nil }
  let scale = max(1, UITraitCollection.current.displayScale)
  let h = Float(ceil(font.lineHeight * scale) / scale)
  return ExactSceneMetrics(
    width: Float(w), height: h, baseline: clampBaseline(font.ascender, height: h))
}
func measureText(
  _ bytes: UnsafePointer<UInt8>?, _ count: Int, _ size: Float, _ width: Float,
  _ output: UnsafeMutablePointer<ExactSceneMetrics>?
) {
  guard let bytes, let output else { return }
  let raw = UnsafeBufferPointer(start: bytes, count: count)
  // Account apps use this callback even when TextStyle supplies the displayed body face.
  let (font, breaks) = bodyTextStyle(SessionView.self, size)
  if let fast = measureSingleLineCoreText(raw, font, width) {
    output.pointee = fast
    return
  }
  let label = UILabel()
  if let breaks { label.lineBreakStrategy = breaks }
  (label.font, label.numberOfLines, label.text) = (font, 0, String(decoding: raw, as: UTF8.self))
  let m = label.sizeThatFits(CGSize(width: CGFloat(width), height: .greatestFiniteMagnitude))
  let h = Float(m.height)
  output.pointee = ExactSceneMetrics(
    width: Float(ceil(m.width)), height: h, baseline: clampBaseline(font.ascender, height: h))
}
#if NAVIGATION || ALERTS
  /// How long a presentation or dismissal blocked by a transition with no coordinator waits before
  /// it is tried again, so the wait does not spin the main queue.
  let modalRetryDelay: TimeInterval = 0.05
  /// Maximum deferred retry attempts before forcing dismissal cleanup.
  let modalRetryLimit = 40
  @MainActor func withAnimationsEnabled(_ enabled: Bool = true, _ body: () -> Void) {
    guard enabled else { return body() }
    let prior = UIView.areAnimationsEnabled
    UIView.setAnimationsEnabled(true)
    defer { UIView.setAnimationsEnabled(prior) }
    body()
  }
  @MainActor func shouldAnimateTransition(
    _ requested: Bool, in view: UIView?, wholeOrInitial: Bool = false
  ) -> Bool {
    requested && !wholeOrInitial && !UIAccessibility.isReduceMotionEnabled
      && view?.window != nil && view?.isHidden == false
  }
  @MainActor func waitForTransitionRetry(
    coordinator: UIViewControllerTransitionCoordinator?,
    attemptsLeft: Int,
    operation: @autoclosure () -> String,
    onExhausted: @MainActor () -> Void,
    retry: @escaping @MainActor () -> Void
  ) {
    guard attemptsLeft > 0 else {
      #if DEVELOPMENT
        NSLog(
          "Exact refused: %@ did not settle after %ld retries; inspect stuck presentation",
          operation(), modalRetryLimit)
      #endif
      onExhausted()
      return
    }
    retryAfterTransition(coordinator, retry)
  }

  @MainActor func retryPresentation(
    _ controller: UIViewController, from owner: UIViewController,
    retry: @escaping @MainActor () -> Void
  ) {
    let chain = Array(sequence(first: owner, next: \.presentedViewController))
    let coordinator =
      chain.lazy.compactMap(\.transitionCoordinator).first
      ?? controller.transitionCoordinator
    if coordinator != nil || controller.isBeingPresented || controller.isBeingDismissed
      || chain.contains(where: { $0.isBeingPresented || $0.isBeingDismissed })
    {
      retryAfterTransition(coordinator, retry)
    }
  }

  @MainActor private func retryAfterTransition(
    _ coordinator: UIViewControllerTransitionCoordinator?,
    _ retry: @escaping @MainActor () -> Void
  ) {
    if coordinator?.animate(
      alongsideTransition: nil, completion: { _ in DispatchQueue.main.async { retry() } })
      != true
    {
      DispatchQueue.main.asyncAfter(deadline: .now() + modalRetryDelay) { retry() }
    }
  }

  /// Each full-screen child must restore its presenter before the sheet can disappear.
  @MainActor func dismissCovers(_ chain: [UIViewController], animated: Bool) -> UIViewController? {
    for vc in chain.dropFirst().reversed() where vc.modalPresentationStyle == .fullScreen {
      withAnimationsEnabled(animated) { vc.presentingViewController?.dismiss(animated: animated) }
      if vc.presentingViewController != nil { return vc }
    }
    return nil
  }

  @MainActor func dismissDetached(_ active: [UIViewController]) {
    func dismiss(_ vc: UIViewController, _ left: Int) {
      let nav = vc as? UINavigationController
      func clear() { nav?.setViewControllers([], animated: false) }
      guard let presenter = vc.presentingViewController else { return clear() }
      let chain = Array(sequence(first: vc, next: \.presentedViewController))
      if !presenter.isBeingPresented,
        !chain.contains(where: { $0.isBeingPresented || $0.isBeingDismissed }),
        dismissCovers(chain, animated: false) == nil
      {
        presenter.dismiss(animated: false, completion: clear)
        if vc.presentingViewController == nil { return clear() }
        if vc.isBeingDismissed { return }
      }
      waitForTransitionRetry(
        coordinator: chain.lazy.compactMap(\.transitionCoordinator).first
          ?? presenter.transitionCoordinator,
        attemptsLeft: left,
        operation: nav == nil ? "disposed dialog dismissal" : "disposed modal dismissal",
        onExhausted: {
          clear()
          vc.presentingViewController?.dismiss(animated: false)
        },
        retry: { [weak vc] in
          if let vc { dismiss(vc, left - 1) }
        })
    }
    func depth(_ vc: UIViewController) -> Int {
      sequence(first: vc, next: \.presentingViewController).reduce(0) { n, _ in n + 1 }
    }
    var seen = Set<ObjectIdentifier>()
    for vc in active.sorted(by: { depth($0) > depth($1) })
    where seen.insert(ObjectIdentifier(vc)).inserted {
      dismiss(vc, modalRetryLimit)
    }
  }
#endif
final class SessionView: UIView {
  let identity: UInt64
  var session: UnsafeMutableRawPointer?
  var snapshot: Snapshot? = Snapshot()
  var views: [UInt32: UIView] = [:]
  let radioGroups = RadioGroups()
  #if TEST_IDENTIFIERS
    var testIdentifiers = TestIdentifiers()
  #endif
  #if APPEARANCE
    var layers: [UInt32: CALayer] = [:]
    let groupedLines = GroupedLines()
    var paintCache: [ObjectIdentifier: LayerPaint] = [:]

    func refreshAppearance() {
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      defer { CATransaction.commit() }
      refreshStyles()
      updateViewportGround()
    }

    func updateViewportGround() {
      guard let host = superview, let screen = host.next as? ScreenController,
        screen.soleSession === self, host.layer.backgroundColor?.alpha == 1
      else { return }
      var root = mountedRoots.first
      #if VIEWPORT
        if viewportCover { root = nil }
      #endif
      var ground = UIColor.systemBackground
      if let root, let paint = layers[root] ?? views[root]?.layer,
        paint.superlayer === layer, !paint.isHidden, paint.opacity == 1,
        paint.mask == nil, paint.cornerRadius == 0, paint.frame.contains(bounds),
        let fill = paint.backgroundColor, fill.alpha == 1,
        snapshot?.row(root, .paint) as ExactScenePaint? != nil
      {
        if host.layer.backgroundColor == fill { return }
        ground = UIColor(cgColor: fill)
      }
      if host.backgroundColor != ground { host.backgroundColor = ground }
    }
    var objectIDs: Set<UInt32> { Set(views.keys).union(layers.keys) }
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
      sceneHit(self, point, event)
    }
    func scrollContainsFocusable(_ scrollId: UInt32, _ snapshot: Snapshot) -> Bool {
      var stack = snapshot.children(scrollId)
      while let id = stack.popLast() {
        if let v = views[id],
          v is UITextField || v is UITextView || v is UIButton || v.canBecomeFocused
        {
          return true
        }
        stack.append(contentsOf: snapshot.children(id))
      }
      return false
    }
  #else
    var objectIDs: Set<UInt32> { Set(views.keys) }
  #endif
  #if COLOUR_SCOPES
    var installedColourScopes = Set<UInt32>()
    private var needsAppearanceRefresh = false
    func scheduleAppearanceRefresh() {
      needsAppearanceRefresh = true
      scheduleHatchAppearanceRefresh(self)
      setNeedsLayout()
    }
  #endif
  var failure: UILabel?
  var orderIndex: [ObjectIdentifier: [ObjectIdentifier: Int]]?
  var orderKeeps: [ObjectIdentifier: Set<ObjectIdentifier>] = [:]
  #if CANVAS
    let canvasBudget = CanvasBackingBudget()
  #endif
  #if CANVAS_DEVELOPMENT
    var canvasVisits = 0, canvasRootVisits = 0, canvasViewUpdates = 0,
      canvasWork = CanvasView.Work()
  #endif
  #if NAVIGATION
    weak var pendingPushOwner: UIViewController?
    var navigation: [UInt32: UINavigationController] = [:],
      controllers: [UInt64: UIViewController] = [:]
    let modals = ModalChain()
    var routeDetents: [UInt32: [UISheetPresentationController.Detent]] = [:]
    var windowHost: AnyObject?
    var splitHost: AnyObject?
    var installing = false
    var pendingPops: [UInt32: UIViewController] = [:],
      pendingModalPops: Set<UInt32> = [], pendingBarHidden: [UInt32: Bool] = [:],
      pendingModalBarHidden: [UInt32: Bool] = [:],
      postedPops: [ObjectIdentifier: ObjectIdentifier] = [:],
      interactiveReconcileOutlets: [UInt32: ObjectIdentifier] = [:],
      interactiveReconcileModals: [UInt32: ObjectIdentifier] = [:],
      interactiveDivergedNavs: [ObjectIdentifier: ObjectIdentifier] = [:],
      interactiveChromeCoords: [ObjectIdentifier: ObjectIdentifier] = [:]
    #if ROUTED_PAINT
      var navigationAncestors: [UInt32: Set<UInt32>] = [:]
    #endif
  #endif
  var acknowledgement: CFRunLoopObserver?
  #if DIALOG_COMMANDS
    var heldDialogPresses: [() -> Void] = []
  #endif
  #if RESIDENT && (DIALOG_COMMANDS || BACK_GUARDS)
    var dialogFeatures = 0
    var usesDialogCommands: Bool { (dialogFeatures & 1) != 0 }
    var usesBackGuards: Bool { (dialogFeatures & 2) != 0 }
    var usesNativeDialogInvokers: Bool { (dialogFeatures & 4) != 0 }
    let dialogWitness = argument("--dialog-command-witness")
  #endif
  #if AUTHORED_INERT && RESIDENT && !CANVAS
    var authoredInert: Bool?
  #endif
  #if FIELD
    let textAreaSelections = TextAreaSelections()
    var applyingFieldRevision = false
    var fieldValues: [UInt32: String] = [:], dirtyFields: [UInt32: String?] = [:]
    #if DEVELOPMENT
      var privateFieldCaptures: Set<UInt32> = []
    #endif
    #if FIELD_CHANGE && (CAPTURED_SHOWN || CANVAS_FIELD_EVENTS)
      var changeDrafts: [UInt32: FieldChangeDraft] = [:]
    #endif
    var composingFields: [UInt32: FieldComposition] = [:], postedRuns = 0
  #else
    @inline(__always) var applyingFieldRevision: Bool { false }
  #endif
  #if FIELD_KEYS
    var heldKeys: [UIKeyboardHIDUsage: UInt32] = [:]
  #endif
  #if REPORTS
    let reports = ScrollReports()
  #endif
  #if CLOCK
    let wake = Wake()
  #endif
  #if TRANSPORT
    var transport: TransportOwner?
  #endif
  #if ACCEPTANCE
    var acceptanceSuites: [AnyObject] = []
    func acceptanceSuite<T: AnyObject>(_: T.Type) -> T? { acceptanceSuites.first { $0 is T } as? T }
  #endif
  var viewport = CGSize.zero, font = Float(UIFont.preferredFont(forTextStyle: .body).pointSize)
  var bodyFont: UIFont?, typographyCache: AnyObject?, recyclePool: AnyObject?,
    inkCache: [UInt64: UIColor] = [:]
  var mountedRoots: [UInt32] = [], entryByNode: [UInt32: ExactSceneEntry] = [:],
    paintOrderNodes = Set<UInt32>()
  var accessCustom = Set<UInt32>(), containerAccess = Set<ObjectIdentifier>()
  #if NAVIGATION || ALERTS
    var departingLayers = Set<CALayer>()
    func clearDepartingLayers() {
      if !departingLayers.isEmpty { departingLayers.removeAll() }
    }
    func retireNavigationView(_ view: UIView) -> Bool {
      let departing = keepsDepartingAttachment(view.layer)
      #if IMAGES
        (view as? SceneImageView)?.retireImage(keepingDisplay: departing)
      #endif
      return departing
    }

    // Called once for each attachment removed from the session's dictionaries.
    func keepsDepartingAttachment(_ layer: CALayer) -> Bool {
      #if DEVELOPMENT
        if !departingLayers.isEmpty { worked("back-pop-removed-attachment", 0) }
      #endif
      return leavesWithPop(layer)
    }

    // UIKit releases the outgoing hierarchy after the pop or dismissal.
    private func leavesWithPop(_ layer: CALayer) -> Bool {
      guard !departingLayers.isEmpty else { return false }
      #if DEVELOPMENT
        let started = CACurrentMediaTime()
        worked("back-pop-attachment", 0)
        defer {
          worked(
            "back-pop-retire-ns",
            UInt32(clamping: Int((CACurrentMediaTime() - started) * 1_000_000_000)))
        }
      #endif
      func containsDeparture() -> Bool {
        sequence(first: layer, next: \.superlayer).contains { ancestor in
          #if DEVELOPMENT
            worked("back-pop-layer-read", 0)
          #endif
          return departingLayers.contains(ancestor)
        }
      }
      return containsDeparture()
    }
  #else
    @inline(__always) func clearDepartingLayers() {}
    @inline(__always) func keepsDepartingAttachment(_ layer: CALayer) -> Bool { false }
  #endif
  #if VIEWPORT
    var acknowledgeViewport: ((CFRunLoopObserver?, CFRunLoopActivity) -> Void)?
    var rotatingFrom: CGSize?
    var viewportInsets = UIEdgeInsets.zero, viewportUpdatePending = false

    func applyViewportFit(cover: Bool, revision: Revision) {
      // Changing fit can leave UIKit’s bounds and safe area unchanged.
      if revision.header.whole != 0 || !revision.viewports.isEmpty
        || revision.removals.contains(where: { $0.table == SceneTable.viewportfit.rawValue })
      {
        fitViewport(cover: cover)
        refreshMountedOwners(self)
      }
    }

    // https://developer.apple.com/documentation/uikit/uiview/safeareainsetsdidchange()
    override func safeAreaInsetsDidChange() {
      super.safeAreaInsetsDidChange()
      scheduleViewportUpdate()
    }
  #endif
  #if SCROLL && VIEWPORT
    var scrollInsets = ViewportScrollInsets()
  #endif
  #if DEVELOPMENT
    static func installDevelopmentSites(_ raw: UnsafeMutableRawPointer) throws {
      guard let table = Bundle.main.url(forResource: "hello", withExtension: "sites") else {
        throw NSError(domain: "embed the development site table; rebuild the bundle", code: 1)
      }
      let sites = try Data(contentsOf: table)
      let accepted = sites.withUnsafeBytes {
        exact_session_development_sites(raw, $0.bindMemory(to: UInt8.self).baseAddress, $0.count)
      }
      if !accepted {
        throw NSError(domain: stringBytes { exact_session_error(raw, $0) }, code: 1)
      }
    }

    var workHistory: [[String: Any]] = [], workFailures: [String] = [], refusedChanges = 0
    var pressSink: ((ExactSceneTarget) -> Void)?, textSink: ((ExactSceneTarget) -> Void)?
    var backSink: ((UInt32) -> Void)?, revisionWork: [String: [UInt32]] = [:]
    #if COLOUR_SCOPES
      var scopeTraversals: [Int] = []
    #endif
    var operationWork: [String: Int] = [:], navigationTrace: [[String: Any]] = []
    func countCompletionVerdictReads(_ count: Int) {
      operationWork["field-verdict-reads", default: 0] += count
    }
    var afterPresentation: (() -> Void)?
    var presentationIsSettled: Bool {
      #if RESIDENT && CANVAS && IMAGES
        acknowledgement == nil && nextOpenFrame == nil
      #else
        acknowledgement == nil
      #endif
    }
  #endif
  #if RESIDENT
    var hostStarted = false, nextOpenFrame: OpenPresentation?, hostWitness = HostWitness()
  #endif
  #if VECTORS
    var vectorCatalogue: VectorCatalogue?
  #endif
  func symbolImage(_ key: String, points: CGFloat = 17) -> UIImage? {
    #if VECTORS && IMAGES
      if let image = vectorCatalogue?.templateImage(
        key, points: points, scale: max(1, traitCollection.displayScale))
      {
        return image
      }
    #endif
    return key.isEmpty ? nil : UIImage(systemName: key, compatibleWith: traitCollection)
  }
  #if IMAGES
    let imageLoader = ImageLoader()
    var pendingImageSizes: [UInt32: (ExactSceneNaturalImageSize, String)] = [:],
      imageSizePosted = false
    #if RESIDENT
      var heldImageReport: (ExactSceneNaturalImageSize, String)?
    #endif
    #if DEVELOPMENT
      var imageBatch: [String: Any] = [:], configuredImages: [UInt32] = []
    #endif
  #endif
  #if ACCESSIBILITY
    var accessObjects: [UInt32: (UInt32, UIAccessibilityElement)] = [:],
      presentedStates: [UInt32: UInt32] = [:],
      liveRegionCadence: [UInt32: (TimeInterval, String)] = [:]
    var openModal: UInt32?
    #if DEVELOPMENT
      var announcements: [[String: Any]] = []
    #endif
  #endif
  #if ALERTS
    lazy var dialogues = DialogHost(self)
    #if FIELD
      var adoptedPromptFields: Set<UInt32> = []
      func adoptPromptField(_ id: UInt32, _ field: UITextField) {
        let previous = views[id]
        #if ACCESSIBILITY_HIDDEN || PROMPT_FIELDS
          field.accessibilityElementsHidden = views[id]?.accessibilityElementsHidden == true
        #endif
        if let replaced = previous as? UITextField { retireField(id, replaced) }
        previous?.removeFromSuperview()
        (views[id], field.tag) = (field, Int(id))
        adoptedPromptFields.insert(id)
        installField(field, inPrompt: true)
        fieldFace(id)
        if let node = snapshot?.node(id) { updateHover(field, node) }
        updateTestIdentifier(id)
        hatchFace(self, id, replacing: previous)
      }
    #endif
  #endif
  init(
    frame: CGRect, identity: UInt64, openAtCreation: Bool = true,
    exactApp: UnsafeMutableRawPointer? = nil, isPrimary: Bool = true, rooted: Bool = false
  ) {
    self.identity = identity
    super.init(frame: frame)
    (backgroundColor, viewport) = (.systemBackground, frame.size)
    bindLinkDestination(self, self)
    #if !CANVAS
      if defersAppSession(SessionView.self) { return }
      do {
        prepareCustomFontsHook(self)
        prepareDeliveryHost(self)
        #if RESIDENT
          let identity = UInt64.random(in: 1...UInt64.max)
        #endif
        let openImmediately = buttonOpening(self, openAtCreation)
        var raw = exactApp.flatMap {
          createSessionInApp(
            $0, identity, isPrimary, rooted, Float(viewport.width), Float(viewport.height), font,
            openImmediately)
        }
        if raw == nil {
          let bytes = try loadDeliveryPlan(self) ?? loadBundledPlan()
          #if RESIDENT && (DIALOG_COMMANDS || BACK_GUARDS || AUTHORED_INERT)
            let flags = bytes.withUnsafeBytes {
              exact_session_plan_flags($0.bindMemory(to: UInt8.self).baseAddress, $0.count)
            }
            #if DIALOG_COMMANDS || BACK_GUARDS
              let features = Int(flags & 7)
              dialogFeatures = features
            #endif
            #if AUTHORED_INERT
              authoredInert = flags & 8 != 0
            #endif
          #endif
          raw = bytes.withUnsafeBytes({
            createAppSession(
              $0.bindMemory(to: UInt8.self).baseAddress, $0.count, identity,
              Float(viewport.width), Float(viewport.height), font, openImmediately)
          })
        }
        guard let raw else {
          throw NSError(domain: "session creation refused; inspect the app log", code: 1)
        }
        var committed = false
        defer { if !committed { exact_session_free(raw) } }
        enableListPlacement(raw)
        func rawError() -> String { stringBytes { exact_session_error(raw, $0) } }
        try prepareButtonMetrics(self, raw, openAtCreation)
        #if DEVELOPMENT
          try Self.installDevelopmentSites(raw)
        #endif
        #if NOTES && !RESIDENT
          if !CommandLine.arguments.contains("--notes-suite") {
            guard let url = Bundle.main.url(forResource: "fixtures", withExtension: "json") else {
              throw NSError(domain: "embed fixtures.json; rebuild the bundle", code: 1)
            }
            let fixtures = try Data(contentsOf: url)
            if !fixtures.withUnsafeBytes({
              exact_session_fixtures(raw, $0.bindMemory(to: UInt8.self).baseAddress, $0.count)
            }) {
              throw NSError(domain: rawError(), code: 1)
            }
          }
        #endif
        guard installAppInputs(raw) else { throw NSError(domain: rawError(), code: 1) }
        #if CLOCK && !RESIDENT && !CANVAS
          if openAtCreation {
            guard exact_session_live_clock(raw, { hostNow() }) else {
              throw NSError(domain: rawError(), code: 1)
            }
            wake.live = true
          }
        #endif
        (session, committed) = (raw, true)
        attachWorkerHost(self, raw)
        runTier2BenchIfNeeded(raw)
        #if !VIEWPORT
          if openAtCreation { take() }
        #endif
      } catch { refuse(String(describing: error)) }
    #endif
  }
  #if NAVIGATION || DOCUMENT_HEAD || CANVAS
    override func didMoveToWindow() {
      super.didMoveToWindow()
      updateHapticWindow(self)
      updateScreenWindow(self)
      #if CANVAS
        if window != nil, session == nil, failure == nil {
          do {
            prepareDeliveryHost(self)
            let raw = try makeMountedCanvasSession()
            var committed = false
            defer { if !committed { exact_session_free(raw) } }
            guard installAppInputs(raw) else {
              throw NSError(domain: stringBytes { exact_session_error(raw, $0) }, code: 1)
            }
            session = raw
            committed = true
            #if !VIEWPORT
              take()
            #endif
          } catch { refuse(String(describing: error)) }
        }
      #endif
      if snapshot?.header.revision != 0 { presentDocumentTitle() }
      #if NAVIGATION
        var responder: UIResponder? = next
        while responder != nil && !(responder is UIViewController) { responder = responder?.next }
        if let owner = responder as? UIViewController {
          for nav in navigation.values where nav.parent == nil {
            owner.addChild(nav)
            nav.didMove(toParent: owner)
          }
          attachTabBarControllerHook(self, owner)
        }
        publishWindowActivity()
        if window != nil { presentWaitingModals() }
      #endif
    }
  #endif
  #if DEVELOPMENT || ACCEPTANCE
    init(frame: CGRect, holding: Snapshot) {
      (identity, snapshot, mountedRoots) = (
        1, holding, holding.all.filter { holding.parent($0) < 0 }
      )
      super.init(frame: frame)
    }
  #endif
  required init?(coder: NSCoder) { preconditionFailure("create a session with a viewport") }
  deinit { dispose() }
  var contentRect: CGRect {
    #if VIEWPORT
      if viewportCover || usesOwnerViewport(self) { return bounds }
    #endif
    #if NAV_CHROME
      if let rect = nativeContentRect { return rect }
    #endif
    #if NAVIGATION
      if let c = viewportOutlet.flatMap({ navigation[$0] })?.topViewController {
        let content = c.view.safeAreaLayoutGuide.layoutFrame
        let whole = c.view.bounds
        return bounds.inset(
          by: UIEdgeInsets(
            top: content.minY - whole.minY, left: content.minX - whole.minX,
            bottom: whole.maxY - content.maxY, right: whole.maxX - content.maxX))
      }
    #endif
    return bounds
  }
  override func traitCollectionDidChange(_ previous: UITraitCollection?) {
    super.traitCollectionDidChange(previous)
    (bodyFont, typographyCache, inkCache) = (nil, nil, [:])
    for (id, view) in views {
      if let label = view as? UILabel {
        label.font = platformFont(id)
        #if TYPOGRAPHY
          styleText(label, id, text: snapshot?.text(id))
        #endif
      }
      controlFace(id)
    }
    let colourChanged = traitCollection.hasDifferentColorAppearance(comparedTo: previous)
    if colourChanged { scheduleHatchAppearanceRefresh(self) }
    #if COLOUR_SCOPES
      // UIKit updates descendants after this callback. Resolve their layer colours at layout.
      if previous?.userInterfaceStyle != traitCollection.userInterfaceStyle {
        needsAppearanceRefresh = true
      }
    #else
      if colourChanged { refreshAppearance() }
    #endif
    setNeedsLayout()
    #if CANVAS
      if colourChanged, let session,
        exact_canvas_appearance(session, traitCollection.userInterfaceStyle == .dark)
      {
        take()
      }
    #endif
    #if ROUTED_PAINT
      if colourChanged {
        navigationAncestors.removeAll()
        layoutEntries()
      }
    #endif
    refreshImages()
    #if NAV_CHROME
      refreshChromeBadges(self, nil, nil)
      if previous?.preferredContentSizeCategory != traitCollection.preferredContentSizeCategory {
        refreshChromeTitles(nil)
      }
    #endif
    refreshButtonMetrics(self)
    refreshRowRasterTraits(self)
  }
  override func layoutSubviews() {
    super.layoutSubviews()
    #if COLOUR_SCOPES
      if needsAppearanceRefresh {
        needsAppearanceRefresh = false
        refreshAppearance()
      }
    #endif
    flushHatchAppearanceRefresh(self)
    _ = resize(frame)
  }
  func resize(_ frame: CGRect) -> Bool {
    let changed = frame != self.frame
    if changed {
      self.frame = frame
      #if APPEARANCE
        updateViewportGround()
      #endif
    }
    #if NAVIGATION
      #if ROUTED_PAINT
        if changed { navigationAncestors.removeAll() }
      #endif
      // Covered routes use the full bounds. UIKit adjusts their scroll insets, and
      // scheduleViewportUpdate still updates any layout that reads the changed edges.
      if !navigation.isEmpty {
        layoutEntries(containersOnly: !changed && isFixedCoverViewport(self))
      }
    #endif
    #if RESIDENT
      // The listener sized the first scene.
      guard hostStarted && (snapshot?.header.revision ?? 0) > 0 else { return changed }
    #endif
    #if VIEWPORT
      scheduleViewportUpdate()
      return changed
    #else
      let font = Float(
        UIFont.preferredFont(forTextStyle: .body, compatibleWith: traitCollection).pointSize)
      let size = contentRect.size
      guard size.width > 0 && size.height > 0, size != viewport || font != self.font, let session
      else {
        return changed
      }
      #if FIELD && DEVELOPMENT
        if size.height != viewport.height { worked("field-viewport-resize", 0) }
      #endif
      (viewport, self.font) = (size, font)
      if exact_session_resize(session, Float(size.width), Float(size.height), font) {
        take()
      } else {
        refuse(sessionError())
      }
      return true
    #endif
  }
  func sessionError() -> String {
    guard let session = session else { return "session closed; recreate it" }
    return stringBytes { exact_session_error(session, $0) }
  }
  func worked(_ kind: String, _ id: UInt32) {
    #if CANVAS_DEVELOPMENT
      if kind == "updated" { canvasViewUpdates += 1 }
    #endif
    #if DEVELOPMENT
      revisionWork[kind, default: []].append(id)
      if argument("--navigation-walk") != nil {
        operationWork[kind, default: 0] += 1
        if kind == "field-completion", acknowledgement == nil, let snapshot {
          operationWork["field-acknowledged-revision"] = Int(clamping: snapshot.header.revision)
        }
        if kind == "navigation-insert" { operationWork["navigation-insert-\(id)", default: 0] += 1 }
      }
    #endif
  }
  override var accessibilityElements: [Any]? {
    get { rootAccessibility { accessibleContent(nil) } }
    set { super.accessibilityElements = newValue }
  }
  #if TEST_IDENTIFIERS
    @available(iOS 17.0, *)
    override var automationElements: [Any]? {
      get {
        rootAutomationList(
          rootAccessibility {
            inspectorAutomation(
              self, accessibleContent(nil, forAutomation: true),
              container: accessibilityContainerView)
          })
      }
      set { super.automationElements = newValue }
    }
  #endif
  func open(_ location: String, launching: Bool = false) {
    guard let session else { return }
    #if CLOCK && !RESIDENT
      if !wake.live {
        guard exact_session_live_clock(session, { hostNow() }) else {
          return refuse(sessionError())
        }
        wake.live = true
      }
    #endif
    let opened = openAppSession(self, session, location, launching: launching)
    let refusal = opened ? nil : sessionError()
    if let refusal {
      if launching {
        let root: StaticString = "/"
        guard exact_session_open(session, root.utf8Start, root.utf8CodeUnitCount) else {
          return refuse(refusal)
        }
      } else {
        #if VIEWPORT
          if snapshot?.header.revision != 0 { return refuse(refusal) }
        #else
          return refuse(refusal)
        #endif
      }
    }
    if launching { pumpAppTransport(self) }
    _ = pumpIbexCarrier(self)
    #if VIEWPORT
      if let error = prepareOpeningViewport() { return refuse(refusal ?? error) }
    #endif
    failure?.removeFromSuperview()
    failure = nil
    take()
    if let refusal { refuse(refusal) }
  }
  func refuse(_ message: String) {
    settleBarSelection(self, false)
    NSLog("Exact refused: %@", message)
    let label = failure ?? UILabel()
    (label.text, label.textColor, label.font, label.numberOfLines, label.frame) = (
      message, .label, .preferredFont(forTextStyle: .body), 0, bounds
    )
    addSubview(label)
    failure = label
  }
  func dispose() {
    guard beginHatchDispose(self) else { return }
    radioGroups.dispose()
    acknowledgement.map(CFRunLoopObserverInvalidate)
    (acknowledgement, snapshot) = (nil, nil)
    saveViewportAcknowledgement(self, nil)
    settleBarSelection(self, false)
    fieldCompletionAcknowledged(false)
    #if DIALOG_COMMANDS
      heldDialogPresses.removeAll()
    #endif
    #if TEST_IDENTIFIERS
      exact_identifier_cursor_free(testIdentifiers.cursor)
      testIdentifiers = TestIdentifiers()
    #endif
    #if CLOCK
      wake.dispose()
    #endif
    #if REPORTS
      reports.cancel()
    #endif
    #if TRANSPORT
      transport?.close()
      transport = nil
    #endif
    #if RESIDENT
      nextOpenFrame?.finish(.refused("session closed; recreate it"))
      nextOpenFrame = nil
    #endif
    #if IMAGES
      for view in views.values { (view as? SceneImageView)?.cancelImage() }
      pendingImageSizes.removeAll()
      imageSizePosted = false
    #endif
    #if ALERTS
      dialogues.dispose()
    #endif
    // The open sign-in sheet ends while the session it answers still exists.
    closeAuthHost(self)
    if let session {
      self.session = nil
      releaseHatchSession(self, session)
    }
    finishHatchDispose(self) { $0.disposeTail() }
  }
  private func disposeTail() {
    closeDeliveryHost(self)
    closeRowRasterHost(self)
    closeWorkerHost(self)
    closeHapticCommands(self)
    closeClipboardWriter(self)
    closeScreenRequests(self)
    closeFoldHost(self)
    disposeVideoViews(self)
    disposeNativeViews(self)
    closeMaterialHost(self)
    closeBoxShadowHost(self)
    closeTransformHost(self)
    closeScrollEdgeHost(self)
    closeRefreshHost(self)
    closeMotionHost(self)
    closeArrangements(self)
    closeTabBarHost(self)
    closeCustomFontsHook(self)
    closeIbexCarrierHost(self)
    closeImageLoadHost(self)
    #if FIELD
      for case (let id, let input as TextInputView) in views {
        input.textInputRetireDelegate()
        retireField(id, input)
      }
      fieldValues.removeAll()
      dirtyFields.removeAll()
      composingFields.removeAll()
      postedRuns = 0
    #endif
    detachAllGestureBridges()
    disposeAccess(self)
    views.values.forEach { $0.removeFromSuperview() }
    (views, bodyFont, typographyCache, recyclePool, inkCache) = ([:], nil, nil, nil, [:])
    (mountedRoots, entryByNode, accessCustom, containerAccess, paintOrderNodes) = (
      [], [:], [], [], []
    )
    (orderIndex, orderKeeps) = (nil, [:])
    clearDepartingLayers()
    #if SCROLL && VIEWPORT
      scrollInsets = ViewportScrollInsets()
    #endif
    #if COLOUR_SCOPES
      installedColourScopes.removeAll()
      needsAppearanceRefresh = false
    #endif
    #if APPEARANCE
      layers.values.forEach { $0.removeFromSuperlayer() }
      (layers, paintCache) = ([:], [:])
    #endif
    #if NAVIGATION
      disposeSplitHost()
      modals.dispose()
      routeDetents.removeAll()
      windowHost = nil
      navigation.values.forEach {
        $0.delegate = nil
        $0.willMove(toParent: nil)
        $0.view.removeFromSuperview()
        $0.removeFromParent()
      }
      (navigation, controllers, pendingPops, pendingModalPops) = ([:], [:], [:], [])
      (pendingBarHidden, pendingModalBarHidden) = ([:], [:])
      postedPops.removeAll()
      (interactiveReconcileOutlets, interactiveReconcileModals) = ([:], [:])
      (interactiveDivergedNavs, interactiveChromeCoords) = ([:], [:])
    #endif
  }
  func accessibleContent(_ root: UInt32?, forAutomation: Bool = false) -> [Any] {
    #if ACCESSIBILITY
      return accessibleTree(root, forAutomation: forAutomation)
    #else
      return baseAccessibility(root, forAutomation: forAutomation)
    #endif
  }
  func platformFont(_ id: UInt32) -> UIFont {
    if let heading = headingFont(id) {
      return resolveFontFamilyHook(self, id, styledFont(id, heading))
    }
    let body = bodyFont ?? .preferredFont(forTextStyle: .body, compatibleWith: traitCollection)
    bodyFont = body
    let size = snapshot?.font(id) ?? Float(body.pointSize)
    let base = bodyTextFont(self, body, size)
    return resolveFontFamilyHook(self, id, styledFont(id, base))
  }
  func placeLayer(_ layer: CALayer, below upper: CALayer, in parent: CALayer) {
    guard
      layer.superlayer !== parent
        || parent.sublayers.flatMap({ s in
          s.firstIndex(of: upper).map { $0 > 0 && s[$0 - 1] === layer }
        }) != true
    else { return }
    parent.insertSublayer(layer, below: upper)
  }
  #if SCROLL || NOTES
    func preGrowScrollExtents<S: Sequence>(
      _ extents: S, frameSet: Set<UInt32>, scrolls: inout Set<UInt32>,
      resize: (UIScrollView, UInt32, CGSize) -> Void
    ) where S.Element == ExactSceneScrollExtent {
      for extent in extents {
        let id = extent.node
        scrolls.insert(id)
        // Grow before UIKit clamps to the new frame and shrink after the frame fits.
        guard frameSet.contains(id), let scroll = views[id] as? UIScrollView,
          !(scroll is UITextView), scroll.contentSize != .zero
        else { continue }
        var size = scroll.contentSize
        size.width = max(size.width, CGFloat(extent.width))
        size.height = max(size.height, CGFloat(extent.height))
        resize(scroll, id, size)
      }
    }
    // Fit a short document to the pixel-aligned port. Authored margins
    // extend travel even when the document fits before applying them.
    func fitScrollWidth(
      _ scroll: UIScrollView, _ id: UInt32, _ width: CGFloat, _ rowWidth: Float,
      _ snapshot: Snapshot
    ) -> CGFloat? {
      guard scroll.maximumZoomScale == 1, let owner = snapshot.node(id), width <= owner.frame.width
      else { return nil }
      var port = scroll.bounds.width
      // A clipped axis publishes the owner's width and takes no side inset.
      if rowWidth == 0 {
        let inset = scroll.adjustedContentInset
        port -= inset.left + inset.right - appliedScrollMarginWidth(self, id)
      }
      return min(width, max(0, port))
    }
    func syncScrollExtents<S: Sequence>(
      _ scrolls: inout Set<UInt32>, removals: S, snapshot: Snapshot,
      resize: (UIScrollView, UInt32, CGSize) -> Void
    ) where S.Element == ExactSceneRemoval {
      for removal in removals where removal.table == SceneTable.scrollextent.rawValue {
        scrolls.insert(UInt32(truncatingIfNeeded: removal.key))
      }
      for id in scrolls {
        guard let scroll = views[id] as? UIScrollView, !(scroll is UITextView) else { continue }
        let scrollRow: ExactSceneScrollExtent? = snapshot.row(id, .scrollextent)
        #if REPORTS
          (scroll as? ReportingScroll)?.reportAxis = scrollRow?.report_axis ?? 0
        #endif
        let mode = Int(scrollRow?.keyboard_dismissal ?? 0)
        let dismissal = UIScrollView.KeyboardDismissMode(rawValue: mode) ?? .none
        if scroll.keyboardDismissMode != dismissal {
          scroll.keyboardDismissMode = dismissal
          // UIKit needs a drag even when the content fits.
          let bounce = dismissal != .none || hasRefreshControl(self, scroll)
          if scroll.alwaysBounceVertical != bounce { scroll.alwaysBounceVertical = bounce }
        }
        var size = snapshot.scrollExtent(id)
        if let width = fitScrollWidth(scroll, id, size.width, scrollRow?.width ?? 0, snapshot) {
          size.width = width
        }
        // With no declared vertical travel, full-height cards and their
        // strip share one edge. Use its mounted height after pixel alignment.
        if scroll.maximumZoomScale == 1, let scrollRow, scrollRow.height == 0,
          scrollRow.width > 0, size.height != scroll.bounds.height,
          snapshot.node(id)?.frame.height == size.height
        {
          size.height = scroll.bounds.height
        }
        resize(scroll, id, size)
        #if APPEARANCE
          (scroll as? SceneScroll)?.hasFocusableChildren = scrollContainsFocusable(id, snapshot)
        #endif
      }
    }
  #endif
}
#if SCROLL && VIEWPORT
  @MainActor func refitScrollWidth(_ view: SessionView, _ scroll: UIScrollView, _ id: UInt32) {
    guard let snap = view.snapshot,
      (snap.row(id, .scrollextent) as ExactSceneScrollExtent?)?.width ?? 0 == 0,
      let width = view.fitScrollWidth(scroll, id, snap.scrollExtent(id).width, 0, snap),
      scroll.contentSize.width != width
    else { return }
    scroll.contentSize.width = width
  }
#endif
private func appliedScrollMarginWidth(_: some UIView, _: UInt32) -> CGFloat { 0 }
private func hasRefreshControl(_: some UIView, _: UIScrollView) -> Bool { false }
private func defersAppSession<T: UIView>(_: T.Type) -> Bool { false }

// Concrete hooks in Links.swift outrank these fallbacks. Only selected hosts need storage.
private func prepareDeliveryHost(_: some UIView) {}

private func loadDeliveryPlan(_: some UIView) -> Data? { nil }

private func closeDeliveryHost(_: some UIView) {}

private func closeAuthHost(_: some UIView) {}

private func closeRowRasterHost(_: some UIView) {}
private func buttonOpening(_: some UIView, _ open: Bool) -> Bool { open }
private func prepareButtonMetrics(_: some UIView, _: UnsafeMutableRawPointer, _: Bool) throws {}
private func refreshButtonMetrics(_: some UIView) {}
private func refreshRowRasterTraits(_: some UIView) {}
private func attachWorkerHost(_: some UIView, _: UnsafeMutableRawPointer) {}
private func closeWorkerHost(_: some UIView) {}
private func closeHapticCommands(_: some UIView) {}
private func updateHapticWindow(_: some UIView) {}
private func closeFoldHost(_: some UIView) {}
func saveViewportAcknowledgement(
  _: some UIView, _: ((CFRunLoopObserver?, CFRunLoopActivity) -> Void)?
) {}
private func disposeAccess(_: some UIView) {}
private func disposeVideoViews(_: some UIView) {}
private func beginHatchDispose(_: some UIView) -> Bool { true }
private func releaseHatchSession(_: some UIView, _ raw: UnsafeMutableRawPointer) {
  exact_session_free(raw)
}
private func finishHatchDispose<T: UIView>(_ v: T, _ tail: (T) -> Void) { tail(v) }
private func disposeNativeViews(_: some UIView) {}
private func hatchFace(_: some UIView, _: UInt32, replacing _: UIView? = nil) {}
private func scheduleHatchAppearanceRefresh(_: some UIView) {}
private func flushHatchAppearanceRefresh(_: some UIView) {}
#if ALERTS && FIELD
  @MainActor func isAdoptedPromptFieldHook(_ host: SessionView, _ id: UInt32, _ view: UIView)
    -> Bool
  {
    host.adoptedPromptFields.contains(id) && host.views[id] === view
      && host.dialogues.controllers.values.contains {
        ($0 as? UIAlertController)?.textFields?.contains(where: { $0 === view }) == true
      }
  }
  @MainActor func restorePromptFieldAfterHatchEnd(
    _ host: SessionView, _ id: UInt32, _ field: UITextField
  ) {
    guard isAdoptedPromptFieldHook(host, id, field),
      let scene = host.snapshot, let node = scene.node(id)
    else { return }
    let inert = scene.inert(id)
    let enabled = !inert && node.flags & SceneFlag.disabled == 0
    field.isEnabled = enabled
    #if HOVER
      field.isUserInteractionEnabled = enabled && host.acceptsPointerInput(field, node)
    #else
      field.isUserInteractionEnabled = enabled && node.flags & SceneFlag.editable != 0
    #endif
    #if ACCESSIBILITY
      field.accessibilityElementsHidden =
        inert || host.accessPathHidden(id, in: scene, covered: nil)
    #else
      field.accessibilityElementsHidden = inert
    #endif
    field.accessibilityLabel = scene.name(id)
    field.accessibilityIdentifier = host.testIdentifier(id)
    host.fieldFace(id)
    host.updateHover(field, node)
  }
#endif
private func closeMaterialHost(_: some UIView) {}
private func closeBoxShadowHost(_: some UIView) {}
private func closeTransformHost(_: some UIView) {}
private func inspectorAutomation(
  _: some UIView, _ content: [Any], container _: @MainActor (NSObject) -> UIView?
) -> [Any] { content }
private func closeScrollEdgeHost(_: some UIView) {}
private func enableListPlacement<T>(_: T) {}
private func closeRefreshHost(_: some UIView) {}
private func closeMotionHost(_: some UIView) {}
private func closeArrangements(_: some UIView) {}
@inline(__always) func settleBarSelection<T: UIView>(_: T, _: Bool) {}
private func closeTabBarHost(_: some UIView) {}
private func attachTabBarControllerHook(_: some UIView, _: UIViewController) {}
private func prepareCustomFontsHook(_: some UIView) {}
private func closeCustomFontsHook(_: some UIView) {}
private func pumpIbexCarrier(_: some UIView) -> Bool { false }
private func closeIbexCarrierHost(_: some UIView) {}
private func usesOwnerViewport(_: some UIView) -> Bool { false }
private func closeImageLoadHost(_: some UIView) {}

private func closeClipboardWriter(_: some UIView) {}
@MainActor private func closeScreenRequests(_: some UIView) {}
@MainActor private func updateScreenWindow(_: some UIView) {}
private func refreshMountedOwners(_: some UIView) {}
@MainActor private func isFixedCoverViewport(_: some UIView) -> Bool { false }
private func resolveFontFamilyHook(_: some UIView, _: UInt32, _ f: UIFont) -> UIFont { f }
@inline(__always) private func bodyTextFont<T: UIView>(_: T, _ body: UIFont, _ size: Float)
  -> UIFont
{
  size == Float(body.pointSize) ? body : body.withSize(CGFloat(size))
}
@inline(__always) private func bodyTextStyle<T: UIView>(_: T.Type, _ size: Float)
  -> (UIFont, NSParagraphStyle.LineBreakStrategy?)
{
  (.preferredFont(forTextStyle: .body).withSize(CGFloat(size)), nil)
}
