import UIKit

// UIKit owns the live presentation. The scene owns its words, actions and invoker targets.
enum AlertClose {
  case immediate, afterPostedTurn
}
typealias AlertDelivery = (NativeTarget, @escaping (AlertClose) -> Void) -> Bool
final class DialogHost: NSObject, UIPopoverPresentationControllerDelegate {
  weak var host: SessionView?
  let storage = UIView()
  var controllers: [UInt32: UIViewController] = [:]
  #if DEVELOPMENT || ACCEPTANCE
    var handlerPresentations: [Bool] = []
  #endif
  var handlers: [UInt32: (AlertDelivery) -> Void] = [:]
  #if TEST_IDENTIFIERS
    private var identifierActions: [UInt32: UIAlertAction] = [:]
    func setTestIdentifier(_ node: UInt32, _ identifier: String?) {
      identifierActions[node]?.accessibilityIdentifier = identifier
      guard identifierActions[node] != nil,
        let part: ExactSceneDialogPart = host?.snapshot?.row(node, .dialogpart),
        let alert = controllers[part.owner] as? UIAlertController
      else { return }
      DialogHost.scheduleAlertActionDeduplication(alert)
    }
    private func identifierAction(_ id: UInt32, _ action: UIAlertAction?) {
      identifierActions[id] = action
      if action != nil { setTestIdentifier(id, host?.testIdentifier(id)) }
    }
    private func clearIdentifierActions() { identifierActions.removeAll() }
  #else
    @inline(__always) private func identifierAction(_: UInt32, _: UIAlertAction?) {}
    @inline(__always) private func clearIdentifierActions() {}
  #endif
  var actionShapes: [UInt32: [String]] = [:]
  var pending: (UInt64, UInt32)?, request: UInt64 = 0
  private var pendingCascaded: UInt64?, deferredRetirements: [(UInt64, NativeTarget)] = []
  private typealias Presentation = (seq: UInt64, shown: NativeTarget)
  private var presented: [UInt32: Presentation] = [:]
  private var nextSeq: UInt64 = 0, nextTransition: UInt64 = 0
  private typealias PendingShow = (
    opener: SheetOpener?, generation: UInt32, animated: Bool, seq: UInt64
  )
  private typealias DismissEntry = (
    epoch: UInt64, controller: () -> UIViewController?, ownsCloseTargets: Bool, maxSeq: UInt64
  )
  private var controllerIDs: [ObjectIdentifier: UInt32] = [:]
  private var dismissEpochs: [ObjectIdentifier: DismissEntry] = [:]
  private var deferredCloseTargets: [ObjectIdentifier: (epoch: UInt64, target: NativeTarget)] = [:]
  private var pendingPostedCloses: [UInt64] = []
  private var pendingShows: [UInt32: PendingShow] = [:], pendingShowOrder: [UInt32] = []
  private var drainingPendingShows = false
  private func removePendingShow(_ id: UInt32) {
    pendingShowOrder.removeAll { $0 == id }
    pendingShows[id] = nil
  }
  private func actionEnabled(_ node: UInt32, in s: Snapshot, host: SessionView) -> Bool {
    guard let row = s.node(node), row.flags & SceneFlag.disabled == 0 else { return false }
    #if AUTHORED_INERT
      #if RESIDENT && !CANVAS
        if host.authoredInert != true { return true }
      #endif
      return !s.inert(node)
    #else
      return true
    #endif
  }
  private func setController(_ id: UInt32, _ vc: UIViewController?) {
    if let old = controllers[id] { controllerIDs.removeValue(forKey: ObjectIdentifier(old)) }
    controllers[id] = vc
    if let vc { controllerIDs[ObjectIdentifier(vc)] = id }
  }
  private func clearDismissEpoch(for key: ObjectIdentifier) {
    guard let old = dismissEpochs.removeValue(forKey: key), old.ownsCloseTargets else { return }
    releaseCloseTargets(old.epoch)
  }
  private func releaseCloseTargets(_ epoch: UInt64) {
    deferredCloseTargets = deferredCloseTargets.filter { $0.value.epoch != epoch }
    flushRetirements()
  }
  private func dismissBarrierSeq() -> UInt64 {
    dismissEpochs.values.reduce(0) { best, entry in
      entry.ownsCloseTargets && entry.controller() != nil ? max(best, entry.maxSeq) : best
    }
  }
  private func closeBarrierSeq() -> UInt64 {
    max(dismissBarrierSeq(), pendingPostedCloses.max() ?? 0)
  }
  @discardableResult private func removeController(_ id: UInt32) -> UIViewController? {
    guard let old = controllers.removeValue(forKey: id) else { return nil }
    let key = ObjectIdentifier(old)
    controllerIDs.removeValue(forKey: key)
    if !(old.isBeingDismissed && dismissEpochs[key]?.controller() === old) {
      clearDismissEpoch(for: key)
    }
    return old
  }
  private func rawChain() -> [(UInt32, UIViewController)] {
    guard let first = hostController()?.presentedViewController else { return [] }
    return sequence(first: first) { $0.presentedViewController }.compactMap { vc in
      controllerIDs[ObjectIdentifier(vc)].map { ($0, vc) }
    }
  }
  private func presentedChain() -> [UInt32] {
    rawChain().compactMap { id, vc in !vc.isBeingDismissed && presented[id] != nil ? id : nil }
  }
  @discardableResult private func detach(_ id: UInt32, retiring: Bool = false) -> Presentation? {
    guard let item = presented.removeValue(forKey: id) else { return nil }
    (controllers[id] as? SheetController)?.opener = nil
    if retiring { noteRetiredPresentation() }
    return item
  }
  private func reconcilePresented(report: Bool = false) {
    guard !presented.isEmpty else { return }
    let live = Set(rawChain().map(\.0))
    let detached = presented.filter { id, _ in
      !live.contains(id) && pending?.1 != id && controllers[id]?.isBeingPresented != true
    }
    guard !detached.isEmpty else { return }
    for id in detached.keys { detach(id) }
    for item in detached.values.sorted(by: { $0.seq > $1.seq }) { retire(item) }
    if report { reportStack() } else { noteRetiredPresentation() }
  }
  #if DIALOG_COMMANDS
    private var retiredPresentation = false
    #if DEVELOPMENT
      private var commandReadings: [[String: Any]] = []
      private var stackReadings: [[Double]] = []
      private var stackReports: [Int]?

      private func writeReadings(_ readings: [Any], _ witness: String) {
        do {
          let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
          let bytes = try JSONSerialization.data(withJSONObject: readings)
          try bytes.write(to: documents.appendingPathComponent(witness), options: .atomic)
        } catch { host?.refuse("dialog command witness could not write its readings: \(error)") }
      }

