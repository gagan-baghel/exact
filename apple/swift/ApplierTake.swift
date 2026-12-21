import UIKit

private func flushOwnerLayout(_: some UIView, _: Revision) -> Bool { false }
private func refreshUnpublishedPadding(_: some UIView) {}

extension SessionView {
  @inline(__always)
  func rearmWakeIfClock() {
    #if CLOCK
      wake.rearm(self)
    #endif
  }
  @discardableResult
  private func applyFieldCommands<T>(_ session: T, _ ack: ExactSceneAcknowledgement?) -> Bool {
    false
  }
  private func applyAutofocus<T>(_ ids: T, owner: UnsafeMutableRawPointer) {}
  func fieldCompletionAcknowledged<T>(_ accepted: T) {}
  func fieldCompletionDidRun<T>(_ session: T, reported: Bool? = nil) {}

  #if RESIDENT
    func takeOpening(_ attempt: OpenPresentation) {
      guard acknowledgement == nil else {
        attempt.finish(.refused("present the previous frame before opening a URL"))
        return
      }
      let earlierError = sessionError()
      if !earlierError.isEmpty { refuse(earlierError) }
      nextOpenFrame = attempt
      take()
    }
  #endif

  func take() {
    // A field's acknowledgement takes a keyboard resize after the edit is current.
    guard !applyingFieldRevision else { return }
    #if VIEWPORT && DEVELOPMENT
      operationWork["viewport-takes", default: 0] += 1
    #endif
    #if FIELD && DEVELOPMENT
      worked("publication-attempt", 0)
    #endif
    attachAcceptanceSuites()
    #if RESIDENT
      guard hostStarted else { return }
      // A closed session refuses the opening; a take held by an acknowledgement keeps it.
      if acknowledgement == nil, session == nil {
        nextOpenFrame?.finish(.refused(sessionError()))
        nextOpenFrame = nil
      }
    #endif
    guard acknowledgement == nil, let session = session else {
      drainHapticCommands(self)
      drainDeliveryChecks(self)
      drainClipboardWrites(self)
      rearmWakeIfClock()
      return
    }
    beginHatchBorrow(self)
    defer { endHatchBorrow(self) }
    #if RESIDENT
      let opening = nextOpenFrame
      nextOpenFrame = nil
      opening?.attempts += 1
    #endif
    fieldCompletionDidRun(session)
    _ = pumpIbexCarrier(self)
    rearmWakeIfClock()
    #if CANVAS
      let taken = exact_canvas_take(session)
    #else
      let taken = exact_session_take(session)
    #endif
    #if FIELD
      let queuedEdits = fieldEditsQueued(session)
    #endif
    drainHapticCommands(self)
    drainDeliveryChecks(self)
    drainClipboardWrites(self)
    syncScreenRequests(self)
    guard let raw = taken else {
      let error = sessionError()
      completeModuleCommands(self, error.isEmpty)
      guard hatchSessionAlive(self, session) else { return }
      if !error.isEmpty { refuse(error) }
      #if RESIDENT
        #if CANVAS && IMAGES
          if let opening, error.isEmpty, exact_canvas_waiting_on_mount(session) {
            nextOpenFrame = opening
            exerciseDeferredCanvasOpen()
            return
          }
        #endif
        opening?.finish(error.isEmpty ? .presented : .refused(error))
      #endif
      if error.isEmpty {
        finishListRestHook(self)
        settleFoldDisplay(self)
        syncTestIdentifiers(session)
        guard hatchSessionAlive(self, session) else { return }
        // Equal padding can change which safe edge it pays for without moving a row.
        refreshUnpublishedPadding(self)
        drainWorldCommands()
      }
      #if FIELD
        settleFields(queuedEdits)
        if error.isEmpty { fieldCompletionInputsDrained(postedRuns) }
      #endif
      if error.isEmpty { applyFieldCommands(session, nil) }
      return
    }
    #if CANVAS
      let canvasFrame = CanvasFrame(raw)
      var revision = Revision(canvasFrame)
      CATransaction.begin()
      CATransaction.setDisableActions(true)
      defer { CATransaction.commit() }
    #else
      var revision = Revision(raw)
    #endif
    seedCanvasRevision(&revision)
    let applyStops = pendingSheetStops(self, revision)
    #if !CANVAS
      let autofocus: [UInt32]
    #endif
    do {
      try loadVectorsIfNeeded()
      #if CANVAS
        if canvasFrame.drawingOnly, let snapshot {
          guard exact_canvas_apply_drawing(session, snapshot.raw, revision.raw) else {
            throw NSError(domain: stringBytes { exact_snapshot_error(snapshot.raw, $0) }, code: 1)
          }
          publishShownInputs(snapshot, session)
        } else {
          try withHatchApply(self) { try apply(revision) }
        }
        guard hatchSessionAlive(self, session) else { return }
        canvasFrame.present(self, revision: revision.header.revision)
        failure?.removeFromSuperview()
        failure = nil
        notifyCanvasPublished()
      #else
        autofocus = try withHatchApply(self) { try apply(revision) }
        guard hatchSessionAlive(self, session) else { return }
        #if CAPTURED_SHOWN && !ALERTS && !HREFS && !FIELD_KEYS && !HOVER
          if let raw = exact_session_shown_identity(session) {
            snapshot?.authority = ShownAuthority(raw)
          }
        #endif
      #endif
      #if FIELD
        settleFields(queuedEdits)
      #endif
      guard hatchSessionAlive(self, session) else { return }
    } catch {
      guard hatchSessionAlive(self, session) else { return }
      notifyCanvasRefused(error)
      var ack = ExactSceneAcknowledgement(
        session: revision.header.session, revision: revision.header.revision,
        generation: revision.header.generation)
      #if CANVAS
        if revision.header.whole != 0 {
          var message = String(describing: error)
          if !settleCanvasPublication(session, &ack, refused: true) {
            message += "; " + sessionError()
          }
          #if DEVELOPMENT
            refusedChanges += 1
          #endif
          #if RESIDENT
            opening?.finish(.refused(message))
          #endif
          refuse(message)
          return
        }
      #endif
      #if RESIDENT
        if let opening {
          refusedChanges += 1
          let message = String(describing: error)
          #if CANVAS
            let retry = settleCanvasPublication(session, &ack, refused: true)
          #else
            let retry = revision.header.whole == 0 && exact_session_refuse(session, &ack)
          #endif
          if retry {
            nextOpenFrame = opening
            take()
          } else {
            opening.finish(.refused(message))
            refuse(message)
          }
          return
        }
      #endif
      settleSheetReturn(self, false)
      completeModuleCommands(self, false)
      refuse(String(describing: error))
      #if DEVELOPMENT
        refusedChanges += 1
      #endif
      #if CANVAS
        if settleCanvasPublication(session, &ack, refused: true) { take() }
      #else
        if revision.header.whole == 0 && exact_session_refuse(session, &ack) { take() }
      #endif
      return
    }
    observeLaunchCommit(self, revision.header.revision)
    markDeliveryFirstPixel(self)
    syncTestIdentifiers(session)
    guard hatchSessionAlive(self, session) else { return }
    renewNearbyImagesHook(self)
    captureViewportFrame(revision.header.revision)
    // The acknowledgement is after this turn's layout and before another input turn.
    // Back waits for the outgoing bar items to disappear, even after didShow.
    let acknowledge = { [weak self] (observer: CFRunLoopObserver?, _: CFRunLoopActivity) in
      guard let self, let session = self.session, let snapshot = self.snapshot else {
        return CFRunLoopObserverInvalidate(observer)
      }
      beginHatchBorrow(self)
      defer { endHatchBorrow(self) }
      self.layoutIfNeeded()
      self.notifyLateScrollFrame()
      #if ALERTS
        if self.dialogues.moving { return }
      #endif
      #if NAVIGATION
        if self.barsMoving(ignoringPushes: true) { return }
        let takePushLayout = self.isPushing(self.pendingPushOwner)
        self.pendingPushOwner = nil
      #else
        let takePushLayout = false
      #endif
      CFRunLoopObserverInvalidate(observer)
      guard hatchObserverAlive(self, session, snapshot, observer) else { return }
      let h = snapshot.header
      var ack = ExactSceneAcknowledgement(
        session: h.session, revision: h.revision, generation: h.generation)
      #if CANVAS
        let accepted = settleCanvasPublication(session, &ack, refused: false)
      #elseif DIALOG_COMMANDS
        #if RESIDENT
          let unselectedStart =
            self.dialogWitness != nil && !self.usesDialogCommands ? CACurrentMediaTime() : 0
          let accepted =
            self.usesDialogCommands
            ? self.dialogues.acknowledge(session, &ack)
            : exact_session_acknowledge(session, &ack)
          if accepted, !self.usesDialogCommands {
            if self.usesNativeDialogInvokers { self.dialogues.publishRetiredStack() }
            if let witness = self.dialogWitness {
              self.dialogues.readCommandWork(
                witness, ack.revision, calls: 0,
                micros: (CACurrentMediaTime() - unselectedStart) * 1_000_000)
            }
          }
        #else
          let accepted = self.dialogues.acknowledge(session, &ack)
        #endif
      #else
        let accepted = exact_session_acknowledge(session, &ack)
      #endif
      #if RESIDENT
        if accepted {
          opening?.finish(.presented)
        } else {
          let error = self.sessionError()
          opening?.finish(.refused(error))
          self.refuse(error)
        }
      #else
        if !accepted { self.refuse(self.sessionError()) }
      #endif
      // Placement precedes the turn's reveals, which supersede it (LLP 1172.002.001).
      if accepted { applyListPlacementsHook(self) }
      guard hatchObserverAlive(self, session, snapshot, observer) else { return }
      #if !CANVAS
        if accepted, !self.applyFieldCommands(session, ack) {
          self.applyAutofocus(autofocus, owner: session)
        }
      #endif
      guard hatchObserverAlive(self, session, snapshot, observer) else { return }
      self.acknowledgement = nil
      saveViewportAcknowledgement(self, nil)
      settleSheetReturn(self, accepted)
      if accepted {
        // UIKit can ask for the resized page inside animateChanges. Its measured
        // layout needs the previous revision's acknowledgement to be clear.
        applyStops?(self)
        settleBarSelection(self, true)
        self.drainWorldCommands()
        sampleScrollGeometry(self)
        _ = sampleViewGeometry(self)
      }
      completeModuleCommands(self, accepted)
      self.fieldCompletionAcknowledged(accepted)
      #if DIALOG_COMMANDS
        let held = self.heldDialogPresses
        self.heldDialogPresses = []
        if accepted { held.forEach { $0() } }
      #endif
      if accepted { self.notifyCanvasImageMountAcknowledged() }
      let tookPushLayout = takePushLayout && accepted
      if tookPushLayout { self.take() }
      DispatchQueue.main.async { [weak self] in
        guard let self else { return }
        #if CANVAS && IMAGES
          if accepted { self.flushCanvasImageSizes() }
        #endif
        if !tookPushLayout { self.take() }
        resumeImageLoadHost(self)
        reconcileRefreshHost(self, 0)
        #if DEVELOPMENT
          if self.presentationIsSettled { self.afterPresentation?() }
        #endif
      }
    }
    acknowledgement = CFRunLoopObserverCreateWithHandler(
      nil, CFRunLoopActivity.beforeWaiting.rawValue, true, 1_500_000, acknowledge)
    CFRunLoopAddObserver(CFRunLoopGetMain(), acknowledgement, .commonModes)
    saveViewportAcknowledgement(self, acknowledge)
    // UIKit can commit a push or deliver another drag position before the
    // run loop waits. Finish the measured layout while the scene is held.
    if flushOwnerLayout(self, revision) { acknowledge(acknowledgement, .beforeWaiting) }
  }

