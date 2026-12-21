import ObjectiveC
import UIKit

// Only mounted owners need a pending report. Keep the mount identity here
// and leave geometry with UIKit until the layout callbacks have settled.
@MainActor
private final class OwnerReport {
  static let key = unsafeBitCast(OwnerReport.self, to: UnsafeRawPointer.self)
  weak var host: SessionView?
  var lastSize: CGSize?
  var pending: (node: UInt32, generation: UInt32, visit: UInt64, route: UInt32)?

  func deliver(_ content: SceneContent, publish: @MainActor (SessionView) -> Void = { $0.take() }) {
    guard let mount = pending else { return }
    // Applying a new scene can itself cause the next layout.
    pending = nil
    guard let host, content.host === host,
      let session = host.session, content.window != nil, content.tag == Int(mount.node),
      host.controllers[mount.visit]?.viewIfLoaded === content,
      let current = host.entryByNode[mount.node], current.visit == mount.visit,
      current.route == mount.route, acceptsOwner(host, current.route),
      host.snapshot?.node(mount.node)?.generation == mount.generation
    else { return }
    if current.modal_group != 0 { lastSize = content.bounds.size }
    host.reportContentOwner(
      content, rect: host.entryContent(current), node: mount.node, generation: mount.generation,
      session: session, publish: publish)
    // A bottom inset can change without moving the route or resizing its content.
    refreshFitOwner(host, mount.node)
  }

  static func forContent(_ content: SceneContent) -> OwnerReport {
    if let report = objc_getAssociatedObject(content, key) as? OwnerReport { return report }
    let report = OwnerReport()
    watchOwnerEdge(content) { [weak content] in
      if let content { content.host?.scheduleOwnerReport(content) }
    }
    objc_setAssociatedObject(content, key, report, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return report
  }
}

// UIKit supplies the animation and the destination size together. A plain
// layout pass still waits for safe-area callbacks to settle.
@MainActor func resizingWindowOwner(_ host: SessionView) -> Bool {
  host.rotatingFrom != nil && host.bounds.size != host.viewport
    && UIView.inheritedAnimationDuration > 0
}

@MainActor func animatingSheetResize(_ host: SessionView) -> Bool {
  host.modals.resizingSheet && UIView.inheritedAnimationDuration > 0
}

@MainActor func flushWindowOwner(_ host: SessionView) {
  guard resizingWindowOwner(host), host.navigation.count == 1,
    let nav = host.navigation.values.first, nav.viewIfLoaded?.superview === host,
    let content = nav.topViewController?.viewIfLoaded as? SceneContent,
    content.bounds.size == host.bounds.size, content.host === host
  else { return }
  OwnerReport.forContent(content).deliver(content)
}

// The window revision can replace the stacks. Measure the pages it mounted
// together, after the engine has supplied the new column widths.
@MainActor func flushResizedPages(_ host: SessionView) {
  host.layoutEntries(containersOnly: true)
  host.layoutIfNeeded()
  var changed = false
  for page in host.controllers.values {
    guard let content = page.viewIfLoaded as? SceneContent, content.window != nil else { continue }
    OwnerReport.forContent(content).deliver(content) { _ in changed = true }
  }
  if changed {
    host.acknowledgeViewport?(host.acknowledgement, .beforeWaiting)
    host.take()
  }
}

@MainActor func flushOwnerLayout(_ host: SessionView, _ revision: Revision) -> Bool {
  for entry in revision.entries {
    guard let page = host.controllers[entry.visit], host.isPushing(page),
      let content = page.viewIfLoaded as? SceneContent
    else { continue }
    OwnerReport.forContent(content).deliver(content)
  }
  return host.pendingPushOwner != nil || host.modals.resizingSheet
}

@MainActor func refreshPresentedRoute(_ host: SessionView, _ nav: UINavigationController) {
  guard let content = nav.topViewController?.viewIfLoaded as? SceneContent,
    content.window != nil
  else { return }
  host.scheduleOwnerReport(content)
}

extension SessionView {
  // Coalesce layout and safe-area callbacks for the same mount during apply.
  func scheduleOwnerReport(_ content: SceneContent) {
    guard content.host === self, let node = UInt32(exactly: content.tag),
      let entry = entryByNode[node],
      acceptsOwner(self, entry.route), let generation = snapshot?.node(node)?.generation
    else { return }
    let report = OwnerReport.forContent(content)
    let idle = report.pending == nil
    report.host = self
    report.pending = (node, generation, entry.visit, entry.route)
    // A moving sheet supplies its bounds during layout, including the spring
    // after release. Insets alone can arrive before the new bounds.
    if entry.modal_group != 0, let old = report.lastSize, old != content.bounds.size,
      acknowledgement == nil, !installing, !modals.resizingSheet,
      let page = content.next as? UIViewController, page.inPresentedSheet,
      let nav = page.navigationController, nav.topViewController === page,
      nav.presentedViewController == nil, !nav.isBeingPresented, !nav.isBeingDismissed,
      nav.transitionCoordinator == nil,
      let sheet = nav.presentationController as? UISheetPresentationController,
      sheet.detents.count > 1
    {
      modals.resizingSheet = true
      defer { modals.resizingSheet = false }
      return report.deliver(content)
    }
    guard idle else { return }
    DispatchQueue.main.async { [weak content] in
      guard let content else { return }
      // UIKit can queue page layout before the new window insets arrive.
      // Yield once to the queued resize, keeping the same pending mount.
      if let host = report.host, host.viewportUpdatePending, host.bounds.size != host.viewport,
        host.rotatingFrom == nil
      {
        DispatchQueue.main.async { [weak content] in
          if let content { report.deliver(content) }
        }
      } else {
        report.deliver(content)
      }
    }
  }

  func reportContentOwner(
    _ content: UIView, rect: CGRect, node: UInt32, generation: UInt32,
    session: UnsafeMutableRawPointer, publish: @MainActor (SessionView) -> Void = { $0.take() }
  ) {
    let bounds = content.bounds
    guard bounds.width > 0, bounds.height > 0, rect.width > 0, rect.height > 0 else { return }
    guard let controller = content.next as? UIViewController, controller.viewIfLoaded === content
    else { return }
    let cover = viewportCover
    let guide =
      cover || rect == bounds
      ? nil
      : UIEdgeInsets(
        top: max(0, rect.minY - bounds.minY), left: max(0, rect.minX - bounds.minX),
        bottom: max(0, bounds.maxY - rect.maxY), right: max(0, bounds.maxX - rect.maxX))
    guard
      let result = submitControllerSample(
        controller, content, node, generation, session, guide: guide,
        cover: cover && !controller.inPresentedSheet)
    else { return }
    guard result >= 0 else { return refuse(sessionError()) }
    let measured = sampleViewGeometry(self)
    if result > 0, acknowledgement != nil, isPushing(controller) {
      pendingPushOwner = controller
    }
    if result > 0 || measured { publish(self) }
    // Cover can change only the inset terms, with no new scene to take.
    if result == 0 { refreshScrollTerms(self, within: content) }
  }
}

@inline(__always) private func sampleViewGeometry<T: UIView>(_: T) -> Bool { false }
@inline(__always) private func refreshFitOwner(_: some UIView, _: UInt32) {}