      func readCommandWork(
        _ witness: String, _ revision: UInt64, calls: Int, commands: Int = 0,
        checks: Int = 0, reports: [Int] = [], micros: Double = 0
      ) {
        commandReadings.append([
          "applied": host?.snapshot?.header.revision == revision,
          "commands": commands, "acknowledgements": calls, "checks": checks, "reports": reports,
          "micros": micros,
          "back_deliveries": host?.operationWork["back-deliveries"] ?? 0,
          "guard_checks": host?.revisionWork["back-guard-check"]?.count ?? 0,
          "guard_updates": host?.revisionWork["back-guard-update"]?.count ?? 0,
          "guard_rows": host?.operationWork["back-guard-rows"] ?? 0,
          "guard_stack": host?.revisionWork["back-guard-stack"]?.count ?? 0,
          "guard_retained": host?.snapshot?.entries.count ?? 0,
          "guard_micros": Double(host?.operationWork["back-guard-ns"] ?? 0) / 1000,
          "pop_visits": host?.revisionWork["back-pop-visit"]?.count ?? 0,
          "pop_staged": host?.revisionWork["back-pop-staged"]?.count ?? 0,
          "pop_attachments": host?.revisionWork["back-pop-attachment"]?.count ?? 0,
          "pop_removed_attachments": host?.revisionWork["back-pop-removed-attachment"]?.count ?? 0,
          "pop_layer_reads": host?.revisionWork["back-pop-layer-read"]?.count ?? 0,
          "pop_retire_micros": Double(
            host?.revisionWork["back-pop-retire-ns"]?.reduce(0) { $0 + Int($1) } ?? 0) / 1000,
          "guard_pop_ms": host?.revisionWork["back-pop-ms"]?.first ?? 0,
        ])
        writeReadings(commandReadings, witness)
      }
    #endif

    func acknowledge(_ session: UnsafeMutableRawPointer, _ ack: inout ExactSceneAcknowledgement)
      -> Bool
    {
      #if DEVELOPMENT
        let witness = argument("--dialog-command-witness")
        let start = CACurrentMediaTime()
        var checks = 0
        if witness != nil { stackReports = [] }
      #endif
      typealias Command = (UInt32, UInt32, UInt32, UInt32, UInt32)
      var commands: [Command] = []
      let accepted = withUnsafeMutablePointer(to: &commands) { buffer in
        takeDialogCommands(session, &ack, buffer) {
          context, node, code, generation, source, mount in
          context!.assumingMemoryBound(to: [Command].self).pointee.append(
            (node, code, generation, source, mount))
        }
      }
      guard accepted else { return false }
      #if DEVELOPMENT
        defer {
          if let witness, let reports = stackReports {
            readCommandWork(
              witness, ack.revision, calls: 1, commands: commands.count, checks: checks,
              reports: reports, micros: (CACurrentMediaTime() - start) * 1_000_000)
            stackReports = nil
          }
        }
      #endif
      reconcilePresented()
      publishRetiredStack()
      for (node, code, generation, source, mount) in commands {
        #if DEVELOPMENT
          checks += 1
        #endif
        guard let dialog = row(node) else {
          #if DEVELOPMENT
            host?.refuse("Command target \(node) is not a dialog in the applied revision")
          #endif
          continue
        }
        if code == 4 || code == 5 || code == 6 {
          guard dialog.kind == 3, host?.snapshot?.node(node)?.generation == generation,
            source == 0 || host?.snapshot?.node(source)?.generation == mount
          else { continue }
        }
        let opens =
          code == 1 || code == 4
          || (code == 6 && pendingShows[node] == nil
            && (presented[node] == nil || controllers[node].map(isRetiring) == true))
        if opens {
          guard presented[node] == nil || controllers[node].map(isRetiring) == true else {
            continue
          }
          if source == 0 { show(node) } else { show(node, invoker: source, invokerGen: mount) }
        } else {
          removePendingShow(node)
          if presented[node] != nil, controllers[node].map(isRetiring) != true {
            close(node, timing: .afterPostedTurn)
          }
        }
      }
      return true
    }

    private func noteRetiredPresentation() { retiredPresentation = true }

    func publishRetiredStack() {
      if retiredPresentation { reportStack() }
    }

    private func reportStack() {
      retiredPresentation = false
      guard let session = host?.session else { return }
      #if DEVELOPMENT
        let witness = argument("--dialog-stack-witness")
        let started = CACurrentMediaTime()
      #endif
      let open = presentedChain()
      open.withUnsafeBufferPointer { publishDialogStack(session, $0.baseAddress, $0.count) }
      #if DEVELOPMENT
        stackReports?.append(open.count)
        if let witness {
          stackReadings.append([
            Double(open.count), Double(open.count),
            (CACurrentMediaTime() - started) * 1_000_000,
          ])
          writeReadings(stackReadings, witness)
        }
      #endif
    }
  #else
    @inline(__always) private func noteRetiredPresentation() {}
    @inline(__always) func publishRetiredStack() {}
    @inline(__always) private func reportStack() {}
  #endif
  var waitingForRow: SheetOpener?
  var moving: Bool { controllers.values.contains { $0.isBeingPresented || $0.isBeingDismissed } }
  init(_ host: SessionView) { self.host = host }
  func row(_ id: UInt32) -> ExactSceneDialog? {
    let dialog: ExactSceneDialog? = host?.snapshot?.row(id, .dialog)
    return dialog?.commanded == 0 ? nil : dialog
  }
  func text(_ id: UInt32) -> String {
    guard let s = host?.snapshot else { return "" }
    return stringBytes {
      exact_snapshot_side_text(s.raw, SceneTable.dialog.rawValue, UInt64(id), $0)
    }
  }
  func parts(_ id: UInt32) -> [ExactSceneDialogPart] {
    guard let s = host?.snapshot else { return [] }
    #if DIALOG_COMMANDS
      let nodes = s.subtree([id])
    #else
      let nodes = s.all
    #endif
    let parts: [ExactSceneDialogPart] = nodes.compactMap { s.row($0, .dialogpart) }
    return parts.filter { $0.owner == id }
  }
  func parent(_ id: UInt32) -> UIView? {
    guard let r = row(id) else { return nil }
    return r.kind == 1 || r.kind == 3 ? controllers[id]?.view ?? storage : storage
  }
  func hostController() -> UIViewController? {
    var responder: UIResponder? = host
    while responder != nil && !(responder is UIViewController) { responder = responder?.next }
    return responder as? UIViewController
  }
  func coversAccessibility(of presenter: UIViewController?) -> Bool {
    guard let presented = presenter?.presentedViewController, !presented.isBeingDismissed,
      controllerIDs[ObjectIdentifier(presented)] != nil
    else { return false }
    return presented is UIAlertController
      || presented.viewIfLoaded?.accessibilityViewIsModal == true
  }
  private func hasActiveDismiss(_ controller: UIViewController) -> Bool {
    sequence(first: controller, next: \.presentingViewController).contains {
      dismissEpochs[ObjectIdentifier($0)]?.controller() === $0
    }
  }
  func isRetiring(_ controller: UIViewController) -> Bool {
    sequence(first: controller, next: \.presentingViewController).contains {
      $0.isBeingDismissed || dismissEpochs[ObjectIdentifier($0)]?.controller() === $0
    }
  }
  func owner() -> UIViewController? {
    var owner = hostController()
    while let next = owner?.presentedViewController, !isRetiring(next) {
      #if NAVIGATION
        if host?.modals.isRetiring(next) == true { break }
      #endif
      owner = next
    }
    return owner
  }
  func dialogOrigin(_ id: UInt32, _ frame: CGRect) -> CGPoint {
    (controllers[id] as? SheetController)?.measured == true ? frame.origin : .zero
  }

