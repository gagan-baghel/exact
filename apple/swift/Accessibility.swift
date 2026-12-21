import UIKit

#if AUTHORED_INERT
  extension SessionView {
    func inertGateProjection(_ scene: Snapshot, _ roots: [UInt32]?) -> (
      [UInt32], (UInt32) -> Bool, (UInt32) -> Bool
    ) {
      guard let roots, !roots.isEmpty else { return ([], scene.inert, scene.inert) }
      var pending = roots.reversed().map { ($0, Optional<Bool>.none) }
      var order: [UInt32] = []
      var resolved: [UInt32: Bool] = [:]
      #if DEVELOPMENT
        let observation = argument("--observe-status")
        var reads = 0
        var ancestorQueries = 0
      #endif
      func readAncestors(_ id: UInt32) -> Bool {
        #if DEVELOPMENT
          ancestorQueries += 1
        #endif
        return scene.inert(id)
      }
      #if NAVIGATION
        let entries = Set(scene.entries.map(\.node))
      #endif
      while let (id, inherited) = pending.popLast() {
        guard resolved[id] == nil else { continue }
        #if DEVELOPMENT
          reads += 1
        #endif
        guard let node = scene.node(id) else { continue }
        let inert: Bool
        if inherited == nil {
          inert = readAncestors(id)
        } else if inherited == true || node.flags & SceneFlag.authoredInert != 0 {
          inert = true
        } else {
          #if NAVIGATION
            // UIKit admits push entries only. Entry roots can add scene-owned coverage.
            #if DEVELOPMENT
              reads += 1
            #endif
            let covered: ExactSceneCovered? = scene.row(id, .covered)
            inert = covered?.whole == 1 || (entries.contains(id) && readAncestors(id))
          #else
            inert = false
          #endif
        }
        resolved[id] = inert
        order.append(id)
        #if DEVELOPMENT
          reads += 1
        #endif
        pending.append(contentsOf: scene.children(id).reversed().map { ($0, inert) })
      }
      #if DEVELOPMENT
        if let observation {
          NSLog("Exact status %@ gate-reads %ld %ld", observation, reads, ancestorQueries)
        }
      #endif
      let effective = { (id: UInt32) in resolved[id] ?? scene.inert(id) }
      return (order, effective, effective)
    }
  }