  @objc func press(_ control: UIControl) {
    guard let snapshot = snapshot,
      views[UInt32(clamping: control.tag)] === control,
      let n = snapshot.node(UInt32(control.tag)), !snapshot.inert(n.node),
      n.flags & SceneFlag.disabled == 0
    else { return }
    #if DIALOG_COMMANDS
      #if RESIDENT
        let waitsForDialogCommands = usesDialogCommands
      #else
        let waitsForDialogCommands = true
      #endif
      if waitsForDialogCommands && acknowledgement != nil {
        guard heldDialogPresses.count < 64 else {
          refuse("finish presenting the dialog before pressing again")
          return
        }
        let target = pressTarget(n.node, n.generation, in: snapshot)
        #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
          guard let shown = snapshot.shown(target) else { return }
          let captured = shown.target
        #else
          let shown: CapturedPress? = nil
          let captured = target
        #endif
        heldDialogPresses.append { [weak self, weak control] in
          guard let self, let control, control.window != nil else { return }
          if let front = self.dialogues.owner(), front !== self.dialogues.hostController() {
            guard let view = front.viewIfLoaded, control.isDescendant(of: view) else { return }
          }
          let node = self.snapshot.flatMap { snapshot -> UInt32? in
            guard let node = snapshot.node(captured.node), node.generation == captured.generation,
              !snapshot.inert(node.node), node.flags & SceneFlag.disabled == 0
            else { return nil }
            return node.node
          }
          self.dispatchPress(node, target: captured, shown: shown)
        }
        return
      }
    #endif
    dispatchPress(n.node, generation: n.generation, snapshot: snapshot)
  }

