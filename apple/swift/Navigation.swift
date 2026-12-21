import UIKit

extension SessionView: UINavigationControllerDelegate, UISheetPresentationControllerDelegate {
  /// The first stack in scene order sets the viewport. Outlet IDs carry no order.
  var viewportOutlet: UInt32? {
    if navigation.count < 2 { return navigation.keys.first }
    guard let scene = snapshot else { return nil }
    let placed = navigation.keys.compactMap { id in scene.place(id).map { ($0, id) } }
    return placed.min { $0.0 < $1.0 }?.1
  }
  func presentedEntries(_ entries: [ExactSceneEntry]) -> [ExactSceneEntry] {
    #if NATIVE_HINTS
      if entries.contains(where: { $0.presented_stack != 0 }) {
        return entries.filter { $0.presented_stack != 0 }
      }
    #endif
    return entries
  }
  func entryGroups() -> [UInt32: [ExactSceneEntry]] {
    var outlet: UInt32 = 0
    var groups: [UInt32: [ExactSceneEntry]] = [:]
    for entry in presentedEntries(snapshot?.entries ?? []) {
      #if NATIVE_HINTS
        guard entry.outlet != 0 else { continue }
        outlet = entry.outlet
      #else
        if entry.node != 0 { outlet = entry.outlet }
      #endif
      if entry.column != 3 && entry.modal_group == 0 {
        groups[outlet, default: []].append(entry)
      }
    }
    return groups
  }
  typealias ModalGroup = (
    group: UInt32, outlet: UInt32, presentation: ScenePresentation, entries: [ExactSceneEntry]
  )
  func modalEntryGroups() -> [ModalGroup] {
    let entries = snapshot?.entries ?? []
    var grouped: [UInt32: [ExactSceneEntry]] = [:]
    var order: [UInt32] = []
    let outlet = entries.last { $0.node != 0 }?.outlet ?? 0
    for entry in presentedEntries(entries) where entry.modal_group != 0 {
      if grouped[entry.modal_group] == nil { order.append(entry.modal_group) }
      grouped[entry.modal_group, default: []].append(entry)
    }
    return order.compactMap { group in
      guard let rows = grouped[group], let root = rows.first else { return nil }
      let pres = ScenePresentation(rawValue: root.presentation) ?? .sheet
      let resolvedOutlet = root.outlet != 0 ? root.outlet : outlet
      return (group: group, outlet: resolvedOutlet, presentation: pres, entries: rows)
    }
  }
  private var activeTransitionView: UIView? {
    guard !isHidden else { return nil }
    if window != nil { return self }
    if let view = modals.windowedView { return view }
    guard let first = hostViewController()?.presentedViewController else { return nil }
    return Array(sequence(first: first, next: \.presentedViewController))
      .last { $0.viewIfLoaded?.window != nil && $0.viewIfLoaded?.isHidden == false }?
      .viewIfLoaded
  }
  private func clearModalInteractiveState(_ group: UInt32, _ nav: UINavigationController) {
    let id = ObjectIdentifier(nav)
    postedPops[id] = nil
    (interactiveDivergedNavs[id], interactiveChromeCoords[id]) = (nil, nil)
    if modals.navigation[group] == nil || modals.navigation[group] === nav {
      (interactiveReconcileModals[group], pendingModalBarHidden[group]) = (nil, nil)
      modals.dismissalOwners.removeValue(forKey: group)
    }
  }
  private static let placeholderVisitBit: UInt64 = 1 << 63