  final class SheetController: UIViewController {
    var opener: SheetOpener?
    var measured = false
    var report: ((SheetController) -> Void)?
    private var pending = false

    // Coalesce callbacks from the same layout. A scene application may start the next one.
    func scheduleReport() {
      guard report != nil, !pending else { return }
      pending = true
      DispatchQueue.main.async { [weak self] in
        guard let self else { return }
        self.pending = false
        self.report?(self)
      }
    }

    override func viewDidLayoutSubviews() {
      super.viewDidLayoutSubviews()
      scheduleReport()
    }

    override func viewSafeAreaInsetsDidChange() {
      super.viewSafeAreaInsetsDidChange()
      scheduleReport()
    }

    override func viewDidDisappear(_ animated: Bool) {
      super.viewDidDisappear(animated)
      scheduleReport()
    }

    weak var configuredSheet: UISheetPresentationController?
    var heights: String?
    private(set) var fitHeight: CGFloat?

    func updateFitHeight(_ content: CGFloat, invalidate: Bool = true) {
      guard let heights, heights.isEmpty || heights.contains("fit-content") else { return }
      // UIKit adds the system bottom band to an edge-attached detent.
      let extra = additionalSafeAreaInsets
      let height = (content + extra.top + extra.bottom).rounded(.up)
      guard height != fitHeight else { return }
      fitHeight = height
      if invalidate, presentingViewController != nil, !isBeingDismissed {
        configuredSheet?.invalidateDetents()
      }
    }
  }

  private func configure(
    _ controller: SheetController, _ row: ExactSceneDialog, resized: Bool = false
  ) {
    guard let sheet = controller.sheetPresentationController else { return }
    let id = row.node
    let heights = row.has_detents == 0 ? "" : text(id)
    // Replacing detents on an unrelated revision can reset the user's selected height.
    let install = controller.configuredSheet !== sheet || controller.heights != heights
    if install || resized {
      controller.heights = heights
      if let node = host?.snapshot?.node(id) {
        controller.updateFitHeight(CGFloat(node.height), invalidate: !install)
      }
    }
    if install {
      var detents: [UISheetPresentationController.Detent] = []
      for word in (heights.isEmpty ? "fit-content" : heights).split(separator: " ") {
        switch word {
        case "medium": detents.append(.medium())
        case "large": detents.append(.large())
        case "fit-content":
          detents.append(
            .custom(identifier: .init("exact.dialog")) { [weak controller] context in
              let height = controller?.fitHeight ?? context.maximumDetentValue
              return min(max(1, height), context.maximumDetentValue)
            })
        default:
          let percent = word.hasSuffix("%")
          guard let value = Double(percent ? word.dropLast() : word), value.isFinite,
            value > 0, !percent || value <= 100
          else {
            host?.refuse("invalid sheet height; publish the admitted navigationDetent")
            return
          }
          detents.append(
            .custom(identifier: .init("exact.dialog.\(word)")) { context in
              let maximum = context.maximumDetentValue
              return percent
                ? max(1, maximum * CGFloat(value / 100)) : min(max(1, CGFloat(value)), maximum)
            })
        }
      }
      sheet.detents = detents
      controller.configuredSheet = sheet
    }
    let visible = row.grabber == 1 || (row.grabber == 0 && sheet.detents.count > 1)
    if sheet.prefersGrabberVisible != visible { sheet.prefersGrabberVisible = visible }
  }