#endif
#if ACCESSIBILITY
  extension SceneRole {
    fileprivate var hidesChildren: Bool { control || self == .image }
  }

  extension SessionView {
    func authored(_ id: UInt32) -> ExactSceneAuthored? { snapshot?.row(id, .authored) }
    func accessState(_ id: UInt32) -> UInt32 { authored(id)?.state ?? 0 }
    private func hidesAccess(_ state: UInt32) -> Bool {
      state & (SceneState.hidden | SceneState.displayNone) != 0
    }
    private func accessHidden(_ id: UInt32) -> Bool { hidesAccess(accessState(id)) }
    private func accessExposed(_ id: UInt32, in scene: Snapshot) -> Bool {
      scene.node(id) != nil && !scene.inert(id) && !accessHidden(id)
    }
    private func statusExposed(_ id: UInt32, _ role: SceneRole, in scene: Snapshot) -> Bool {
      guard role == .status, let view = views[id], chromeOwnsReadoutView(self, id, view),
        let inert = chromeReadoutInert(self, id, scene)
      else { return accessExposed(id, in: scene) }
      return !inert && !accessHidden(id)
    }
    func accessPathHidden(_ id: UInt32, in scene: Snapshot, covered: Set<UInt32>?) -> Bool {
      var at = Int64(id)
      while let node = UInt32(exactly: at) {
        if accessHidden(node) || covered?.contains(node) == true { return true }
        at = scene.parent(node)
      }
      return false
    }
    private func accessReachable(_ id: UInt32, in scene: Snapshot, covered: Set<UInt32>?) -> Bool {
      var at = Int64(id)
      while let node = UInt32(exactly: at) {
        guard covered?.contains(node) != true, accessExposed(node, in: scene),
          !nativeDialogOwnsAccessibility(node), node == id || !scene.role(node).hidesChildren
        else { return false }
        at = scene.parent(node)
      }
      return true
    }
    private func clearContainerElements(_ object: NSObject) {
      guard containerAccess.remove(ObjectIdentifier(object)) != nil else { return }
      object.accessibilityElements = nil
      setAutomationElements(object, nil)
    }
    func resetRecycledAccess(_ id: UInt32, _ view: UIView) {
      if let element = accessObjects.removeValue(forKey: id)?.1 {
        containerAccess.remove(ObjectIdentifier(element))
      }
      syncSeparatorHook(self, view, id, true)
      view.accessibilityValue = nil
      presentedStates.removeValue(forKey: id)
      liveRegionCadence.removeValue(forKey: id)
      containerAccess.remove(ObjectIdentifier(view))
      view.accessibilityContainerType = .none
      view.accessibilityViewIsModal = false
    }
    /// Debounces rapid streaming live-region announcements so 60 tokens/s updates
    /// announce on sentence boundaries, completion, or >= 350ms settle intervals.
    func shouldAnnounceLiveText(
      _ id: UInt32, _ text: String, settled: Bool, now: TimeInterval, forceDuplicate: Bool = false
    ) -> Bool {
      guard !text.isEmpty else { return false }
      let previous = liveRegionCadence[id]
      if !forceDuplicate && previous?.1 == text { return false }
      let boundary = text.last.map { ".!?\n".contains($0) } ?? false
      let elapsed = previous.map { now - $0.0 } ?? 1.0
      guard settled || boundary || elapsed >= 0.35 else { return false }
      liveRegionCadence[id] = (now, text)
      return true
    }
    func accessValue(_ id: UInt32) -> Float { Float(authored(id)?.value ?? 0) / 1_000_000 }
    func progressType(_ n: ExactSceneNode) -> UIView.Type? {
      guard n.kind == SceneKind.progress.rawValue else { return nil }
      return accessState(n.node) & SceneState.valued != 0
        ? UIProgressView.self : UIActivityIndicatorView.self
    }
    func recreatesOnState(_ id: UInt32) -> Bool { false }
    func presentAccess(_ view: UIView, _ id: UInt32, inert: @autoclosure () -> Bool? = nil) {
      guard let snapshot = snapshot, let n = snapshot.node(id) else { return }
      let role = snapshot.role(id)
      let state = accessState(id)
      let previous = presentedStates.updateValue(state, forKey: id) ?? 0
      var traits = role.access?.traits ?? role.traits(for: n.kind)
      traits.formUnion(stateTraits(state))
      if n.flags & SceneFlag.disabled != 0 {
        traits.insert(.notEnabled)
      }
      lazy var name = snapshot.name(id)
      if let bar = view as? UIProgressView {
        bar.setProgress(accessValue(id), animated: false)
      } else if let spinner = view as? UIActivityIndicatorView {
        // UIKit's own name, "In progress", where the author gave none; no trait.
        traits = []
        spinner.accessibilityLabel = name.isEmpty ? nil : name
        if !spinner.isAnimating { spinner.startAnimating() }
      } else if role == .separator {
        view.isAccessibilityElement = state & SceneState.valued != 0 || !name.isEmpty
        view.accessibilityValue = rangeValue(id, role, state)
      } else if previous & SceneState.valued != 0 {
        view.accessibilityValue = nil
      }
      if n.kind == SceneKind.button.rawValue, let button = view as? UIButton {
        let selected = traits.contains(.selected)
        if button.isSelected != selected { button.isSelected = selected }
      }
      setSceneTraits(self, view, traits)
      view.semanticContentAttribute =
        n.flags & SceneFlag.layoutRtl != 0 ? .forceRightToLeft : .unspecified
      #if STATUS_ANNOUNCEMENTS
        if (role == .status || role == .alert) && name.isEmpty {
          view.accessibilityLabel = snapshot.text(id)
        }
      #endif
      if let access = role.access, !access.element {
        let silent = access.container == .none && access.traits.isEmpty && !access.modal
        let active = !silent && !(access.named && name.isEmpty)
        view.isAccessibilityElement = false
        view.accessibilityContainerType = active ? access.container : .none
        view.accessibilityViewIsModal = active && access.modal
        if !active {
          clearContainerElements(view)
        } else {
          containerAccess.insert(ObjectIdentifier(view))
        }
      } else if containerAccess.contains(ObjectIdentifier(view)) {
        view.accessibilityContainerType = .none
        view.accessibilityViewIsModal = false
        clearContainerElements(view)
      }
      #if !ACCESSIBILITY_HIDDEN
        view.accessibilityElementsHidden =
          (inert() ?? chromeReadoutInert(self, id, snapshot) ?? snapshot.inert(id))
          || hidesAccess(state)
      #endif
      if role == .separator || previous & SceneState.valued != 0 {
        syncSeparatorHook(self, view, id, false)
      }
    }
    private func rangeValue(_ id: UInt32, _ role: SceneRole, _ state: UInt32) -> String? {
      guard role.access?.percent == true, state & SceneState.valued != 0 else { return nil }
      return NumberFormatter.localizedString(
        from: NSNumber(value: accessValue(id)), number: .percent)
    }
    func accessibleTree(_ root: UInt32?, forAutomation: Bool = false) -> [Any] {
      guard let snapshot = snapshot else { return [] }
      let covered = coveredControllerRoots(self)
      // UIKit can request a sheet or route directly, below a hidden group.
      if let root, let parent = UInt32(exactly: snapshot.parent(root)),
        accessPathHidden(parent, in: snapshot, covered: covered)
      {
        return []
      }
      var modal: Any?
      func modalScoped(_ elements: [Any]) -> [Any] {
        guard
          let top = elements.last(where: { ($0 as? NSObject)?.accessibilityViewIsModal == true })
        else { return elements }
        return [top]
      }
      func accessContent(_ ids: [UInt32]) -> [Any] {
        ids.flatMap { id -> [Any] in
          guard covered?.contains(id) != true, accessExposed(id, in: snapshot) else { return [] }
          let role = snapshot.role(id)
          let children = { accessContent(snapshot.children(id)) }
          // UIKit owns the presented subtree. A sheet asks for its own contents.
          if nativeDialogOwnsAccessibility(id) { return id == root ? children() : [] }
          if spokenByParagraph(self, id, forAutomation) { return children() }
          if role == .separator && accessState(id) & SceneState.valued == 0
            && snapshot.name(id).isEmpty
          {
            return children()
          }
          if role == .none {
            if let view = views[id], isNativeViewHook(self, view) || isSystemPicker(self, view) {
              return [view]
            }
            return identifiedContainer(id, forAutomation: forAutomation, children: children)
              ?? children()
          }
          if let access = role.access, !access.element {
            let name = snapshot.name(id)
            let silent = access.container == .none && access.traits.isEmpty && !access.modal
            if silent || (access.named && name.isEmpty) {
              return identifiedContainer(id, forAutomation: forAutomation, children: children)
                ?? children()
            }
            if let view = views[id] {
              if view.accessibilityViewIsModal { modal = view }
              let kids = modalScoped(children())
              containerAccess.insert(ObjectIdentifier(view))
              setContainerElements(view, kids, forAutomation: forAutomation)
              return [view]
            }
            guard let container = accessObject(id) else { return children() }
            container.isAccessibilityElement = false
            container.accessibilityLabel = name
            container.accessibilityTraits = access.traits
            container.accessibilityValue = nil
            container.accessibilityContainerType = access.container
            container.accessibilityViewIsModal = access.modal
            if container.accessibilityViewIsModal { modal = container }
            let kids = modalScoped(children())
            containerAccess.insert(ObjectIdentifier(container))
            setContainerElements(
              container, kids, forAutomation: forAutomation, modal: modal as? NSObject)
            return [container]
          }
          let element: NSObject
          if let view = views[id] {
            element = view
          } else {
            guard let synthesized = accessObject(id) else { return [] }
            let state = accessState(id)
            synthesized.isAccessibilityElement = true
            synthesized.accessibilityLabel = snapshot.name(id)
            #if STATUS_ANNOUNCEMENTS
              if (role == .status || role == .alert) && synthesized.accessibilityLabel == "" {
                synthesized.accessibilityLabel = snapshot.text(id)
              }
            #endif
            synthesized.accessibilityTraits =
              (role.access?.traits ?? role.traits(for: snapshot.node(id)?.kind)).union(
                stateTraits(state))
            synthesized.accessibilityValue = rangeValue(id, role, state)
            synthesized.accessibilityContainerType = .none
            synthesized.accessibilityViewIsModal = false
            clearContainerElements(synthesized)
            element = synthesized
          }
          if forAutomation && role.hidesChildren {
            setAutomationElements(
              element, role.control ? children() : [], modal: modal as? NSObject)
          }
          return [element] + (role.hidesChildren ? [] : children())
        }
      }
      let content = accessContent(
        root.map { [$0] } ?? snapshot.all.filter { snapshot.parent($0) < 0 })
      if let modal = modal { return [modal] }
      return content
    }
    private func nativeDialogOwnsAccessibility(_ id: UInt32) -> Bool {
      #if ALERTS
        return dialogues.row(id)?.commanded == 1
      #else
        return false
      #endif
    }
    /// Keep the object that speaks for a viewless node across changes to its state.
    func accessObject(_ id: UInt32) -> UIAccessibilityElement? {
      guard let snapshot = snapshot, let n = snapshot.node(id), let (parent, frame) = placement(id)
      else { return nil }
      let safeFrame =
        frame.origin.x.isFinite && frame.origin.y.isFinite && frame.size.width.isFinite
          && frame.size.height.isFinite ? frame : .zero
      let held = accessObjects[id].flatMap {
        if $0.0 == n.generation { return $0.1 }
        containerAccess.remove(ObjectIdentifier($0.1))
        return nil
      }
      let element = held ?? UIAccessibilityElement(accessibilityContainer: parent)
      accessObjects[id] = (n.generation, element)
      element.accessibilityContainer = parent
      element.accessibilityFrameInContainerSpace = safeFrame
      element.accessibilityIdentifier = testIdentifier(id) ?? String(id)
      return element
    }
    func announceModal() {
      guard let snapshot = snapshot, openModal != nil || snapshot.hasModal else { return }
      let covered = coveredControllerRoots(self)
      let open = snapshot.order.last {
        snapshot.role($0).access?.modal == true
          && accessReachable($0, in: snapshot, covered: covered)
      }
      guard open != openModal else { return }
      openModal = open
      let argument = open.flatMap { id in
        accessibleTree(nil).first { object in
          guard let element = object as? NSObject else { return false }
          return element === views[id] || element === accessObjects[id]?.1
        }
      }
      UIAccessibility.post(notification: .screenChanged, argument: argument)
      #if DEVELOPMENT
        announcements.append([
          "notification": "screenChanged",
          "label": (argument as? NSObject)?.accessibilityLabel ?? "",
        ])
      #endif
    }
    #if STATUS_ANNOUNCEMENTS
      // An alert can group a title and a description. Announce them together
      // without reading controls, hidden content or a nested live region twice.
      private func alertText(_ id: UInt32, in scene: Snapshot, covered: Set<UInt32>?) -> String {
        var pending = [id]
        var parts: [String] = []
        while let child = pending.popLast() {
          let role = scene.role(child)
          if child != id {
            guard !role.hidesChildren, role != .alert, role != .status,
              covered?.contains(child) != true, accessExposed(child, in: scene),
              accessState(child) & SceneState.liveOff == 0
            else { continue }
          }
          let text = scene.text(child)
          if !text.isEmpty {
            parts.append(text)
          } else {
            pending.append(contentsOf: scene.children(child).reversed())
          }
        }
        return parts.isEmpty ? scene.name(id) : parts.joined(separator: " ")
      }

      func statusProjection(
        _ scene: Snapshot, _ revision: Revision, moved: [UInt32], entries: [UInt32], inert: [UInt32]
      ) -> ([UInt32]) -> Void {
        let inputs =
          revision.nodes.map(\.node) + revision.roles.map(\.node) + revision.texts.map(\.node)
          + revision.removals.compactMap { row -> UInt32? in
            guard row.table == SceneTable.node.rawValue || row.table == SceneTable.text.rawValue
            else { return nil }
            return UInt32(exactly: row.key)
          }
        let gates = revision.roles.filter { row in
          hidesAccess(row.state) != accessHidden(row.node)
            || SceneRole(rawValue: row.role)?.hidesChildren != scene.role(row.node).hidesChildren
        }.map(\.node)
        let removedGates = revision.removals.compactMap { row -> UInt32? in
          guard let id = UInt32(exactly: row.key) else { return nil }
          return row.table == SceneTable.authored.rawValue
            && (accessHidden(id) || scene.role(id).hidesChildren) ? id : nil
        }
        #if NAV_CHROME
          let coverage =
            revision.covered.map(\.node)
            + revision.removals.compactMap { row -> UInt32? in
              guard let id = UInt32(exactly: row.key) else { return nil }
              if row.table == SceneTable.covered.rawValue { return id }
              guard chromeReadoutsEnabled(self), row.table == SceneTable.chromeitem.rawValue,
                let old: ExactSceneChromeItem = scene.row(id, .chromeitem),
                (old.flags & chromeReadoutFlag) != 0
              else { return nil }
              return id
            }
            + (chromeReadoutsEnabled(self)
              ? revision.chrome_items.compactMap {
                ($0.flags & chromeReadoutFlag) != 0 ? $0.node : nil
              } : [])
        #else
          let coverage: [UInt32] = []
        #endif
        let roots = moved + entries + gates + removedGates + coverage
        func candidates(_ affected: [UInt32]) -> [UInt32] {
          var seen = Set<UInt32>()
          let changed = (inputs + affected).filter { seen.insert($0).inserted }
          // A text-only patch need not repeat the containing alert row.
          var parents = Set<UInt32>()
          var alerts: [UInt32] = []
          for id in changed where scene.node(id) != nil {
            var parent = scene.parent(id)
            while let ancestor = UInt32(exactly: parent), parents.insert(ancestor).inserted {
              let role = scene.role(ancestor)
              if role == .alert && seen.insert(ancestor).inserted { alerts.append(ancestor) }
              if role.hidesChildren || role == .alert || role == .status { break }
              parent = scene.parent(ancestor)
            }
          }
          return changed + alerts
        }
        func status(_ id: UInt32, _ covered: Set<UInt32>?) -> (UInt32, String)? {
          guard let node = scene.node(id), covered?.contains(id) != true else { return nil }
          let role = scene.role(id)
          guard role == .status || role == .alert, statusExposed(id, role, in: scene),
            accessState(id) & SceneState.liveOff == 0
          else { return nil }
          var parent = scene.parent(id)
          while parent >= 0 {
            let ancestor = UInt32(parent)
            guard covered?.contains(ancestor) != true else { return nil }
            guard !accessHidden(ancestor), !scene.role(ancestor).hidesChildren else { return nil }
            #if ALERTS
              if nativeDialogOwnsAccessibility(ancestor) {
                guard let controller = dialogues.controllers[ancestor],
                  !(controller is UIAlertController),
                  controller.presentingViewController != nil, !controller.isBeingDismissed,
                  controller.viewIfLoaded?.window != nil
                else { return nil }
              }
            #endif
            parent = scene.parent(ancestor)
          }
          return (
            node.generation,
            role == .alert ? alertText(id, in: scene, covered: covered) : scene.text(id)
          )
        }
        let before = scene.subtree(roots)
        #if AUTHORED_INERT
          let beforeInert = !inert.isEmpty ? scene.subtree(inert) : []
          let previous = candidates(beforeInert.isEmpty ? before : before + beforeInert)
        #else
          let previous = candidates(before)
        #endif
        let previousCover = previous.isEmpty ? nil : coveredControllerRoots(self)
        let prior = Dictionary(
          uniqueKeysWithValues: previous.compactMap { id in
            status(id, previousCover).map { (id, $0) }
          })
        let priorAlerts = previous.filter { scene.node($0) != nil && scene.role($0) == .alert }
        return { inertNodes in
          let after = scene.subtree(roots)
          #if AUTHORED_INERT
            let scope = !inertNodes.isEmpty ? after + inertNodes : after
          #else
            let scope = after
          #endif
          let visits = candidates(scope + priorAlerts)
          #if DEVELOPMENT || STATUS_OBSERVATION
            let observation = argument("--observe-status")
          #endif
          #if STATUS_OBSERVATION
            if let observation { self.observeStatusProjection(observation) }
          #endif
          #if DEVELOPMENT
            if let observation {
              #if AUTHORED_INERT
                NSLog(
                  "Exact status %@ work %ld %ld %ld %ld %ld", observation, inputs.count,
                  before.count + beforeInert.count, previous.count, scope.count, visits.count)
                NSLog(
                  "Exact status %@ inert %ld", observation, beforeInert.count + inertNodes.count)
              #else
                NSLog(
                  "Exact status %@ work %ld %ld %ld %ld %ld", observation, inputs.count,
                  before.count, previous.count, after.count, visits.count)
              #endif
            }
          #endif
          // What changed is read against the scene held before; what is announced goes
          // in the applied scene's order, whichever row named it. An id says which node
          // and never which is announced first.
          let now = CACurrentMediaTime()
          let currentCover = visits.isEmpty ? nil : coveredControllerRoots(self)
          let changed = visits.compactMap { id -> (UInt32, String, Bool)? in
            guard let (generation, text) = status(id, currentCover), !text.isEmpty,
              prior[id]?.0 != generation || prior[id]?.1 != text
            else { return nil }
            let revealed = prior[id] == nil || prior[id]?.0 != generation
            let state = self.accessState(id)
            let urgent =
              state & SceneState.liveAssertive != 0
              || (scene.role(id) == .alert && state & SceneState.livePolite == 0)
            guard
              self.shouldAnnounceLiveText(
                id, text, settled: revealed || urgent, now: now, forceDuplicate: revealed)
            else {
              return nil
            }
            return (id, text, urgent)
          }
          // One status needs no order; of several, each is placed.
          let placed = changed.map {
            (changed.count < 2 ? 0 : scene.place($0.0) ?? Int.max, $0.1, $0.2)
          }
          for (_, text, urgent) in placed.sorted(by: { $0.0 < $1.0 }) {
            let attributes: [NSAttributedString.Key: Any] =
              if #available(iOS 17, *) {
                [
                  .accessibilitySpeechAnnouncementPriority: urgent
                    ? UIAccessibilityPriority.high : UIAccessibilityPriority.low
                ]
              } else {
                [.accessibilitySpeechQueueAnnouncement: !urgent]
              }
            #if STATUS_OBSERVATION && !STATUS_POST_OMITTED
              UIAccessibility.post(
                notification: .announcement,
                argument: self.observeStatusArgument(observation, text, attributes))
            #elseif !STATUS_POST_OMITTED
              UIAccessibility.post(
                notification: .announcement,
                argument: NSAttributedString(string: text, attributes: attributes))
              #if DEVELOPMENT
                if let observation { NSLog("Exact status %@ post %@", observation, text) }
              #endif
            #endif
          }
        }
      }
    #endif
    #if ACCESSIBILITY_HIDDEN
      func hiddenProjection(_ scene: Snapshot, _ revision: Revision) -> (
        (UInt32, ((UInt32) -> Bool)?) -> Void, () -> Void
      ) {
        let changed =
          revision.roles.filter { hidesAccess($0.state) != accessHidden($0.node) }
          .map(\.node)
          + revision.removals.compactMap {
            guard $0.table == SceneTable.authored.rawValue, let id = UInt32(exactly: $0.key) else {
              return nil
            }
            return accessHidden(id) ? id : nil
          }
        var resolved: [Int64: Bool] = [-1: false]
        var projected = Set<UInt32>()
        func concealed(_ id: Int64) -> Bool {
          if let known = resolved[id] { return known }
          worked("hidden-read", UInt32(id))
          let hidden = accessHidden(UInt32(id)) || concealed(scene.parent(id))
          resolved[id] = hidden
          return hidden
        }
        func project(_ id: UInt32, _ inert: ((UInt32) -> Bool)? = nil) -> Bool {
          guard projected.insert(id).inserted else { return false }
          guard let view = views[id] else { return true }
          let hidden =
            (inert?(id) ?? chromeReadoutInert(self, id, scene) ?? scene.inert(id))
            || concealed(Int64(id))
          if view.accessibilityElementsHidden != hidden {
            view.accessibilityElementsHidden = hidden
          }
          return true
        }
        return (
          { _ = project($0, $1) },
          {
            var pending = changed
            while let id = pending.popLast() {
              self.worked("hidden-visit", id)
              if project(id) { pending.append(contentsOf: scene.children(id)) }
            }
          }
        )
      }
    #endif
    func clearAccessibilityState() {
      accessObjects.removeAll()
      presentedStates.removeAll()
      liveRegionCadence.removeAll()
      containerAccess.removeAll()
      openModal = nil
    }
  }
  func disposeAccess(_ view: SessionView) { view.clearAccessibilityState() }