  var backGuardsActive: Bool {
    #if BACK_GUARDS && RESIDENT
      return usesBackGuards
    #elseif BACK_GUARDS
      return true
    #else
      return false
    #endif
  }
  func makePrimaryNavigationController(outlet: UInt32) -> UINavigationController {
    let nav = makeNavigationController(outlet: outlet)
    nav.delegate = self
    return nav
  }
  private func clearOutletTransitions(_ outlet: UInt32, _ nav: UINavigationController) {
    let id = ObjectIdentifier(nav)
    pendingPops[outlet] = nil
    pendingBarHidden[outlet] = nil
    interactiveReconcileOutlets[outlet] = nil
    postedPops[id] = nil
    interactiveDivergedNavs.removeValue(forKey: id)
    interactiveChromeCoords[id] = nil
  }
  func switchPrimaryNavigation(outlet: UInt32, to nav: UINavigationController) {
    if let previous = navigation.updateValue(nav, forKey: outlet), previous !== nav {
      clearOutletTransitions(outlet, previous)
    }
  }
  func makeNavigationController(outlet: UInt32) -> UINavigationController {
    #if BACK_GUARDS
      if backGuardsActive { return GuardedNavigationController(outlet: outlet) }
    #endif
    return UINavigationController()
  }
  func entriesForPop(_ outlet: UInt32, column: UInt32? = nil) -> [ExactSceneEntry] {
    (entryGroups()[outlet] ?? []).filter {
      $0.visit < Self.placeholderVisitBit && (column == nil || column == $0.column)
    }
  }
  func entryContent(_ entry: ExactSceneEntry) -> CGRect {
    #if NAV_CHROME
      return chromeRect(entry)
    #else
      let nav =
        entry.column > 0 ? splitColumnNav(entry.outlet, entry.column) : navigation[entry.outlet]
      let page = controllers[entry.visit] ?? nav?.topViewController
      // A freshly covered entry has no bounds until UIKit presents it.
      let front = page?.navigationController?.topViewController?.viewIfLoaded
      let guide = page?.view.bounds.isEmpty == true ? front ?? page?.view : page?.view
      return guide?.safeAreaLayoutGuide.layoutFrame ?? bounds
    #endif
  }
  private func recordStackChange(_ outlet: UInt32) {
    #if NATIVE_HINTS && DEVELOPMENT
      worked("navigation-stack", outlet)
    #endif
  }
  func presentEntries(animatePush: Bool = false) throws {
    guard let snapshot = snapshot else { return }
    let entries = snapshot.entries
    #if BACK_GUARDS && DEVELOPMENT
      if backGuardsActive { worked("back-guard-stack", 0) }
    #endif
    #if NATIVE_HINTS
      // A realised visit can keep content while its stack is off screen.
      for entry in entries
      where entry.node != 0 && entry.presented_stack == 0 && controllers[entry.visit] == nil {
        _ = modalEntryController(entry)
      }
    #endif
    installing = true
    defer { installing = false }
    let animateTransitions = shouldAnimateTransition(
      animatePush, in: activeTransitionView, wholeOrInitial: snapshot.header.whole != 0)
    var desiredModals = modalEntryGroups()
    let desiredModalGroups = Set(desiredModals.map(\.group))
    let liveVisits = Set(entries.map(\.visit))
    retireModals(keeping: desiredModalGroups, liveVisits: liveVisits, animated: animateTransitions)
    let groups = entryGroups()
    var stacks: [UInt32: [UIViewController]] = [:]
    for (outlet, group) in groups {
      prepareTabStack(self, outlet, group)
      stacks[outlet] = group.map(modalEntryController)
    }
    // Decide before retiring visits. A replacement can look like a push after removal.
    let mainUncovered =
      desiredModals.isEmpty && hostViewController()?.presentedViewController == nil
    var pushes = Set<UInt32>()
    var deferred = Set<UInt32>()
    for (outlet, stack) in stacks where stack.contains(where: modals.holdsRetiringController) {
      deferred.insert(outlet)
      modals.needsEntryReconcile = true
    }
    for (outlet, nav) in navigation {
      if deferred.contains(outlet) { continue }
      if let coordinator = nav.transitionCoordinator, isInteractiveTransition(coordinator) {
        deferred.insert(outlet)
        let desiredStack =
          splitColumnCount(outlet) > 1
          ? (groups[outlet] ?? []).filter { $0.column == 0 }.compactMap { controllers[$0.visit] }
          : (stacks[outlet] ?? [])
        recordInteractiveDeferral(
          nav: nav, desiredStack: desiredStack, key: outlet, modal: false,
          modalTopmost: desiredModals.isEmpty, coordinator: coordinator)
        continue
      }
      if let stack = stacks[outlet], let top = nav.topViewController {
        let animated =
          animateTransitions && mainUncovered && splitColumnCount(outlet) <= 1
          && settledTop(nav) === top
        let guarded = guardsPop(top) && nav.viewIfLoaded?.window != nil
        if guarded || animated, stagePop(stack, on: nav, from: top, outlet: outlet) {
          if guarded { worked("back-pop-staged", outlet) }
          recordStackChange(outlet)
          continue
        }
        if animated, singlePush(stack, on: nav) != nil {
          pushes.insert(outlet)
          continue
        }
      }
      let retained = nav.viewControllers.filter { c in
        stacks[outlet]?.contains(where: { $0 === c }) == true
      }
      if retained != nav.viewControllers {
        recordStackChange(outlet)
        nav.setViewControllers(retained, animated: false)
      }
    }
    for outlet in Array(navigation.keys) where stacks[outlet] == nil {
      teardownSplitColumns(outlet)
      let nav = navigation.removeValue(forKey: outlet)!
      clearOutletTransitions(outlet, nav)
      #if ROUTED_PAINT
        navigationAncestors.removeValue(forKey: outlet)
      #endif
      worked("navigation-remove", outlet)
      nav.willMove(toParent: nil)
      nav.view.removeFromSuperview()
      nav.removeFromParent()
    }
    for (outlet, stack) in stacks.sorted(by: {
      (snapshot.all.firstIndex(of: $0.key) ?? 0) < (snapshot.all.firstIndex(of: $1.key) ?? 0)
    }) {
      let nav = navigation[outlet] ?? makePrimaryNavigationController(outlet: outlet)
      if navigation[outlet] == nil {
        hostViewController()?.addChild(nav)
        worked("navigation-insert", outlet)
        addSubview(nav.view)
        nav.view.frame = bounds
        nav.didMove(toParent: nav.parent)
        navigation[outlet] = nav
      }
      if pendingPops[outlet] != nil || deferred.contains(outlet) { continue }
      let group = groups[outlet] ?? []
      if syncSplitColumns(
        outlet, group, animatePush: animateTransitions && mainUncovered,
        { self.modalEntryController($0) }, makeNavigationController)
      {
        continue
      }
      if nav.viewControllers != stack {
        recordStackChange(outlet)
        if pushes.contains(outlet), let destination = stack.last {
          pushAnimated(destination, group.last, on: nav)
          continue
        }
        installStack(stack, on: nav, entries: group)
      }
      nav.view.layoutIfNeeded()
    }
    layoutEntries()
    if let visit = syncInspector(self, entries) {
      desiredModals.removeAll { $0.entries.first?.visit == visit }
    }
    presentModals(desiredModals, animateTransitions: animateTransitions)
    publishWindowActivity()
    drainWindowIntents()
    for visit in Array(controllers.keys) where !liveVisits.contains(visit) {
      controllers.removeValue(forKey: visit)
    }
  }
  func hostViewController(for view: UIView? = nil) -> UIViewController? {
    var responder: UIResponder? = view ?? self
    while responder != nil && !(responder is UIViewController) { responder = responder?.next }
    return responder as? UIViewController
  }
  func modalEntryController(_ entry: ExactSceneEntry) -> UIViewController {
    if let existing = controllers[entry.visit] {
      existing.view.tag = Int(entry.node)
      return existing
    }
    let modalController = UIViewController()
    let content = SceneContent()
    content.host = self
    content.tag = Int(entry.node)
    content.backgroundColor = .systemBackground
    modalController.view = content
    controllers[entry.visit] = modalController
    return modalController
  }
  /// The controller the first modal group is presented from: the host, or the topmost
  /// controller above it that is no modal group, not retiring, and not being dismissed.
  private func modalPresenter() -> UIViewController? {
    var presenter = hostViewController()
    while let next = presenter?.presentedViewController, !next.isBeingDismissed,
      modals.group(of: next) == nil, !modals.isRetiring(next)
    {
      if retiringDialog(next) { break }
      presenter = next
    }
    return presenter
  }
  func settledTop(_ nav: UINavigationController) -> UIViewController? {
    guard let current = nav.topViewController, current.viewIfLoaded?.window != nil,
      !nav.view.isHidden, nav.visibleViewController === current, nav.transitionCoordinator == nil
    else { return nil }
    return current
  }

  func stagePop(
    _ stack: [UIViewController], on nav: UINavigationController, from current: UIViewController,
    outlet: UInt32
  ) -> Bool {
    guard let destination = stack.last, let layer = current.viewIfLoaded?.layer,
      departingLayers.contains(layer), nav.viewControllers.dropLast().elementsEqual(stack)
    else { return false }
    pendingPops[outlet] = destination
    return true
  }

  func installStack(
    _ stack: [UIViewController], on nav: UINavigationController,
    entries: @autoclosure () -> [ExactSceneEntry]
  ) {
    // Placement reads the first controller’s safe area before bar items are installed.
    if nav.topViewController == nil, hidesNavigationBar(self, entries()) {
      nav.isNavigationBarHidden = true
    }
    nav.setViewControllers(stack, animated: false)
  }

  func columnStack(
    _ stack: [UIViewController], on nav: UINavigationController, column: UInt32
  ) -> [UIViewController] {
    column == 1 ? searchDetailStack(nav, stack) ?? stack : stack
  }

  func singlePush(_ stack: [UIViewController], on nav: UINavigationController) -> UIViewController?
  {
    let previous = nav.viewControllers
    guard stack.count == previous.count + 1, let destination = stack.last,
      destination.parent == nil, stack.dropLast().elementsEqual(previous)
    else { return nil }
    return destination
  }