  func make(_ id: UInt32) -> UIViewController? {
    guard let host = host, let s = host.snapshot, let r = row(id) else { return nil }
    if r.kind == 0 || r.kind == 2 {
      let message = parts(id).filter {
        $0.part == 2 && s.node($0.node)?.kind == SceneKind.text.rawValue
      }.map { s.text($0.node) }.filter { !$0.isEmpty }.joined(separator: "\n")
      let alert = UIAlertController(
        title: text(id),
        message: message,
        preferredStyle: r.kind == 0 ? .alert : .actionSheet)
      for part in parts(id) where part.part == 4 {
        let style = UIAlertAction.Style(rawValue: Int(part.style)) ?? .default
        guard let captured = s.nativeTarget(part.node) else {
          host.refuse("alert action disappeared; publish a whole revision")
          return nil
        }
        let target = captured.target
        let handler: (AlertDelivery) -> Void = { [weak self, weak alert] deliver in
          guard let self, let host = self.host else { return }
          let current = host.snapshot
          var valid =
            alert != nil && self.controllers[part.owner] === alert
            && current?.node(target.node).map {
              $0.generation == target.generation && $0.flags & SceneFlag.disabled == 0
            } == true && current?.inert(target.node) == false
          #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
            valid = valid && current?.authority?.same(as: captured.authority) == true
          #endif
          guard valid || self.allowsRetiredAlertHandler() else { return }
          #if DEVELOPMENT || ACCEPTANCE
            self.handlerPresentations.append(alert?.presentingViewController != nil)
          #endif
          let close = { [weak self, weak alert] (timing: AlertClose) in
            guard let self, let alert, self.controllers[part.owner] === alert else { return }
            self.close(part.owner, timing: timing)
          }
          _ = deliver(captured, close)
        }
        handlers[part.node] = handler
        let action = UIAlertAction(title: s.name(part.node), style: style) { [weak self] _ in
          handler { target, close in self?.deliverAlert(target, then: close) == true }
        }
        action.isEnabled = actionEnabled(part.node, in: s, host: host)
        identifierAction(part.node, action)
        alert.addAction(action)
      }
      #if FIELD
        let fieldID = s.subtree([id]).first { s.node($0)?.kind == SceneKind.field.rawValue }
        if let fieldID {
          alert.addTextField { host.adoptPromptField(fieldID, $0) }
        }
      #endif
      if r.kind == 2 {
        configurePopoverAnchor(for: alert, in: host, container: host)
      }
      return alert
    }
    let controller = r.kind == 1 ? SheetController() : UIViewController()
    let content = SceneContent()
    content.host = host
    content.tag = Int(id)
    content.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    if r.kind != 3 { content.backgroundColor = .systemBackground }
    content.accessibilityViewIsModal = r.kind == 1
    if r.kind == 1 { content.accessibilityLabel = s.name(id) }
    controller.view = content
    controller.modalPresentationStyle = r.kind == 3 ? .popover : .pageSheet
    if let sheet = controller as? SheetController {
      if let generation = s.node(id)?.generation {
        bindDialogOwner(host, sheet, id, generation)
      }
      configure(sheet, r)
    } else {
      controller.popoverPresentationController?.delegate = self
      configurePopoverAnchor(for: controller, in: host, container: host)
    }
    updatePreferredSize(controller, id, in: s)
    return controller
  }
  private func updatePreferredSize(_ controller: UIViewController, _ id: UInt32, in s: Snapshot) {
    let size =
      s.node(id).map { CGSize(width: CGFloat($0.width), height: CGFloat($0.height)) } ?? .zero
    if controller.preferredContentSize != size { controller.preferredContentSize = size }
  }
  // UIKit tracks a live source item. A clipped control needs its visible rect instead.
  private func configurePopoverAnchor(
    for controller: UIViewController, opener: SheetOpener? = nil, in host: SessionView,
    container: UIView
  ) {
    guard let popover = controller.popoverPresentationController else { return }
    if let anchor = opener?.view(in: host), anchor.window === container.window {
      var visible = anchor.bounds
      var wasClipped = false
      for view in sequence(first: anchor, next: \.superview) {
        if view.isHidden || view.alpha <= 0 || visible.isEmpty { break }
        if view.clipsToBounds || view is UIScrollView {
          let next = visible.intersection(view.bounds)
          if next != visible { wasClipped = true }
          visible = next
        }
        if view === container || view.superview == nil {
          let rect = view.convert(visible, to: container)
          let clipped = rect.intersection(container.bounds)
          if clipped.isEmpty { break }
          if clipped != rect { wasClipped = true }
          if !wasClipped {
            popover.sourceView = nil
            popover.sourceRect = .null
            popover.sourceItem = anchor
          } else {
            popover.sourceItem = nil
            popover.sourceView = container
            popover.sourceRect = clipped
          }
          popover.permittedArrowDirections = .any
          return
        }
        visible = view.convert(visible, to: view.superview)
      }
    }
    popover.sourceItem = nil
    popover.sourceView = container
    popover.sourceRect = CGRect(
      x: container.bounds.midX, y: container.bounds.midY, width: 1, height: 1)
    popover.permittedArrowDirections = []
  }
  func deliverAlert(_ target: NativeTarget, then close: @escaping (AlertClose) -> Void) -> Bool {
    guard let host else { return false }
    // UIKit dismisses before it invokes the alert action. Report that dismissal
    // after the activation in the input queue, including when its commit aborts.
    defer { close(.afterPostedTurn) }
    return host.nativeInput(target, .activate)
  }
  private func activeDialogIDs(in s: Snapshot) -> [UInt32] {
    #if NAVIGATION
      return s.all.filter { row($0) != nil && !s.inert($0) }
    #else
      return s.all.filter { row($0) != nil }
    #endif
  }
  func retainDepartingLayers(replaced: [UInt32], animated: Bool) {
    guard let host = host, let s = host.snapshot, !controllers.isEmpty else { return }
    let active = Set(activeDialogIDs(in: s)).subtracting(replaced)
    for (id, controller) in controllers where !active.contains(id) {
      guard let view = controller.viewIfLoaded, view is SceneContent,
        controller.presentingViewController != nil, view.window != nil,
        controller.isBeingDismissed || shouldAnimateTransition(animated, in: view)
      else { continue }
      host.departingLayers.insert(view.layer)
    }
  }
  func refresh(replaced: Set<UInt32>, reframed: Set<UInt32> = [], animated: Bool? = nil) {
    guard let host = host, let s = host.snapshot else { return }
    let ids = activeDialogIDs(in: s)
    handlers = handlers.filter { key, _ in
      let part: ExactSceneDialogPart? = s.row(key, .dialogpart)
      let live = part?.part == 4
      if !live { identifierAction(key, nil) }
      return live
    }
    reconcilePresented()
    let active = Set(ids).subtracting(replaced)
    let retired = Set(controllers.keys).subtracting(active)
    let order = retired.isEmpty ? [] : rawChain().map(\.0)
    let cascade = Array(order.drop(while: { !retired.contains($0) }).reversed())
    func attached(_ id: UInt32) -> Bool {
      guard let vc = controllers[id], vc.presentingViewController != nil else { return false }
      // A swipe can still cancel. Only a dismissal we own will retry it.
      return !vc.isBeingDismissed || !hasActiveDismiss(vc)
    }
    let closing = Set(cascade.filter { presented[$0] != nil && attached($0) })
    let lowestDismissed = cascade.last { retired.contains($0) && attached($0) }
    let clearRetiredContent: ([UIViewController]) -> Void = { list in
      for vc in list where vc.presentingViewController == nil {
        for subview in vc.viewIfLoaded?.subviews ?? [] { subview.removeFromSuperview() }
        for sublayer in vc.viewIfLoaded?.layer.sublayers ?? [] { sublayer.removeFromSuperlayer() }
      }
    }
    let inFlightDismissEpoch: (UIViewController) -> UInt64? = { vc in
      for ancestor in sequence(first: vc, next: \.presentingViewController)
      where ancestor.isBeingDismissed {
        if let entry = self.dismissEpochs[ObjectIdentifier(ancestor)],
          entry.ownsCloseTargets, entry.controller() === ancestor
        {
          return entry.epoch
        }
      }
      return nil
    }
    func removeRetired(_ id: UInt32, cascade: Bool) -> (UIViewController, Presentation?, UInt64?) {
      if pending?.1 == id {
        let seq = presented[id]?.seq ?? 0
        (pending, pendingCascaded) = (nil, nil)
        if seq > 0 { self.flushRetirements(above: seq) }
      }
      let epoch = cascade ? controllers[id].flatMap(inFlightDismissEpoch) : nil
      let controller = removeController(id)!
      removePendingShow(id)
      let target = detach(id, retiring: true)
      host.worked("dialog-retirement", id)
      return (controller, target, epoch)
    }
    var retiredContent: [UIViewController] = []
    var skippedDismissingChild = false
    for id in cascade {
      if !retired.contains(id) {
        if controllers[id].flatMap(inFlightDismissEpoch) != nil {
          skippedDismissingChild = true
          continue
        }
        if let pending, pending.1 == id {
          pendingCascaded = pending.0
          continue
        }
        retire(detach(id, retiring: true))
        continue
      }
      let (controller, target, epoch) = removeRetired(id, cascade: true)
      if closing.contains(id) { auditDialogDetached(host) }
      if controller.viewIfLoaded is SceneContent { retiredContent.append(controller) }
      if id == lowestDismissed {
        let toClear = retiredContent
        retiredContent.removeAll()
        retire(target)
        dismiss(id, controller, animated: animated) { _ in clearRetiredContent(toClear) }
      } else if let target, let epoch, skippedDismissingChild || id == cascade.first {
        deferredCloseTargets[ObjectIdentifier(controller)] = (epoch, target.shown)
      } else {
        retire(target)
      }
      actionShapes[id] = nil
    }
    for vc in retiredContent {
      if vc.presentingViewController == nil {
        clearRetiredContent([vc])
      } else {
        vc.transitionCoordinator?.animate(alongsideTransition: nil) { _ in
          DispatchQueue.main.async { clearRetiredContent([vc]) }
        }
      }
    }
    for id in retired.subtracting(cascade).sorted(by: {
      (presented[$0]?.seq ?? 0) > (presented[$1]?.seq ?? 0)
    }) {
      let (controller, dropped, _) = removeRetired(id, cascade: false)
      let toClear = controller.viewIfLoaded is SceneContent ? [controller] : []
      dismiss(id, controller, animated: animated) { _ in clearRetiredContent(toClear) }
      retire(dropped)
      actionShapes[id] = nil
    }
    flushRetirements()
    for id in ids {
      let isAlert = row(id)?.kind == 0 || row(id)?.kind == 2
      let actionParts = isAlert ? parts(id).filter { $0.part == 4 } : []
      let shape = actionParts.map {
        let structuralFlags = (s.node($0.node)?.flags ?? 0) & ~SceneFlag.disabled
        return
          "\($0.node):\(s.node($0.node)?.generation ?? 0):\(structuralFlags):\($0.style):\(s.name($0.node))"
      }
      if let old = actionShapes[id], old != shape {
        if controllers[id]?.presentingViewController != nil {
          host.refuse("open alert action list changed; close the alert before changing its actions")
          return
        }
        removeController(id)
      }
      let fresh = controllers[id] == nil
      if fresh {
        setController(id, make(id))
        actionShapes[id] = shape
      }
      if let held = presented[id]?.shown, let target = s.nativeTarget(id),
        target.target.generation == held.target.generation
      {
        presented[id]?.shown = target
      }
      if let root = host.views[id], let parent = parent(id), root.superview !== parent {
        #if NAVIGATION
          for (outlet, nav) in host.navigation where nav.view.isDescendant(of: root) {
            if let target = nav.view.superview, let owner = controllers[id], nav.parent !== owner {
              host.worked("navigation-insert", outlet)
              host.attachStack(nav, to: target, owner: owner)
            }
          }
        #endif
        root.removeFromSuperview()
        parent.addSubview(root)
        root.frame.origin = dialogOrigin(id, root.frame)
      }
      if let alert = controllers[id] as? UIAlertController {
        alert.title = text(id)
        alert.message = parts(id).filter {
          $0.part == 2 && s.node($0.node)?.kind == SceneKind.text.rawValue
        }.map { s.text($0.node) }.filter { !$0.isEmpty }.joined(separator: "\n")
        if alert.actions.count == actionParts.count {
          for (action, part) in zip(alert.actions, actionParts) {
            let enabled = actionEnabled(part.node, in: s, host: host)
            if action.isEnabled != enabled { action.isEnabled = enabled }
          }
        }
        DialogHost.scheduleAlertActionDeduplication(alert)
      } else if let sheet = controllers[id] as? SheetController, let r = row(id), r.kind == 1 {
        sheet.viewIfLoaded?.accessibilityLabel = s.name(id)
        if !fresh { configure(sheet, r, resized: reframed.contains(id)) }
      } else if let controller = controllers[id], let r = row(id), r.kind == 3, !fresh,
        reframed.contains(id), !controller.isBeingDismissed
      {
        updatePreferredSize(controller, id, in: s)
      }
      if fresh && row(id)?.commanded == 0 { show(id, animated: animated) }
    }
  }
  func retryPendingShows() {
    guard !drainingPendingShows else { return }
    drainingPendingShows = true
    defer { drainingPendingShows = false }
    while let id = pendingShowOrder.first {
      if let queued = pendingShows[id], host?.snapshot?.node(id)?.generation == queued.generation {
        show(id, animated: queued.animated, fromQueue: true)
        if pendingShowOrder.first == id { break }
      } else {
        removePendingShow(id)
      }
    }
  }
  func show(
    _ id: UInt32, invoker: UInt32? = nil, invokerGen: UInt32? = nil, animated: Bool? = nil,
    fromQueue: Bool = false
  ) {
    reconcilePresented()
    let requestedAnimated = animated ?? UIView.areAnimationsEnabled
    guard var controller = controllers[id],
      controller.presentingViewController == nil || isRetiring(controller)
        || presented[id] == nil,
      let host, let presentedTarget = host.snapshot?.nativeTarget(id)
    else {
      removePendingShow(id)
      return publishRetiredStack()
    }
    guard let owner = owner() else { return publishRetiredStack() }
    let opener: SheetOpener? = {
      if fromQueue { return pendingShows[id]?.opener }
      guard let invoker, let target = host.snapshot?.nativeTarget(invoker)?.target,
        invokerGen == nil || invokerGen == target.generation
      else { return nil }
      return controller is SheetController ? sheetOpener(host, target) : SheetOpener(target)
    }()
    func queueShow() {
      let generation = presentedTarget.target.generation
      if !fromQueue, let queued = pendingShows[id], queued.generation == generation {
        pendingShows[id] = (opener, generation, requestedAnimated, queued.seq)
        return
      }
      nextTransition += 1
      let seq = nextTransition
      if pendingShows[id] == nil { pendingShowOrder.append(id) }
      pendingShows[id] = (opener, generation, requestedAnimated, seq)
      retryPresentation(controller, from: owner) { [weak self] in
        if self?.pendingShows[id]?.seq == seq { self?.retryPendingShows() }
      }
    }
    let ready =
      owner.viewIfLoaded?.window != nil && !owner.isBeingPresented && !owner.isBeingDismissed
      && owner.presentedViewController == nil && controller.presentingViewController == nil
    let blockedByQueue = !fromQueue && !pendingShowOrder.isEmpty && pendingShowOrder.first != id
    guard !blockedByQueue, ready else {
      queueShow()
      if ready { retryPendingShows() }
      return
    }
    if controller is UIAlertController, let replacement = make(id) {
      setController(id, replacement)
      controller = replacement
    }
    waitingForRow = nil
    let dialog = row(id)
    // Dismissal can clear the modal flag and replace the presentation controller.
    if let sheet = controller as? SheetController, let dialog {
      sheet.opener = opener
      sheet.view.accessibilityViewIsModal = true
      configure(sheet, dialog)
    }
    if !(controller is UIAlertController) {
      controller.presentationController?.delegate = self
    }
    if dialog?.kind == 3, let s = host.snapshot {
      updatePreferredSize(controller, id, in: s)
    }
    if dialog?.kind == 2 || dialog?.kind == 3 {
      configurePopoverAnchor(
        for: controller, opener: opener, in: host, container: owner.viewIfLoaded ?? host)
    }
    controller.view.tag = Int(id)
    clearDismissEpoch(for: ObjectIdentifier(controller))
    let animate = shouldAnimateTransition(requestedAnimated, in: owner.viewIfLoaded)
    if dialog?.kind == 1 {
      withAnimationsEnabled(animate) {
        owner.present(controller, animated: animate) { [weak self, weak controller, weak owner] in
          guard let self, let controller, self.controllers[id] === controller,
            controller.presentingViewController != nil, !controller.isBeingDismissed
          else { return }
          self.focusSheet("show", controller.view)
          if let content = owner?.viewIfLoaded as? SceneContent {
            self.auditDialogInnerCover(content)
          }
        }
      }
    } else if let alert = controller as? UIAlertController {
      withAnimationsEnabled(animate) {
        owner.present(alert, animated: animate) { [weak alert] in
          if let alert { DialogHost.scheduleAlertActionDeduplication(alert) }
        }
      }
      DialogHost.scheduleAlertActionDeduplication(alert)
    } else {
      withAnimationsEnabled(animate) {
        owner.present(controller, animated: animate)
      }
    }
    if controller.presentingViewController != nil {
      removePendingShow(id)
      if pending?.1 == id { pendingCascaded = nil }
      nextSeq += 1
      presented[id] = (nextSeq, presentedTarget)
      reportStack()
      if !fromQueue && !pendingShowOrder.isEmpty { retryPendingShows() }
    } else {
      queueShow()
    }
  }
  private static func scheduleAlertActionDeduplication(_ alert: UIAlertController) {
    guard #available(iOS 17.0, *), alert.presentingViewController != nil, !alert.isBeingDismissed
    else { return }
    deduplicateAlertActionViews(alert)
    DispatchQueue.main.async { [weak alert] in
      if let alert, alert.presentingViewController != nil, !alert.isBeingDismissed {
        deduplicateAlertActionViews(alert)
      }
    }
  }
  /// On iOS 27 an alert action can have two nested buttons in the automation tree.
  /// Keep the accessible outer button and leave VoiceOver's hierarchy intact.
  @available(iOS 17.0, *)
  static func deduplicateAlertActionViews(_ alert: UIAlertController) {
    guard let root = alert.viewIfLoaded else { return }
    var pending = root.subviews
    while let sub = pending.popLast() {
      if sub is UITextInput { continue }
      if sub.isAccessibilityElement, sub.accessibilityTraits.contains(.button),
        onlyDuplicateButtons(in: sub)
      {
        sub.automationElements = []
        continue
      }
      pending.append(contentsOf: sub.subviews)
    }
  }
  private static func onlyDuplicateButtons(in button: UIView) -> Bool {
    let id = button.accessibilityIdentifier.flatMap { $0.isEmpty ? nil : $0 }
    let label = button.accessibilityLabel.flatMap { $0.isEmpty ? nil : $0 }
    guard id != nil || label != nil else { return false }
    var found = false
    var stack = button.subviews
    while let child = stack.popLast() {
      if child is UITextInput { return false }
      stack.append(contentsOf: child.subviews)
      guard child.accessibilityTraits.contains(.button) else { continue }
      if let id, let other = child.accessibilityIdentifier, !other.isEmpty {
        guard id == other else { return false }
      } else if label == nil || child.accessibilityLabel != label {
        return false
      }
      found = true
    }
    return found
  }
  func returnFocus(_ view: UIView?) { focusSheet("close", view) }
  private func focusSheet(_ phase: String, _ target: UIView?) {
    UIAccessibility.post(notification: .screenChanged, argument: target)
    auditDialogFocus(phase, target?.accessibilityLabel.map { [$0] } ?? [])
  }
  private func dismiss(
    _ id: UInt32, _ controller: UIViewController, throughPresenter: Bool = true,
    animated: Bool? = nil, closeMaxSeq: UInt64? = nil,
    attemptsLeft: Int = modalRetryLimit, epoch: UInt64? = nil,
    completed: ((UInt64) -> Void)? = nil
  ) {
    let controllerId = ObjectIdentifier(controller)
    let sheet = controller as? SheetController
    if let epoch, dismissEpochs[controllerId]?.epoch != epoch { return }
    func beginDismissal() -> UInt64 {
      clearDismissEpoch(for: controllerId)
      nextTransition &+= 1
      let epoch = nextTransition
      dismissEpochs[controllerId] = (
        epoch, { [weak controller] in controller }, closeMaxSeq != nil, closeMaxSeq ?? 0
      )
      return epoch
    }
    let activeEpoch = epoch ?? beginDismissal()
    var finished = false
    let finishOnce: @MainActor () -> Void = { [weak self, weak sheet] in
      guard !finished else { return }
      finished = true
      if self?.dismissEpochs[controllerId]?.epoch == activeEpoch {
        sheet?.opener = nil
        self?.dismissEpochs.removeValue(forKey: controllerId)
      }
      completed?(activeEpoch)
      if closeMaxSeq != nil { self?.releaseCloseTargets(activeEpoch) }
      self?.retryPendingShows()
      #if NAVIGATION
        self?.host?.presentWaitingModals()
      #endif
    }
    let requestedAnimated = animated ?? UIView.areAnimationsEnabled
    let dismisser = throughPresenter ? controller.presentingViewController : controller
    let isPresented: () -> Bool = {
      controller.presentingViewController != nil
        || (!throughPresenter && controller.presentedViewController != nil)
    }
    guard let dismisser, isPresented() else { return finishOnce() }
    if epoch == nil, let sheet { sheet.opener?.dismissing(sheet.view) }
    let chain = Array(sequence(first: controller, next: \.presentedViewController))
    let dismissing = chain.first(where: \.isBeingDismissed)
    func waitAndRetry(_ coordinator: UIViewControllerTransitionCoordinator?) {
      waitForTransitionRetry(
        coordinator: coordinator,
        attemptsLeft: attemptsLeft, operation: "dialog dismissal transition",
        onExhausted: {
          guard dismissEpochs[controllerId]?.epoch == activeEpoch else { return }
          guard isPresented() else { return finishOnce() }
          dismisser.dismiss(animated: false, completion: finishOnce)
          if isPresented() { finishOnce() }
        },
        retry: { [weak self, weak controller] in
          guard let self, self.dismissEpochs[controllerId]?.epoch == activeEpoch else { return }
          guard let controller else { return finishOnce() }
          self.dismiss(
            id, controller, throughPresenter: throughPresenter, animated: requestedAnimated,
            closeMaxSeq: closeMaxSeq, attemptsLeft: attemptsLeft - 1, epoch: activeEpoch,
            completed: completed)
        })
    }
    if dismisser.isBeingPresented || chain.contains(where: \.isBeingPresented)
      || dismissing != nil
    {
      let coordinator =
        dismissing?.transitionCoordinator ?? chain.compactMap(\.transitionCoordinator).first
        ?? dismisser.transitionCoordinator
      return waitAndRetry(coordinator)
    }
    let visibleView =
      chain.last(where: { $0.viewIfLoaded?.window != nil })?.viewIfLoaded ?? controller.viewIfLoaded
    let animate = shouldAnimateTransition(requestedAnimated, in: visibleView)
    if throughPresenter, let child = dismissCovers(chain, animated: animate) {
      return waitAndRetry(child.transitionCoordinator ?? controller.transitionCoordinator)
    }
    let presentation = nextSeq
    withAnimationsEnabled(animate) {
      dismisser.dismiss(animated: animate) { [weak self] in
        defer { finishOnce() }
        guard let self, let sheet, sheet.presentingViewController == nil,
          self.dismissEpochs[controllerId]?.epoch == activeEpoch
        else { return }
        guard let opener = sheet.opener else { return self.returnFocus(nil) }
        opener.restore(self, superseded: self.nextSeq != presentation || !self.pendingShows.isEmpty)
      }
    }
    if isPresented() && !controller.isBeingDismissed {
      waitAndRetry(controller.transitionCoordinator ?? dismisser.transitionCoordinator)
    }
  }
  func close(_ id: UInt32, timing: AlertClose = .immediate) {
    removePendingShow(id)
    guard let controller = controllers[id], !hasActiveDismiss(controller) else { return }
    let raw = rawChain()
    let start = raw.last?.0 == id ? raw.count - 1 : raw.firstIndex { $0.0 == id }
    if let start, raw.count > 1 || controller.presentedViewController != nil,
      controller.presentingViewController != nil, !controller.isBeingDismissed
    {
      let closing = raw[start...].reversed().map { ($0.0, $0.1, presented[$0.0]?.seq ?? 0) }
      let closeMaxSeq = closing.map(\.2).max() ?? 0
      return dismiss(id, controller, closeMaxSeq: closeMaxSeq) { [weak self] activeEpoch in
        guard let self else { return }
        // UIKit can retain a child's presenter after detaching both controllers.
        // Only the live presentation chain can still own that child's Close.
        let live = self.rawChain()
        let closed = closing.compactMap { node, controller, seq -> (UInt64, NativeTarget)? in
          guard !live.contains(where: { $0.1 === controller }) else { return nil }
          let key = ObjectIdentifier(controller)
          if let deferred = self.deferredCloseTargets[key], deferred.epoch == activeEpoch {
            self.deferredCloseTargets.removeValue(forKey: key)
            return (seq, deferred.target)
          }
          return self.presented[node]?.seq == seq ? self.detach(node) : nil
        }
        guard !closed.isEmpty else { return }
        self.reportStack()
        self.postClosedTargets(closed, timing: timing, barrierSeq: closeMaxSeq)
      }
    }
    let target = presented.removeValue(forKey: id)
    dismiss(id, controller, throughPresenter: controller.presentedViewController != nil)
    if let target {
      reportStack()
      postClosedTargets([target], timing: timing, barrierSeq: target.seq)
    }
  }