  private func pressTarget(_ node: UInt32, _ generation: UInt32, in snapshot: Snapshot)
    -> ExactSceneTarget
  {
    ExactSceneTarget(revision: snapshot.header.revision, node: node, generation: generation)
  }

  func dispatchPress(_ node: UInt32, generation: UInt32, snapshot: Snapshot) {
    let target = pressTarget(node, generation, in: snapshot)
    dispatchPress(node, target: target, snapshot: snapshot)
  }

  private func dispatchPress(
    _ node: UInt32?, target: ExactSceneTarget, snapshot: Snapshot? = nil,
    shown: CapturedPress? = nil
  ) {
    if let node {
      if followHref(node) { return }
      #if ALERTS
        if dialogues.activate(node) { return }
      #endif
    }
    #if DEVELOPMENT
      pressSink?(target)
      #if RESIDENT
        hostWitness.delivered()
      #endif
    #endif
    #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
      if let input = shown ?? snapshot?.shown(target) { deliverPress(input) }
    #elseif !CAPTURED_SESSION
      guard let session = session else { return }
      var press = target
      if exact_session_press(session, &press) {
        runPosted(activation: true)
      } else {
        refuse(sessionError())
      }
    #endif
  }

  #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
    typealias CapturedPress = ShownTarget

    func deliverPress(_ shown: ShownTarget) {
      guard let session else { return }
      var target = shown.target
      var queued = false
      if !exact_session_press(session, &target, shown.authority.raw, &queued) {
        refuse(sessionError())
      }
      if queued { runPosted(shown: true, activation: true) }
    }
  #else
    typealias CapturedPress = Never
  #endif