  func pushAnimated(
    _ destination: UIViewController, _ entry: ExactSceneEntry?, on nav: UINavigationController
  ) {
    withAnimationsEnabled {
      #if NAV_CHROME
        pushWithChrome(destination, entry, on: nav)
      #else
        nav.pushViewController(destination, animated: true)
      #endif
      // UIKit starts the push during layout. Restoring suppression first cuts to the destination.
      nav.view.layoutIfNeeded()
    }
  }
  private func transitionAwaitsBack(
    _ nav: UINavigationController?, from: UIViewController?, to: UIViewController?,
    entries: [ExactSceneEntry]? = nil
  ) -> Bool {
    guard let nav, let from, let to, nav.topViewController === to,
      let entries = entries ?? popStack(nav)?.1, let top = entries.last,
      let previous = entries.dropLast().last
    else { return false }
    return controllers[top.visit] === from && controllers[previous.visit] === to
  }
  private func recordInteractiveDeferral(
    nav: UINavigationController, desiredStack: [UIViewController], key: UInt32, modal: Bool,
    modalTopmost: Bool, coordinator: UIViewControllerTransitionCoordinator
  ) {
    let navId = ObjectIdentifier(nav)
    let coordId = ObjectIdentifier(coordinator)
    var before = nav.viewControllers
    if let from = coordinator.viewController(forKey: .from),
      !before.contains(where: { $0 === from })
    {
      before.append(from)
    }
    interactiveDivergedNavs[navId] = modalTopmost && desiredStack == before ? nil : coordId
    let pending =
      modal ? \SessionView.interactiveReconcileModals : \SessionView.interactiveReconcileOutlets
    guard self[keyPath: pending][key] != coordId else { return }
    self[keyPath: pending][key] = coordId
    awaitInteractiveCoordinator(
      coordinator, on: nav,
      isActive: { [weak self] in self?[keyPath: pending][key] == coordId },
      completion: { [weak self] cancelled, from, to in
        guard let self, self[keyPath: pending][key] == coordId else { return }
        self[keyPath: pending][key] = nil
        let current = modal ? self.modals.navigation[key] : self.navigation[key]
        let id = current.map(ObjectIdentifier.init)
        let diverged = id.flatMap { self.interactiveDivergedNavs[$0] } == coordId
        if diverged, let id { self.interactiveDivergedNavs[id] = nil }
        guard self.snapshot != nil, !self.installing else { return }
        if !diverged, !cancelled, self.transitionAwaitsBack(current, from: from, to: to) {
          return
        }
        if let id, self.interactiveChromeCoords[id] == coordId {
          self.interactiveChromeCoords[id] = nil
        }
        self[keyPath: self.pendingBar(modal)][key] = nil
        self.reconcileEntriesWithoutAnimation()
      })
  }
  private func pendingBar(_ modal: Bool) -> ReferenceWritableKeyPath<SessionView, [UInt32: Bool]> {
    modal ? \.pendingModalBarHidden : \.pendingBarHidden
  }
  private func reconcileEntriesWithoutAnimation() {
    UIView.performWithoutAnimation {
      try? presentEntries(animatePush: false)
      #if BACK_GUARDS
        if backGuardsActive, let entries = snapshot?.entries {
          entries.withUnsafeBufferPointer { applyBackGuards($0) }
        }
      #endif
      #if NAV_CHROME
        applyNavigationChrome(changed: true, coverage: [])
      #endif
    }
  }
  fileprivate func deferBarHidden(_ hidden: Bool, key: UInt32, modal: Bool) -> Bool {
    let pending = modal ? pendingModalPops.contains(key) : pendingPops[key] != nil
    let nav = modal ? modals.navigation[key] : navigation[key]
    let coordinator = pending ? nil : nav?.transitionCoordinator
    // A native Back tap can also overlap a revision that still names the departing page.
    guard
      pending || isInteractiveTransition(coordinator)
        || transitionAwaitsBack(
          nav, from: coordinator?.viewController(forKey: .from),
          to: coordinator?.viewController(forKey: .to))
    else { return false }
    self[keyPath: pendingBar(modal)][key] = hidden
    if let nav, let coordinator {
      scheduleInteractiveChromeApply(key: key, modal: modal, nav: nav, coordinator: coordinator)
    }
    return true
  }
  private func scheduleInteractiveChromeApply(
    key: UInt32, modal: Bool, nav: UINavigationController,
    coordinator: UIViewControllerTransitionCoordinator
  ) {
    let navId = ObjectIdentifier(nav)
    let coordId = ObjectIdentifier(coordinator)
    guard interactiveChromeCoords[navId] != coordId else { return }
    interactiveChromeCoords[navId] = coordId
    awaitInteractiveCoordinator(
      coordinator, on: nav,
      isActive: { [weak self] in self?.interactiveChromeCoords[navId] == coordId },
      completion: { [weak self, weak nav] cancelled, from, _ in
        guard let self, interactiveChromeCoords[navId] == coordId else { return }
        interactiveChromeCoords[navId] = nil
        let pending = pendingBar(modal)
        guard let nav, (modal ? modals.navigation[key] : navigation[key]) === nav else {
          self[keyPath: pending][key] = nil
          return
        }
        if let active = nav.transitionCoordinator, isInteractiveTransition(active) {
          scheduleInteractiveChromeApply(key: key, modal: modal, nav: nav, coordinator: active)
          return
        }
        guard let hidden = self[keyPath: pending].removeValue(forKey: key),
          let scene = snapshot, !installing
        else { return }
        // A presentation can lend multiple stacks its coordinator. Resume only its registered bar.
        let current =
          modal
          ? modalEntryGroups().first { $0.group == key }?.entries
          : primaryPopEntries(key)
        // A completed Back can still be waiting on the route revision.
        guard let entries = current, let top = entries.last, let owner = controllers[top.visit],
          owner === nav.topViewController
        else { return }
        UIView.performWithoutAnimation {
          #if NAV_CHROME
            self.applyBar(nav, entries, scene, column: !modal) {
              self.deferBarHidden($0, key: key, modal: modal)
            }
            if modal { scheduleModalBoundsSyncHook(self) }
          #else
            if cancelled || from == nil || nav.topViewController === from,
              nav.isNavigationBarHidden != hidden
            {
              nav.setNavigationBarHidden(hidden, animated: false)
              nav.view.layoutIfNeeded()
            }
          #endif
        }
      })
  }
  private func presentedAlone(_ nav: UINavigationController) -> Bool {
    nav.presentingViewController != nil && nav.presentedViewController == nil
      && !nav.isBeingPresented && !nav.isBeingDismissed
  }
  private func presentModals(_ desired: [ModalGroup], animateTransitions: Bool = false) {
    // A sheet drag owns the registered visit until UIKit completes or
    // cancels it. Retrying here would lose the dismissal delegate's group.
    if desired.contains(where: { item in
      guard let nav = modals.navigation[item.group] else { return false }
      return nav.isBeingDismissed && modals.dismissalOwners[item.group] != nil
        || (item.presentation == .inspector && nav.transitionCoordinator?.isInteractive == true)
    }) {
      return
    }
    // UIKit fixes the presentation style at presentation time. Rebuild the
    // affected chain on a size class change, retaining its visit controllers.
    var desiredGroups = Set<UInt32>()
    for item in desired {
      if let nav = modals.navigation[item.group],
        (nav.modalPresentationStyle == .fullScreen || nav.modalPresentationStyle == .overFullScreen)
          != (item.presentation == .fullscreen)
      {
        if nav.transitionCoordinator?.isInteractive == true { return }
        break
      }
      desiredGroups.insert(item.group)
    }
    let liveVisits = Set((snapshot?.entries ?? []).map(\.visit))
    retireModals(keeping: desiredGroups, liveVisits: liveVisits, animated: animateTransitions)
    let pages = desired.lazy.flatMap(\.entries).compactMap { self.controllers[$0.visit] }
    if pages.contains(where: modals.holdsRetiringController) {
      modals.needsEntryReconcile = true
      return
    }
    let make = { (index: Int, registered: UINavigationController?) -> UINavigationController in
      let item = desired[index]
      let stack = item.entries.map { self.modalEntryController($0) }
      let nav =
        registered ?? makeSystemBarStack(self, item.outlet)
        ?? self.makeNavigationController(outlet: item.outlet)
      nav.delegate = self
      if let coordinator = nav.transitionCoordinator, self.isInteractiveTransition(coordinator) {
        self.recordInteractiveDeferral(
          nav: nav, desiredStack: stack, key: item.group, modal: true,
          modalTopmost: index == desired.count - 1, coordinator: coordinator)
      } else if nav.viewControllers != stack {
        let visible =
          registered != nil && index == desired.count - 1
          && self.presentedAlone(nav) && nav.viewIfLoaded?.window != nil
        let current = visible ? self.settledTop(nav) : nil
        if animateTransitions, current != nil, let destination = self.singlePush(stack, on: nav) {
          self.pushAnimated(destination, item.entries.last, on: nav)
        } else if let current, animateTransitions || self.guardsPop(current),
          !stack.isEmpty, let layer = current.viewIfLoaded?.layer,
          self.departingLayers.contains(layer), nav.viewControllers.dropLast().elementsEqual(stack)
        {
          self.pendingModalPops.insert(item.group)
        } else {
          nav.setViewControllers(stack, animated: false)
        }
      }
      nav.isModalInPresentation = item.entries.contains { $0.backGuarded }
      switch item.presentation {
      case .fullscreen:
        if registered == nil {
          // UIKit removes the presenting view for fullScreen. The route paints
          // its own scrim, so the controller behind that paint must stay clear.
          let overlay = item.entries.first.map { needsFullscreenBackdrop(self, $0.node) } ?? false
          nav.modalPresentationStyle = overlay ? .overFullScreen : .fullScreen
          if overlay, let content = stack.first?.view {
            content.backgroundColor = .clear
            content.isOpaque = false
          }
        }
      default:
        if registered == nil, let root = item.entries.first {
          nav.modalPresentationStyle = routeSheetStyle(self, root.route)
          if let sheet = nav.sheetPresentationController {
            configureSheetDetents(
              sheet, overrideDetents: self.routeDetents[root.route],
              declared: { self.declaredRouteDetents(root.route, visit: root.visit) },
              declaredInitial: {
                requestedSheetStop(self, root) ?? routeInitialDetent(self, root.route)
              })
            if self.routeDetents[root.route] == nil { routeSheetOptions(self, root, sheet) }
          }
        }
      }
      nav.presentationController?.delegate = self
      return nav
    }
    modals.present(
      desired.map { (group: $0.group, outlet: $0.outlet) }, above: modalPresenter(),
      animated: animateTransitions, make: make,
      onDisplaced: { [weak self] group, nav in self?.clearModalInteractiveState(group, nav) },
      onSettled: { [weak self] in self?.retryPendingDialogs() },
      retry: { [weak self] in self?.presentWaitingModals() })
    scheduleModalBoundsSyncHook(self)
    for item in desired where item.presentation != .fullscreen {
      if let coordinator = modals.navigation[item.group]?.transitionCoordinator,
        coordinator.isAnimated
      {
        coordinator.animate(alongsideTransition: nil) { [weak self] _ in
          if let self { scheduleModalBoundsSyncHook(self) }
        }
      }
    }
  }
  private func changedModalSize(_ entry: ExactSceneEntry) -> CGSize? {
    let size = entryContent(entry).size
    guard size.width.isFinite, size.height.isFinite, size.width > 0, size.height > 0,
      modals.reportedBounds[entry.modal_group] != size
    else { return nil }
    return size
  }
  func sceneContentDidLayout(_ content: SceneContent) {
    guard let entry = entryByNode[UInt32(clamping: content.tag)], entry.modal_group != 0,
      entry.presentation != ScenePresentation.fullscreen.rawValue,
      modals.navigation[entry.modal_group] != nil, changedModalSize(entry) != nil
    else { return }
    scheduleModalBoundsSyncHook(self)
  }
  func sheetPresentationControllerDidChangeSelectedDetentIdentifier(
    _ sheetPresentationController: UISheetPresentationController
  ) {
    if modalGroup(for: sheetPresentationController) != nil { scheduleModalBoundsSyncHook(self) }
  }
  func scheduleModalBoundsSync() {
    guard !modals.navigation.isEmpty, !modals.boundsUpdatePending else { return }
    modals.boundsUpdatePending = true
    DispatchQueue.main.async { [weak self] in
      guard let self else { return }
      self.modals.boundsUpdatePending = false
      self.syncModalContainerBounds()
    }
  }
  func syncModalContainerBounds() {
    guard let session else { return }
    var interactionChanged = false
    var changedGroups: [UInt32] = []
    var failure: String?
    for item in modalEntryGroups() {
      guard item.presentation != .fullscreen,
        let nav = modals.navigation[item.group], nav.viewIfLoaded?.window != nil,
        !nav.isBeingDismissed,
        let top = item.entries.last, controllers[top.visit]?.isViewLoaded == true
      else { continue }
      if let root = item.entries.first, let sheet = nav.sheetPresentationController {
        let result = reportSheetInteraction(self, root, sheet)
        if result < 0 {
          failure = sessionError()
          break
        }
        if result > 0 { interactionChanged = true }
      }
      guard let size = changedModalSize(top) else { continue }
      let status = exact_session_set_modal_bounds(
        session, item.group, Float(size.width), Float(size.height))
      if status < 0 {
        failure = sessionError()
        break
      }
      modals.reportedBounds[item.group] = size
      if status > 0 { changedGroups.append(item.group) }
    }
    if interactionChanged || !changedGroups.isEmpty {
      take()
      for group in changedGroups {
        modals.navigation[group]?.sheetPresentationController?.invalidateDetents()
      }
    }
    if let failure { refuse(failure) }
  }
  #if ALERTS
    private func retryPendingDialogs() { dialogues.retryPendingShows() }
    private func retiringDialog(_ owner: UIViewController) -> Bool { dialogues.isRetiring(owner) }
  #else
    private func retryPendingDialogs() {}
    private func retiringDialog(_: UIViewController) -> Bool { false }
  #endif
  private func reconcileAfterModalRetirement() {
    guard snapshot != nil, !installing else { return }
    if modals.needsEntryReconcile {
      modals.needsEntryReconcile = false
      reconcileEntriesWithoutAnimation()
    } else {
      presentWaitingModals()
    }
    retryPendingDialogs()
  }
  /// Presents the snapshot's modal groups UIKit has not presented in their place: after a
  /// presenter's transition ends or its view enters a window.
  func presentWaitingModals(animated: Bool? = nil) {
    guard snapshot != nil, !installing else { return }
    var desired = modalEntryGroups()
    if let visit = mountedInspector(self) {
      desired.removeAll { $0.entries.first?.visit == visit }
    }
    func waiting() -> Bool { modals.waiting(desired.map(\.group), above: modalPresenter()) }
    guard waiting() else { return }
    let requested = animated ?? modals.pendingAnimated
    let transitionView = activeTransitionView
    let animate = shouldAnimateTransition(
      requested, in: transitionView, wholeOrInitial: snapshot?.header.whole != 0)
    installing = true
    defer { installing = false }
    presentModals(desired, animateTransitions: animate)
    if transitionView == nil && requested && snapshot?.header.whole == 0 && waiting() {
      modals.pendingAnimated = true
    }
    applyModalBackGuardsHook(self, desired)
    #if NAV_CHROME
      applyModalChrome()
    #endif
  }
  private func retireModals(keeping: Set<UInt32>, liveVisits: Set<UInt64>, animated: Bool) {
    for (group, nav) in modals.navigation where !keeping.contains(group) {
      clearModalInteractiveState(group, nav)
    }
    modals.retire(
      keeping: keeping, animated: animated && !reusesRetiringModalController(keeping, liveVisits),
      onSettled: { [weak self] in self?.reconcileAfterModalRetirement() })
  }
  private func reusesRetiringModalController(
    _ desiredGroups: Set<UInt32>, _ liveVisits: Set<UInt64>
  ) -> Bool {
    modals.order.contains { group in
      guard !desiredGroups.contains(group), let nav = modals.navigation[group] else { return false }
      return controllers.contains { visit, page in
        liveVisits.contains(visit) && nav.viewControllers.contains { $0 === page }
      }
    }
  }
  private func modalGroup(for controller: UIPresentationController) -> UInt32? {
    modals.group(of: controller.presentedViewController)
  }
  func presentationControllerShouldDismiss(_ presentationController: UIPresentationController)
    -> Bool
  {
    modalGroup(for: presentationController).map(guardedSheet) != true
  }
  private func guardedSheet(_ group: UInt32) -> Bool {
    snapshot?.entries.contains { $0.modal_group == group && $0.backGuarded } == true
  }
  func presentationControllerDidAttemptToDismiss(_ presentationController: UIPresentationController)
  {
    // UIKit can veto a drag through isModalInPresentation without asking
    // shouldDismiss. Deliver Back only for the completed attempt.
    guard let group = modalGroup(for: presentationController), guardedSheet(group),
      modalEntryGroups().last?.group == group,
      let outlet = modals.outlets[group]
    else { return }
    postBack(outlet)
  }
  func presentationControllerWillDismiss(_ presentationController: UIPresentationController) {
    guard let group = modalGroup(for: presentationController),
      let entry = snapshot?.entries.first(where: { $0.modal_group == group }),
      let generation = snapshot?.node(entry.node)?.generation
    else { return }
    modals.dismissalOwners[group] = (entry.visit, entry.node, generation)
    let coordinator = presentationController.presentedViewController.transitionCoordinator
    coordinator?.animate(alongsideTransition: nil) {
      [weak self, weak presentationController] context in
      if context.isCancelled, let presentationController {
        self?.cancelledSheetDrag(presentationController)
      }
    }
  }