#endif

@MainActor
func coveredControllerRoots(_ host: SessionView) -> Set<UInt32>? {
  let covered = coveredSearchRoots(host)
  guard let panes = coveredArrangementRoots(host) else { return covered }
  return covered?.union(panes) ?? panes
}

private func coveredArrangementRoots(_: some UIView) -> Set<UInt32>? { nil }
@inline(__always) func coveredSearchRoots<T: UIView>(_: T) -> Set<UInt32>? { nil }
private func syncSeparatorHook(_: some UIView, _: UIView, _: UInt32, _: Bool) {}
private func isNativeViewHook(_: some UIView, _: UIView) -> Bool { false }
private func spokenByParagraph(_: some UIView, _: UInt32, _: Bool) -> Bool { false }

private func isSystemPicker(_: some UIView, _: UIView) -> Bool { false }

@MainActor @inline(__always)
private func setSceneTraits<T: UIView>(_: T, _ view: UIView, _ traits: UIAccessibilityTraits) {
  view.accessibilityTraits = traits
}

@MainActor private func chromeReadoutsEnabled(_: some UIView) -> Bool { false }
@MainActor private func chromeOwnsReadoutView(_: some UIView, _: UInt32, _: UIView) -> Bool {
  false
}
@MainActor private func chromeReadoutInert(_: some UIView, _: UInt32, _: Snapshot) -> Bool? { nil }