  func runPosted(
    shown: Bool = false, activation: Bool = false, immediately: Bool = false,
    completion: ((Bool) -> Void)? = nil
  ) {
    #if FIELD
      postedRuns += 1
    #endif
    #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
      let observeClose = listPostsClose()
    #endif
    let refreshTurn = beginRefreshPostedTurnHook(self)
    let run = { @MainActor [weak self] in
      guard let self = self, let session = self.session else {
        completion?(false)
        return
      }
      let ready = self.acknowledgement == nil
      // A recorded input turn requests a take even when it only changed focus.
      var publish = true
      #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
        let accepted =
          shown ? exact_session_run_shown(session, &publish) : exact_session_run(session)
      #else
        let accepted = exact_session_run(session)
      #endif
      if !accepted { self.refuse(self.sessionError()) }
      if accepted && publish && activation { activateNativeModules(self) }
      let ibexDelivered = pumpIbexCarrier(self)
      #if FIELD && DEVELOPMENT
        self.worked("input-turn", 0)
      #endif
      #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
        self.fieldCompletionDidRun(session, reported: accepted && publish)
        var needsTake = publish || ibexDelivered
        #if FIELD
          // A layout report can drain an edit without taking its revision.
          if !self.dirtyFields.isEmpty { needsTake = true }
        #endif
        if needsTake {
          self.take()
        } else {
          drainHapticCommands(self)
          drainDeliveryChecks(self)
          drainClipboardWrites(self)
          if ready && accepted { self.drainWorldCommands() }
        }
        if accepted && publish && observeClose { self.recordListCloseWake() }
      #else
        self.take()
      #endif
      self.drainWindowIntents()
      reconcileRefreshHost(self, refreshTurn)
      completion?(ready && accepted && publish && self.session == session)
      #if FIELD
        self.postedRuns -= 1
        #if CAPTURED_SHOWN || CANVAS_FIELD_EVENTS
          self.fieldCompletionInputsDrained(self.postedRuns)
        #endif
      #endif
      #if DEVELOPMENT
        if self.presentationIsSettled { self.afterPresentation?() }
      #endif
    }
    if immediately {
      run()
    } else {
      DispatchQueue.main.async(execute: run)
    }
  }
}