  // A push inside a moving sheet can change its stack without changing
  // either the group or the root mount. Replay the current entries once.
  func cancelledSheetDrag(_ controller: UIPresentationController) {
    guard let group = modalGroup(for: controller),
      modals.dismissalOwners.removeValue(forKey: group) != nil
    else { return }
    restoreModalPlacement()
  }

  private func restoreModalPlacement() {
    DispatchQueue.main.async { [weak self] in
      guard let self, self.window != nil else { return }
      do { try self.presentEntries() } catch { self.refuse(String(describing: error)) }
      #if NAV_CHROME
        self.applyModalChrome()
      #endif
    }
  }

  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    guard let group = modalGroup(for: presentationController),
      let owner = modals.dismissalOwners.removeValue(forKey: group)
    else { return }
    finishSheetDismissal(group, owner)
  }
  func finishSheetDismissal(
    _ group: UInt32, _ owner: (visit: UInt64, node: UInt32, generation: UInt32)
  ) {
    guard let nav = modals.navigation.removeValue(forKey: group) else { return }
    clearModalInteractiveState(group, nav)
    modals.order.removeAll { $0 == group }
    modals.reportedBounds.removeValue(forKey: group)
    let outlet = modals.outlets.removeValue(forKey: group) ?? 0
    guard let current = modalEntryGroups().last, current.group == group,
      let root = current.entries.first, owner.visit == root.visit, root.node == owner.node,
      snapshot?.node(owner.node)?.generation == owner.generation
    else {
      restoreModalPlacement()
      return
    }
    // A child may have started guarding Back after UIKit accepted the drag.
    if current.entries.contains(where: { $0.backGuarded }) {
      if !installing { postBack(outlet) }
      restoreModalPlacement()
    } else if !installing {
      postBack(outlet, dismissModal: (root.visit, UInt32(current.entries.count)))
    }
  }
  static func changesNavigation(from old: ExactSceneEntry, to entry: ExactSceneEntry) -> Bool {
    #if NATIVE_HINTS
      if old.presented_stack != entry.presented_stack { return true }
    #endif
    return old.node != entry.node || old.outlet != entry.outlet
      || old.presentation != entry.presentation || old.route != entry.route
      || old.modal_group != entry.modal_group || old.order != entry.order
      || old.column != entry.column
  }

  func finishPendingPops() {
    func pop(_ nav: UINavigationController?, hidden: Bool?, modal: Bool) {
      guard let nav else { return }
      let animated = !UIAccessibility.isReduceMotionEnabled
      nav.popViewController(animated: animated)
      #if DEVELOPMENT
        if !modal, let transition = nav.transitionCoordinator, transition.isAnimated {
          worked("back-pop-ms", UInt32(transition.transitionDuration * 1000))
        }
      #endif
      if let hidden, nav.isNavigationBarHidden != hidden {
        nav.setNavigationBarHidden(hidden, animated: animated)
      }
    }
    let pops = pendingPops
    pendingPops.removeAll()
    for (outlet, destination) in pops {
      let hidden = pendingBarHidden.removeValue(forKey: outlet)
      guard let nav = destination.navigationController,
        nav.viewControllers.dropLast().last === destination
      else { continue }
      pop(nav, hidden: hidden, modal: false)
    }
    let modalPops = pendingModalPops
    pendingModalPops.removeAll()
    for group in modalPops {
      pop(
        modals.navigation[group], hidden: pendingModalBarHidden.removeValue(forKey: group),
        modal: true)
    }
  }

  private func guardsPop(_ controller: UIViewController) -> Bool {
    #if BACK_GUARDS
      return backGuardsActive && controller.navigationItem.routeBackAction != nil
    #else
      return false
    #endif
  }
  func retainDepartingLayers(
    _ removed: Set<UInt64>, replacing old: [ExactSceneEntry], with snapshot: Snapshot,
    animated: Bool = true
  ) {
    let visits =
      old.isEmpty
      ? removed
      : Set(old.lazy.map(\.visit)).subtracting(snapshot.entries.lazy.map(\.visit))
    let modalGroups = modalEntryGroups()
    let animate = shouldAnimateTransition(
      animated, in: activeTransitionView, wholeOrInitial: snapshot.header.whole != 0)
    var retained = Set<CALayer>()
    if !visits.isEmpty {
      let mainGroups = entryGroups()
      let mainUncovered =
        modalGroups.isEmpty && hostViewController()?.presentedViewController == nil
      var departing = Set<ObjectIdentifier>()
      for nav in Array(navigation.values) + Array(modals.navigation.values) + splitColumnNavs() {
        guard nav.viewIfLoaded?.window != nil, !nav.view.isHidden,
          let coordinator = nav.transitionCoordinator,
          isInteractiveTransition(coordinator)
            || postedPops[ObjectIdentifier(nav)] == ObjectIdentifier(coordinator),
          let from = coordinator.viewController(forKey: .from)
        else { continue }
        departing.insert(ObjectIdentifier(from))
      }
      for visit in visits {
        guard let controller = controllers[visit], let layer = controller.viewIfLoaded?.layer else {
          continue
        }
        if departing.contains(ObjectIdentifier(controller)) {
          retained.insert(layer)
          continue
        }
        guard let nav = controller.navigationController,
          nav.topViewController === controller,
          nav.viewControllers.count > 1,
          nav.viewIfLoaded?.window != nil
        else { continue }
        if let owner = splitColumnOwner(nav) {
          guard animate, mainUncovered, settledTop(nav) === controller,
            let entries = mainGroups[owner.outlet], entries.last?.column == owner.column
          else { continue }
          let column = entries.filter { $0.column == owner.column }
          let stack = column.compactMap { controllers[$0.visit] }
          guard stack.count == column.count,
            nav.viewControllers.dropLast().elementsEqual(
              columnStack(stack, on: nav, column: owner.column))
          else { continue }
          retained.insert(layer)
          continue
        }
        let remaining: [ExactSceneEntry]
        let animatedEligible: Bool
        if let outlet = navigation.first(where: { $0.value === nav })?.key {
          remaining = mainGroups[outlet] ?? []
          animatedEligible = animate && splitColumnCount(outlet) <= 1 && mainUncovered
        } else if let group = modals.group(of: nav) {
          remaining = modalGroups.first(where: { $0.group == group })?.entries ?? []
          animatedEligible = animate && modalGroups.last?.group == group && presentedAlone(nav)
        } else {
          continue
        }
        guard remaining.count + 1 == nav.viewControllers.count,
          zip(nav.viewControllers, remaining).allSatisfy({ controllers[$1.visit] === $0 })
        else { continue }
        if guardsPop(controller) {
          #if DEVELOPMENT
            worked("back-pop-visit", 0)
          #endif
        } else if !animatedEligible || settledTop(nav) !== controller {
          continue
        }
        retained.insert(layer)
      }
    }
    if !modals.order.isEmpty {
      let desiredModalGroups = Set(modalGroups.map(\.group))
      let liveVisits = Set(snapshot.entries.map(\.visit))
      if !reusesRetiringModalController(desiredModalGroups, liveVisits) {
        for group in modals.order where !desiredModalGroups.contains(group) {
          guard let nav = modals.navigation[group], nav.presentingViewController != nil,
            nav.isBeingDismissed
              || shouldAnimateTransition(
                animate,
                in: nav.viewIfLoaded?.window != nil ? nav.viewIfLoaded : activeTransitionView
              )
          else { continue }
          retained.formUnion(nav.viewControllers.lazy.compactMap { $0.viewIfLoaded?.layer })
        }
      }
    }
    departingLayers = retained
  }

  #if BACK_GUARDS
    func changesNavigation(_ entries: UnsafeBufferPointer<ExactSceneEntry>, from snapshot: Snapshot)
      -> Bool
    {
      if entries.isEmpty { return false }
      var count = 0
      let rows = UnsafeBufferPointer(
        start: exact_snapshot_entries(snapshot.raw, &count), count: count)
      return entries.contains { entry in
        guard let old = rows.first(where: { $0.visit == entry.visit }) else { return true }
        return Self.changesNavigation(from: old, to: entry)
      }
    }

    func applyBackGuards(_ entries: UnsafeBufferPointer<ExactSceneEntry>) {
      #if DEVELOPMENT
        let started = CACurrentMediaTime()
        operationWork["back-guard-rows"] = entries.count
        defer {
          operationWork["back-guard-ns"] = Int((CACurrentMediaTime() - started) * 1_000_000_000)
        }
      #endif
      entries.forEach(updateBackGuard)
    }

    func updateBackGuard(_ entry: ExactSceneEntry) {
      #if DEVELOPMENT
        worked("back-guard-check", entry.node)
      #endif
      guard entry.visit < Self.placeholderVisitBit,
        let controller = controllers[entry.visit]
      else { return }
      let ownerNav: UINavigationController? =
        entry.modal_group != 0
        ? modals.navigation[entry.modal_group]
        : (entry.column > 0
          ? splitColumnNav(entry.outlet, entry.column)
          : (controller.navigationController ?? navigation[entry.outlet]))
      guard let nav = ownerNav as? GuardedNavigationController else { return }
      if entry.modal_group != 0 {
        let groupGuarded =
          modalEntryGroups().first(where: { $0.group == entry.modal_group })?.entries
          .contains(where: { $0.backGuarded }) ?? entry.backGuarded
        nav.isModalInPresentation = groupGuarded
      }
      let item = controller.navigationItem
      let guarded =
        nav.viewControllers.first !== controller
        && (entry.backGuarded
          || (nav.topViewController === controller && inspectorGuardsDetail(self, nav)))
      guard (item.routeBackAction != nil) != guarded else { return }
      worked("back-guard-update", entry.node)
      // backAction preserves UIKit's button appearance and replaces its tap action.
      // https://developer.apple.com/documentation/uikit/uinavigationitem/backaction
      item.routeBackAction =
        guarded
        ? UIAction { [weak self, weak controller] _ in
          guard let controller,
            let nav = controller.navigationController as? GuardedNavigationController,
            nav.topViewController === controller
          else { return }
          self?.postBack(nav.outlet)
        } : nil
      if nav.topViewController === controller { nav.updatePopGuard() }
    }
  #endif
  func layoutEntries(containersOnly: Bool = false) {
    defer { layoutSearchPanes(self) }
    #if DEVELOPMENT && OBSERVATION
      let countCoverWork = argument("--viewport-cover-work") != nil
      #if VIEWPORT
        func readCover() -> Bool {
          if countCoverWork { operationWork["cover-flag-reads", default: 0] += 1 }
          return viewportCover
        }
      #endif
    #endif
    #if NATIVE_HINTS
      let tabbedDelta =
        snapshot?.header.whole == 0
        && snapshot?.entries.contains { $0.presented_stack != 0 } == true
    #else
      let tabbedDelta = false
    #endif
    var orderParents: Set<ObjectIdentifier> = []
    for (outlet, nav) in navigation {
      if tabBarOwnsOutletHook(self, outlet) {
        layoutTabBarHostHook(self)
        continue
      }
      layoutSplitColumns(outlet)
      if splitColumnCount(outlet) > 1 {
        if !tabbedDelta { orderParents.insert(ObjectIdentifier(self)) }
        continue
      }
      // Native tab and split containers above can resize independently of the session.
      if containersOnly { continue }
      let placed =
        snapshot?.entries.contains(where: { $0.node == outlet }) == true ? nil : placement(outlet)
      var frame = bounds
      if let (parent, rect) = placed {
        frame = parent.convert(rect, to: self)
        #if DEVELOPMENT && OBSERVATION
          if countCoverWork { operationWork["placed-outlets", default: 0] += 1 }
        #endif
        #if VIEWPORT
          #if DEVELOPMENT && OBSERVATION
            let cover = readCover()
          #else
            let cover = viewportCover
          #endif
          // UIKit resizes the window before the scene gets its new placement.
          // Clipping the old full-size root would mix the two displays' axes.
          let prior = rotatingFrom ?? (usesOwnerViewport(self) ? viewport : nil)
          if parent === self, frame.origin == .zero, frame.size == prior,
            frame.size != bounds.size
          {
            frame = bounds
          }
          // The owner viewport already spans the controller. A hidden bar's
          // frame can end above zero during layout.
          let chrome =
            cover || usesOwnerViewport(self)
            ? 0 : nav.navigationBar.frame.maxY + nav.view.safeAreaInsets.bottom
          frame.size.height = min(frame.height + chrome, max(0, bounds.maxY - frame.minY))
        #else
          frame.size.height = min(
            frame.height + nav.navigationBar.frame.maxY + nav.view.safeAreaInsets.bottom,
            max(0, bounds.maxY - frame.minY))
        #endif
        frame.size.width = min(frame.width, max(0, bounds.maxX - frame.minX))
      }
      frame = searchSidebar(self, outlet, frame)
      #if ROUTED_PAINT
        if installing {
          if let parent = nav.view.superview { nav.view.frame = convert(frame, to: parent) }
          nav.view.layoutIfNeeded()
          continue
        }
        var target = placed?.0 ?? self
        if navigationAncestors[outlet] == nil {
          var backing: UIView?
          let destination = pendingPops[outlet] ?? nav.topViewController
          if let snapshot {
            var ancestors = Set<UInt32>()
            var at = Int64(destination?.view.tag ?? 0)
            while at >= 0 {
              let id = UInt32(at)
              ancestors.insert(id)
              at = navigationParent(snapshot, id)
              guard at >= 0, backing == nil,
                let view = views[UInt32(at)],
                layers[UInt32(at)] != nil || view.layer.backgroundColor != nil,
                !view.isDescendant(of: nav.view),
                view.convert(view.bounds, to: target).contains(placed?.1 ?? bounds),
                target.isDescendant(of: view) || view.isDescendant(of: target)
              else { continue }
              backing = view
              if view.isDescendant(of: target) {
                target = view
              }
            }
            navigationAncestors[outlet] = ancestors
          }
          let clear =
            backing.flatMap {
              (layers[UInt32($0.tag)]?.backgroundColor ?? $0.layer.backgroundColor)?.alpha
            } == 1
          let backingEntry = destination
          for entry in nav.viewControllers {
            if pendingPops[outlet] != nil && entry === nav.topViewController
              && entry !== backingEntry
            {
              continue
            }
            let content = entry.view!
            let clear = clear && entry === backingEntry
            let background: UIColor = clear ? .clear : .systemBackground
            if content.backgroundColor != background { content.backgroundColor = background }
            if content.isOpaque == clear { content.isOpaque = !clear }
          }
        } else {
          target = nav.view.superview ?? target
        }
      #else
        let target = placed?.0 ?? self
      #endif
      let inserting = nav.view.superview !== target
      if inserting || !tabbedDelta { orderParents.insert(ObjectIdentifier(target)) }
      if inserting {
        worked("navigation-insert", outlet)
        #if ALERTS
          attachStack(nav, to: target)
        #else
          target.addSubview(nav.view)
        #endif
      }
      nav.view.frame = convert(frame, to: target)
      #if APPEARANCE
        let outletZ = snapshot.map { mountedRank(outlet, $0) } ?? 0
        if nav.view.layer.zPosition != outletZ { nav.view.layer.zPosition = outletZ }
      #endif
      nav.view.layoutIfNeeded()
    }
    if containersOnly { return }
    if tabbedDelta && orderParents.isEmpty { return }
    if let snapshot, !orderParents.isEmpty {
      for id in mountOrder(snapshot.all) {
        // Restore only siblings of outlets. Raising a scroll view's document
        // here would cover UIKit's edge effect and scroll indicators.
        if let view = views[id], let parent = view.superview,
          orderParents.contains(ObjectIdentifier(parent))
        {
          worked("ordered", id)
          parent.bringSubviewToFront(view)
          #if APPEARANCE
            if let layer = layers[id] {
              view.layer.superlayer?.insertSublayer(layer, below: view.layer)
            }
          #endif
        }
        guard let nav = navigation[id], !tabBarOwnsOutletHook(self, id) else { continue }
        if splitColumnCount(id) > 1 {
          guard orderParents.contains(ObjectIdentifier(self)) else { continue }
          if nav.view.superview === self { bringSubviewToFront(nav.view) }
          for sec in splitColumnNavs() where splitColumnOwner(sec)?.outlet == id {
            let container = columnContainer(sec)
            container.view.superview?.bringSubviewToFront(container.view)
          }
        } else if let parent = nav.view.superview, orderParents.contains(ObjectIdentifier(parent)) {
          parent.bringSubviewToFront(nav.view)
        } else {
          continue
        }
        worked("ordered", id)
      }
    }
    restoreExitOrderHook(self)
  }
  #if ALERTS
    func attachStack(
      _ nav: UINavigationController, to target: UIView, owner: UIViewController? = nil
    ) {
      guard let controller = owner ?? hostViewController(for: target), nav.parent !== controller
      else {
        target.addSubview(nav.view)
        return
      }
      nav.willMove(toParent: nil)
      nav.view.removeFromSuperview()
      nav.removeFromParent()
      controller.addChild(nav)
      target.addSubview(nav.view)
      nav.didMove(toParent: controller)
    }
  #endif
  #if ROUTED_PAINT
    private func navigationParent(_ snapshot: Snapshot, _ id: UInt32) -> Int64 {
      #if DEVELOPMENT
        if argument("--navigation-walk") != nil { operationWork["root-ancestors", default: 0] += 1 }
      #endif
      return snapshot.parent(id)
    }
  #endif
  private func isInteractiveTransition(_ coordinator: UIViewControllerTransitionCoordinator?)
    -> Bool
  {
    guard let coordinator else { return false }
    return coordinator.isInteractive || coordinator.initiallyInteractive
  }

  func isPushing(_ owner: UIViewController?) -> Bool {
    guard let owner, let nav = owner.navigationController, let change = nav.transitionCoordinator,
      !isInteractiveTransition(change), nav.topViewController === owner
    else { return false }
    if change.viewController(forKey: .to) === nav {
      return nav.isBeingPresented && nav.presentationController is UISheetPresentationController
    }
    guard change.viewController(forKey: .to) === owner,
      let from = change.viewController(forKey: .from)
    else { return false }
    // A pop has already removed its source from the stack.
    return nav.viewControllers.contains { $0 === from }
  }

  // A detached sidebar can keep its last presentation layer until it returns.
  func barsMoving(ignoringPushes: Bool = false) -> Bool {
    func moving(_ l: CALayer, in nav: UINavigationController) -> Bool {
      if let v = l.delegate as? UIView,
        isRefreshControlHook(self, v) || UInt32(exactly: v.tag).map({ views[$0] === v }) == true
      {
        return false
      }
      let keys = l.animationKeys() ?? []
      let standing =
        !keys.isEmpty
        && keys.allSatisfy {
          l.animation(forKey: $0).map {
            $0.duration >= .greatestFiniteMagnitude || $0.repeatDuration >= .greatestFiniteMagnitude
              || $0.repeatCount >= .greatestFiniteMagnitude
          } ?? false
        }
      if !standing, let p = l.presentation() {
        if p.opacity != l.opacity || !CATransform3DEqualToTransform(p.transform, l.transform) {
          return true
        }
        // A display change can leave the previous frame in the presentation layer.
        // Without an animation or a transition, waiting for it stalls the new page.
        if (p.position != l.position || p.bounds != l.bounds)
          && (!ignoringPushes || !keys.isEmpty || nav.transitionCoordinator != nil)
        {
          return true
        }
      }
      return l.sublayers?.contains { moving($0, in: nav) } ?? false
    }
    func blocks(_ nav: UINavigationController) -> Bool {
      guard nav.navigationBar.window != nil, moving(nav.navigationBar.layer, in: nav) else {
        return false
      }
      // UIKit moves the presenting bar with the sheet. Waiting for it leaves
      // the sheet laid out against the window for the whole transition.
      if ignoringPushes, let sheet = nav.presentedViewController as? UINavigationController,
        sheet.isBeingPresented, nav.transitionCoordinator?.viewController(forKey: .to) === sheet,
        isPushing(sheet.topViewController)
      {
        return false
      }
      return !(ignoringPushes && isPushing(nav.topViewController))
    }
    return navigation.values.contains(where: blocks) || splitColumnNavs().contains(where: blocks)
  }
  func navigationController(
    _ nav: UINavigationController, willShow page: UIViewController, animated: Bool
  ) {
    #if BACK_GUARDS
      (nav as? GuardedNavigationController)?.expectCompletion(page)
    #endif
    let id = ObjectIdentifier(nav)
    let change = nav.transitionCoordinator
    if let posted = postedPops[id], change.map(ObjectIdentifier.init) != posted {
      postedPops[id] = nil
    }
    guard !installing else { return }
    let stack = popStack(nav)
    #if NAV_CHROME
      preparePopChrome(nav, page, stack: stack, animated: animated)
    #endif
    // A Back tap commits before the slide ends. A swipe can still cancel after lift.
    guard animated, let change, !isInteractiveTransition(change), !change.isCancelled,
      postedPops[id] == nil, interactiveDivergedNavs[id] == nil,
      change.viewController(forKey: .to) === page,
      let from = change.viewController(forKey: .from), !guardsPop(from),
      let (outlet, entries) = stack,
      transitionAwaitsBack(nav, from: from, to: page, entries: entries)
    else { return }
    postedPops[id] = ObjectIdentifier(change)
    postBack(outlet)
  }
  func navigationController(
    _ navigationController: UINavigationController, didShow viewController: UIViewController,
    animated: Bool
  ) {
    // A later revision may have replaced the stack before this transition completed.
    guard navigationController.topViewController === viewController else { return }
    let posted = postedPops.removeValue(forKey: ObjectIdentifier(navigationController)) != nil
    #if BACK_GUARDS
      let guardedNavigation = navigationController as? GuardedNavigationController
      guardedNavigation?.updatePopGuard()
      defer { guardedNavigation?.expectCompletion(nil) }
    #endif
    guard !installing else { return }
    if let diverged = interactiveDivergedNavs[ObjectIdentifier(navigationController)] {
      guard let active = navigationController.transitionCoordinator,
        ObjectIdentifier(active) != diverged
      else { return }
    }
    refreshSystemBars(self)
    guard !posted, let (outlet, entries) = popStack(navigationController) else { return }
    // Compare the shown platform destination with the entries; the native array is never the stack.
    guard let top = entries.last, controllers[top.visit] !== viewController else { return }
    let previous = entries.dropLast().last
    let result = searchDetailBase(viewController)
    if result == top.visit { return }
    guard
      previous.map({ controllers[$0.visit] === viewController }) == true
        || result == (previous?.visit ?? 0)
    else {
      refuse("pop destination differs from the previous scene entry; request a whole snapshot")
      return
    }
    #if BACK_GUARDS
      if let guardedNavigation {
        if guardedNavigation.consumeCompletion(viewController) { postBack(outlet) }
        return
      }
    #endif
    postBack(outlet)
  }

  private func primaryPopEntries(_ outlet: UInt32) -> [ExactSceneEntry] {
    entriesForPop(outlet, column: splitColumnCount(outlet) > 1 ? 0 : nil)
  }

  func popStack(_ navigationController: UINavigationController) -> (
    UInt32, [ExactSceneEntry]
  )? {
    if let group = modals.group(of: navigationController), let outlet = modals.outlets[group] {
      guard modalEntryGroups().last?.group == group else { return nil }
      return (outlet, (snapshot?.entries ?? []).filter { $0.modal_group == group })
    }
    guard modalEntryGroups().isEmpty else { return nil }
    if let outlet = navigation.first(where: { $0.value === navigationController })?.key {
      return (outlet, primaryPopEntries(outlet))
    }
    guard let owner = splitColumnOwner(navigationController) else { return nil }
    return (owner.outlet, entriesForPop(owner.outlet, column: owner.column))
  }

  func postBack(_ outlet: UInt32, dismissModal: (UInt64, UInt32)? = nil) {
    #if BACK_GUARDS && DEVELOPMENT
      operationWork["back-deliveries", default: 0] += 1
    #endif
    #if RESIDENT
      hostWitness.delivered()
    #endif
    #if DEVELOPMENT
      if let session = session {
        navigationTrace.append([
          "phase": "postBack", "url": stringBytes { exact_session_url(session, $0) },
        ])
      }
      if let sink = backSink {
        let count = Int(dismissModal?.1 ?? 1)
        for _ in 0..<max(1, count) { sink(outlet) }
        return
      }
    #endif
    guard let session = session else {
      refuse("pop needs an event sink; attach a session")
      return
    }
    let ok =
      dismissModal.map { exact_session_dismiss_modal(session, $0.0, $0.1) }
      ?? exact_session_back(session)
    if !ok { refuse(sessionError()) }
    runPosted()
  }
}
@MainActor private func prepareTabStack(_: some UIView, _: UInt32, _: [ExactSceneEntry]) {}
private func hidesNavigationBar(_: some UIView, _: [ExactSceneEntry]) -> Bool { false }
private func needsFullscreenBackdrop(_: some UIView, _: UInt32) -> Bool { false }
private func tabBarOwnsOutletHook(_: some UIView, _: UInt32) -> Bool { false }
private func layoutTabBarHostHook(_: some UIView) {}
private func restoreExitOrderHook(_: some UIView) {}
private func scheduleModalBoundsSyncHook(_: some UIView) {}
private func applyModalBackGuardsHook<T: UIView, G>(_: T, _: G) {}
@MainActor @inline(__always)
func deferPendingNavigationBarHidden(
  _ view: SessionView, outlet: UInt32, column: UInt32 = 0, hidden: Bool
) -> Bool {
  let owner = view.pendingPops[outlet]?.navigationController.flatMap { view.splitColumnOwner($0) }
  return (owner?.column ?? 0) == column && view.deferBarHidden(hidden, key: outlet, modal: false)
}
@MainActor @inline(__always)
func deferPendingModalBarHidden(_ view: SessionView, group: UInt32, hidden: Bool) -> Bool {
  view.deferBarHidden(hidden, key: group, modal: true)
}