  private func postClosedTargets(
    _ targets: [(UInt64, NativeTarget)], timing: AlertClose, barrierSeq: UInt64 = 0
  ) {
    guard let host else { return }
    if timing == .afterPostedTurn {
      if barrierSeq > 0 { pendingPostedCloses.append(barrierSeq) }
      // The posted turn frees queue room before Close delivers the dismissed dialog's target.
      DispatchQueue.main.async { [weak self, weak host] in
        for (_, target) in targets { host?.nativeInput(target, .close) }
        if let self, barrierSeq > 0 {
          if let index = self.pendingPostedCloses.firstIndex(of: barrierSeq) {
            self.pendingPostedCloses.remove(at: index)
          }
          self.flushRetirements()
        }
      }
    } else {
      let barrier = closeBarrierSeq()
      for (seq, target) in targets {
        if barrier > seq {
          deferredRetirements.append((seq, target))
        } else {
          host.nativeInput(target, .close)
        }
      }
    }
  }
  @discardableResult func activate(_ id: UInt32) -> Bool {
    guard let host = host, let s = host.snapshot else { return false }
    let part: ExactSceneDialogPart? = s.row(id, .dialogpart)
    let invocation: ExactSceneInvocation? = s.row(id, .invocation)
    if let part, invocation == nil && row(part.owner) == nil { return false }
    guard part?.part == 4 || invocation != nil else { return false }
    if let part, part.part == 4, let owner = row(part.owner), owner.kind == 0 || owner.kind == 2 {
      handlers[id]? { [weak self] target, close in self?.deliverAlert(target, then: close) == true }
      return true
    }
    guard let captured = s.nativeTarget(id) else { return false }
    host.nativeInput(captured, .activate)
    if let i = invocation {
      switch i.command {
      case 1, 4: show(i.target, invoker: id)
      case 2, 5:
        removePendingShow(i.target)
        if controllers[i.target].map(isRetiring) != true { close(i.target) }
      case 3: requestClose(i.target)
      case 6:
        if pendingShows[i.target] != nil {
          removePendingShow(i.target)
        } else if controllers[i.target]?.presentingViewController == nil
          || controllers[i.target].map(isRetiring) == true
          || presented[i.target] == nil
        {
          show(i.target, invoker: id)
        } else {
          close(i.target)
        }
      default: host.refuse("unknown invoker command; regenerate scene")
      }
    }
    return true
  }
  func requestClose(_ node: UInt32) {
    reconcilePresented(report: true)
    guard let target = presented[node]?.shown, pending == nil else { return }
    let id = target.target.node
    guard row(id)?.closedby != 0, controllers[id].map(isRetiring) != true else { return }
    let next = request + 1
    guard host?.nativeInput(target, .requestclose, request: next) == true else { return }
    request = next
    pending = (next, id)
    pendingCascaded = nil
    DispatchQueue.main.async { [weak self] in self?.completeRequest(next) }
  }
  private func retire(_ item: Presentation?) {
    guard let (seq, target) = item else { return }
    let barrier = closeBarrierSeq()
    guard pending != nil || (barrier > 0 && seq <= barrier) else { return postRetirement(target) }
    host?.worked("dialog-retirement-deferred", target.target.node)
    deferredRetirements.append((seq, target))
  }
  private func postRetirement(_ captured: NativeTarget) {
    guard let host else { return }
    host.worked("dialog-retirement-post", captured.target.node)
    #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
      // A retained generation can still receive Close after the publication advances.
      let address = captured.target
      guard host.snapshot?.node(address.node)?.generation == address.generation,
        host.snapshot?.inert(address.node) == false
      else { return }
    #endif
    host.nativeInput(captured, .close, reportError: false)
  }
  private func flushRetirements(above minSeq: UInt64 = 0) {
    guard pending == nil, !deferredRetirements.isEmpty else { return }
    let floor = max(minSeq, closeBarrierSeq())
    let ready = floor == 0 ? deferredRetirements : deferredRetirements.filter { $0.0 > floor }
    deferredRetirements.removeAll { floor == 0 || $0.0 > floor }
    for (_, target) in ready.sorted(by: { $0.0 > $1.0 })
    where presented[target.target.node]?.shown.target.generation != target.target.generation {
      postRetirement(target)
    }
  }
  func resetRequests() {
    waitingForRow = nil
    (pending, pendingCascaded) = (nil, nil)
    (pendingShows, pendingShowOrder, deferredRetirements) = ([:], [], [])
    deferredCloseTargets.removeAll()
    pendingPostedCloses.removeAll()
    #if DIALOG_COMMANDS
      retiredPresentation = false
    #endif
  }
  func dispose() {
    resetRequests()
    (handlers, actionShapes, presented) = ([:], [:], [:])
    clearIdentifierActions()
    let active = Array(controllers.values) + dismissEpochs.values.compactMap { $0.controller() }
    (controllers, controllerIDs, dismissEpochs) = ([:], [:], [:])
    dismissDetached(active)
  }
  private func completeRequest(_ completed: UInt64) {
    guard let (request, id) = pending, request == completed else { return }
    let answer = decision(request, id)
    let cascaded = pendingCascaded == completed
    let pendingSeq = presented[id]?.seq ?? 0
    (pending, pendingCascaded) = (nil, nil)
    defer { flushRetirements() }
    guard host != nil else { return }
    if cascaded
      || controllers[id].map({ $0.presentingViewController == nil && !$0.isBeingDismissed }) == true
    {
      if pendingSeq > 0 { flushRetirements(above: pendingSeq) }
      guard let target = detach(id) else { return }
      let held = pendingSeq <= closeBarrierSeq()
      let waitsForDismissal = held && dismissBarrierSeq() >= pendingSeq
      if waitsForDismissal { noteRetiredPresentation() } else { reportStack() }
      if held { return retire(target) }
      return postClosedTargets([target], timing: .immediate, barrierSeq: pendingSeq)
    }
    if pendingSeq > 0 { flushRetirements(above: pendingSeq) }
    guard let answer, answer.generation == presented[id]?.shown.target.generation else { return }
    if answer.allowed != 0 { close(id) }
  }
  private func decision(_ request: UInt64, _ node: UInt32) -> ExactSceneNativeDecision? {
    var answer = ExactSceneNativeDecision()
    guard let raw = host?.session, exact_session_native_decision(raw, &answer) else { return nil }
    return answer.request == request && answer.node == node ? answer : nil
  }
  func adaptivePresentationStyle(
    for controller: UIPresentationController, traitCollection: UITraitCollection
  ) -> UIModalPresentationStyle {
    // Veto adaptation so popovers stay popovers in compact widths and avoid recursing
    // through `controller.adaptivePresentationStyle(for:)` back into this delegate
    .none
  }