// Without `delivery.json` there is no first-pixel hook; `Links.swift`'s outranks this one.
private func markDeliveryFirstPixel(_: some UIView) {}
private func pumpIbexCarrier(_: some UIView) -> Bool { false }
private func drainDeliveryChecks(_: some UIView) {}
private func drainHapticCommands(_: some UIView) {}
@MainActor private func resumeImageLoadHost(_: some UIView) {}
@MainActor private func beginRefreshPostedTurnHook(_: some UIView) -> UInt64 { 0 }
@MainActor private func reconcileRefreshHost(_: some UIView, _: UInt64) {}
private func sampleScrollGeometry(_: some UIView) {}
private func renewNearbyImagesHook(_: some UIView) {}
private func applyListPlacementsHook(_: some UIView) {}
@MainActor private func finishListRestHook(_: some UIView) {}

private func drainClipboardWrites(_: some UIView) {}

private func completeModuleCommands(_: some UIView, _: Bool) {}

private func activateNativeModules(_: some UIView) {}

@MainActor private func syncScreenRequests(_: some UIView) {}
private func sampleViewGeometry(_: some UIView) -> Bool { false }
@MainActor @inline(__always) func settleFoldDisplay<T: UIView>(_: T) {}
@inline(__always) private func beginHatchBorrow<T: UIView>(_: T) {}
@inline(__always) private func endHatchBorrow<T: UIView>(_: T) {}
@inline(__always) private func withHatchApply<T: UIView, R>(
  _: T, _ body: () throws -> R
) rethrows -> R { try body() }
@inline(__always) private func hatchSessionAlive<T: UIView>(
  _: T, _: UnsafeMutableRawPointer
) -> Bool { true }
@inline(__always) private func hatchObserverAlive<T: UIView>(
  _: T, _: UnsafeMutableRawPointer, _: Snapshot, _: CFRunLoopObserver?
) -> Bool { true }

private func pendingSheetStops(_: some UIView, _: Revision) -> ((SessionView) -> Void)? { nil }

@MainActor private func settleSheetReturn(_: some UIView, _: Bool) {}