#if BACK_GUARDS
  @MainActor @inline(__always)
  func applyModalBackGuardsHook(_ view: SessionView, _ groups: [SessionView.ModalGroup]) {
    guard view.backGuardsActive, !groups.isEmpty else { return }
    let entries = groups.flatMap(\.entries)
    guard !entries.isEmpty else { return }
    entries.withUnsafeBufferPointer { view.applyBackGuards($0) }
  }
#endif

@inline(__always) private func columnContainer<T: UIViewController>(_ nav: T) -> UIViewController {
  nav
}
private func inspectorGuardsDetail(_: some UIView, _: UINavigationController) -> Bool { false }
private func mountedInspector(_: some UIView) -> UInt64? { nil }
private func syncInspector(_: some UIView, _: [ExactSceneEntry]) -> UInt64? { nil }

// A fixed root can exactly fill the old display. If the resize publishes no
// new scene, its existing placement still determines the page to measure.
@MainActor func settleWindowPlacement(_ host: SessionView, from previous: CGSize) {
  guard usesOwnerViewport(host) else { return }
  for outlet in host.navigation.keys {
    if let (parent, frame) = host.placement(outlet), parent === host,
      frame == CGRect(origin: .zero, size: previous)
    {
      host.layoutEntries()
      return
    }
  }
}

private func usesOwnerViewport(_: some UIView) -> Bool { false }
private func searchDetailBase<T: UIViewController>(_ controller: T?) -> UInt64? {
  nil
}
@MainActor private func makeSystemBarStack<T: UIView>(_: T, _: UInt32) -> UINavigationController? {
  nil
}
@MainActor private func refreshSystemBars<T: UIView>(_: T) {}
private func routeSheetOptions(_: some UIView, _: ExactSceneEntry, _: UISheetPresentationController)
{}
private func reportSheetInteraction(
  _: some UIView, _: ExactSceneEntry, _: UISheetPresentationController
) -> Int32 { 0 }
private func routeSheetStyle(_: some UIView, _: UInt32) -> UIModalPresentationStyle { .automatic }
private func requestedSheetStop(_: some UIView, _: ExactSceneEntry) -> UISheetPresentationController
  .Detent.Identifier?
{ nil }
private func routeInitialDetent(_: some UIView, _: UInt32) -> UISheetPresentationController.Detent
  .Identifier?
{ nil }
private func isRefreshControlHook(_: some UIView, _: UIView) -> Bool { false }

private func searchDetailStack<T: UINavigationController>(
  _ nav: T, _ pages: [UIViewController]
) -> [UIViewController]? { nil }