  func presentationControllerShouldDismiss(_: UIPresentationController) -> Bool { false }
  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    reconcilePresented(report: true)
  }
  func presentationControllerDidAttemptToDismiss(_ presentation: UIPresentationController) {
    let key = ObjectIdentifier(presentation.presentedViewController)
    if let id = controllerIDs[key] { requestClose(id) }
  }
  #if DEVELOPMENT || ACCEPTANCE
    func texts(_ id: UInt32) -> [String]? {
      if let alert = controllers[id] as? UIAlertController {
        guard alert.presentingViewController != nil else { return [] }
        return [alert.title, alert.message].compactMap { $0 }.filter { !$0.isEmpty }
          + alert.actions.compactMap { $0.title }
      }
      guard let part: ExactSceneDialogPart = host?.snapshot?.row(id, .dialogpart),
        let alert = controllers[part.owner] as? UIAlertController
      else { return nil }
      guard alert.presentingViewController != nil else { return [] }
      let actions = parts(part.owner).filter { $0.part == 4 }
      guard let index = actions.firstIndex(where: { $0.node == id }) else { return nil }
      return index < alert.actions.count ? [alert.actions[index].title ?? ""] : nil
    }
    func press(_ id: UInt32, deliver: AlertDelivery? = nil, finished: @escaping () -> Void = {})
      throws -> Bool
    {
      guard let host = host, let part: ExactSceneDialogPart = host.snapshot?.row(id, .dialogpart),
        part.part == 4,
        let controller = controllers[part.owner], controller.presentingViewController != nil,
        owner() === controller
      else { return false }
      guard controller is UIAlertController else { return false }
      guard host.snapshot?.node(id).map({ $0.flags & SceneFlag.disabled == 0 }) == true,
        let handler = handlers[id]
      else {
        throw NSError(
          domain: "alert action is disabled or retired; inspect the presented action", code: 1)
      }
      let action = { [weak self] in
        handler(deliver ?? { target, close in self?.deliverAlert(target, then: close) == true })
        finished()
      }
      controller.dismiss(animated: false, completion: action)
      return true
    }
  #endif
}
@MainActor @inline(__always)
func retainDepartingDialogLayers(_ view: SessionView, replaced: [UInt32], animated: Bool) {
  view.dialogues.retainDepartingLayers(replaced: replaced, animated: animated)
}

@MainActor private func bindDialogOwner(
  _: some UIView, _: DialogHost.SheetController, _: UInt32, _: UInt32
) {}

@MainActor class SheetOpener {
  let mount: ExactSceneTarget
  init(_ mount: ExactSceneTarget) { self.mount = mount }
  func view(in host: SessionView) -> UIView? {
    guard host.snapshot?.node(mount.node)?.generation == mount.generation else { return nil }
    guard let view = host.views[mount.node], view.window != nil else { return nil }
    return view
  }
  func dismissing(_: UIView) {}
  func restore(_ dialogs: DialogHost, superseded: Bool = false) {
    dialogs.returnFocus(dialogs.host.flatMap(view))
  }
}

@MainActor private func sheetOpener(_: some UIView, _ target: ExactSceneTarget) -> SheetOpener {
  SheetOpener(target)
}
