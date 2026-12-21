import UIKit

@MainActor
func splitPreference(_ host: SessionView) -> UInt32 {
  host.traitCollection.horizontalSizeClass == .compact ? 1 << 30 : 0
}

/// Instance-owned adaptive multi-column split presenter (`LLP 1212.000` D2, `LLP 1212.003` D2; `P9`).
@MainActor
final class SplitHost {
  // UIKit puts Show Sidebar on the secondary navigation item. A blank
  // controller supplies that item without creating a route or a Back step.
  private final class EmptyDetail: UIViewController {}

  private func showEmptyDetail(in navigation: UINavigationController) {
    guard !(navigation.topViewController is EmptyDetail) else { return }
    if let results = searchDetailStack(navigation, []) {
      if navigation.viewControllers != results {
        navigation.setViewControllers(results, animated: false)
      }
      return
    }
    navigation.setViewControllers([EmptyDetail()], animated: false)
    navigation.setNavigationBarHidden(false, animated: false)
  }

  private var columnNavs: [UInt64: UINavigationController] = [:]
  private var activeColumns: [UInt32: [UInt32]] = [:]
  private var fallbackWidths: [UInt32: [UInt32: (width: CGFloat, min: CGFloat, max: CGFloat)]] = [:]

  private func key(_ outlet: UInt32, _ column: UInt32) -> UInt64 {
    (UInt64(outlet) << 8) | UInt64(column)
  }

  func columnCount(outlet: UInt32) -> Int {
    activeColumns[outlet]?.count ?? 0
  }

  func allSecondaryNavs() -> [UINavigationController] {
    Array(columnNavs.values)
  }

  func nav(outlet: UInt32, column: UInt32) -> UINavigationController? {
    columnNavs[key(outlet, column)]
  }

  func owner(of nav: UINavigationController) -> (outlet: UInt32, column: UInt32)? {
    guard let entry = columnNavs.first(where: { $0.value === nav }) else { return nil }
    return (outlet: UInt32(entry.key >> 8), column: UInt32(entry.key & 0xff))
  }

  // UIKit ends editing when the old stack detaches its page. Keep the app's
  // editing subtree in the same window until the new stack mounts that page.
  private func carryEditor(_ page: UIViewController, in host: SessionView) -> (() -> Void)? {
    guard let root = page.viewIfLoaded as? SceneContent, let window = host.window,
      root.window === window
    else {
      return nil
    }
    func editing(_ view: UIView) -> Bool {
      if view.isFirstResponder && (view is UITextField || view is UITextView) { return true }
      return view.subviews.contains(where: editing)
    }
    let children = root.subviews
    guard let index = children.firstIndex(where: editing) else { return nil }
    let body = children[index]
    host.addSubview(body)
    return { root.insertSubview(body, at: min(index, root.subviews.count)) }
  }

  func syncColumns(
    _ view: SessionView,
    outlet: UInt32,
    entries: [ExactSceneEntry],
    animatePush: Bool = false,
    buildController: (ExactSceneEntry) -> UIViewController,
    makeNavController: (UInt32) -> UINavigationController
  ) -> Bool {
    guard entries.contains(where: { $0.column != 0 }) else {
      // Keep the sidebar attached when the selection clears. Layout checks
      // the current projection even when no route changed.
      if activeColumns[outlet] == [0, 1], entries.count == 1, let root = entries.first,
        let secondary = nav(outlet: outlet, column: 1), secondary.splitViewController != nil,
        view.navigation[outlet]?.topViewController === buildController(root),
        view.routeSplitWidths()[root.route] != nil
      {
        showEmptyDetail(in: secondary)
        return false
      }
      if activeColumns[outlet] == [0, 1],
        let top = nav(outlet: outlet, column: 1)?.topViewController,
        let last = entries.last, let primary = view.navigation[outlet],
        top === buildController(last), let restore = carryEditor(top, in: view)
      {
        teardownSecondaryColumns(outlet: outlet)
        primary.setViewControllers(entries.map(buildController), animated: false)
        primary.view.layoutIfNeeded()
        restore()
        return true
      }
      teardownSecondaryColumns(outlet: outlet)
      return false
    }
    var grouped: [UInt32: [UIViewController]] = [:]
    var specs: [UInt32: (width: CGFloat, min: CGFloat, max: CGFloat)] = [:]
    let authored = view.routeSplitWidths()
    for entry in entries {
      grouped[entry.column, default: []].append(buildController(entry))
      if specs[entry.column] == nil, let spec = authored[entry.route] {
        specs[entry.column] = spec
      }
    }
    let activeCols = grouped.keys.sorted()
    var restore: (() -> Void)?
    if activeColumns[outlet] == nil, activeCols == [0, 1], let detail = grouped[1]?.last,
      detail === view.navigation[outlet]?.topViewController
    {
      restore = carryEditor(detail, in: view)
    }
    defer { restore?() }
    let canAnimate = animatePush && activeColumns[outlet] == activeCols
    activeColumns[outlet] = activeCols
    fallbackWidths[outlet] = specs
    for existing in Array(columnNavs.keys)
    where (existing >> 8) == UInt64(outlet) && !activeCols.contains(UInt32(existing & 0xff)) {
      removeNav(forKey: existing)
    }
    let frames = computeFrames(view: view, outlet: outlet, activeCols: activeCols)
    for (col, frame) in zip(activeCols, frames) {
      let stack = grouped[col] ?? []
      let nav: UINavigationController
      if col == 0, let primary = view.navigation[outlet] {
        nav = primary
      } else {
        let k = key(outlet, col)
        nav =
          columnNavs[k]
          ?? makeNav(view: view, outlet: outlet, frame: frame, factory: makeNavController)
        columnNavs[k] = nav
      }
      let visible = view.columnStack(stack, on: nav, column: col)
      guard nav.viewControllers != visible else { continue }
      if canAnimate, col != 0, let entry = entries.last, entry.column == col,
        let current = view.settledTop(nav)
      {
        if view.stagePop(visible, on: nav, from: current, outlet: outlet) { continue }
        if let destination = view.singlePush(visible, on: nav), destination === stack.last {
          view.pushAnimated(destination, entry, on: nav)
          continue
        }
      }
      view.installStack(visible, on: nav, entries: entries.filter { $0.column == col })
    }
    place(view, outlet, activeCols, frames)
    for col in activeCols {
      let nav = col == 0 ? view.navigation[outlet] : columnNavs[key(outlet, col)]
      nav?.view.layoutIfNeeded()
    }
    return true
  }

  func layoutColumns(_ view: SessionView, outlet: UInt32) {
    let secondary = nav(outlet: outlet, column: 1)
    let empty =
      activeColumns[outlet] == [0, 1]
      && (secondary?.topViewController is EmptyDetail
        || searchDetailBase(secondary?.topViewController) == 0)
    // With no selected visit the primary owns search in both sizes. A compact
    // detail controller would displace that primary when UIKit collapses.
    var searching = false
    if let secondary, let primary = view.navigation[outlet],
      let split = primary.splitViewController, split.viewController(for: .secondary) === secondary
    {
      searching =
        empty && primary.viewControllers.count == 1
        && primary.topViewController?.navigationItem.searchController?.isActive == true
      let compact = searching ? nil : secondary
      if !split.isCollapsed && split.viewController(for: .compact) !== compact {
        split.setViewController(compact, for: .compact)
      }
    }
    if activeColumns[outlet] == nil || empty {
      // A projected detail needs a native stack, even before its first visit.
      guard
        let frames = emptyDetailFrames(
          view, outlet: outlet, searching: searching,
          projected: {
            engineSplitColumnFrames(view, activeCols: [0, 1], height: view.bounds.height)
          })
      else {
        if secondary != nil { teardownSecondaryColumns(outlet: outlet) }
        return
      }
      if frames.isEmpty { return }
      if secondary == nil {
        activeColumns[outlet] = [0, 1]
        let navigation = makeNav(
          view: view, outlet: outlet, frame: frames[1], factory: view.makeNavigationController)
        columnNavs[key(outlet, 1)] = navigation
        showEmptyDetail(in: navigation)
      }
      place(view, outlet, [0, 1], frames)
      return
    }
    guard let activeCols = activeColumns[outlet], activeCols.count > 1 else { return }
    let frames = computeFrames(view: view, outlet: outlet, activeCols: activeCols)
    guard frames.count == activeCols.count else { return }
    place(view, outlet, activeCols, frames)
  }

  private func place(
    _ view: SessionView, _ outlet: UInt32, _ activeCols: [UInt32], _ frames: [CGRect]
  ) {
    if let primary = view.navigation[outlet], let secondary = columnNavs[key(outlet, 1)],
      shareSplitColumns(primary, secondary, activeCols == [0, 1] ? frames : [])
    {
      return
    }
    for (col, frame) in zip(activeCols, frames) {
      let nav = col == 0 ? view.navigation[outlet] : columnNavs[key(outlet, col)]
      guard let nav else { continue }
      let host = columnContainer(nav)
      if host.view.frame != frame {
        host.view.frame = frame
        host.view.layoutIfNeeded()
      }
    }
  }

  func teardownSecondaryColumns(outlet: UInt32) {
    activeColumns.removeValue(forKey: outlet)
    fallbackWidths.removeValue(forKey: outlet)
    for k in Array(columnNavs.keys) where (k >> 8) == UInt64(outlet) { removeNav(forKey: k) }
  }

  func dispose() {
    for k in Array(columnNavs.keys) { removeNav(forKey: k) }
    activeColumns.removeAll()
    fallbackWidths.removeAll()
  }

  private func computeFrames(view: SessionView, outlet: UInt32, activeCols: [UInt32]) -> [CGRect] {
    let totalWidth = max(0, view.bounds.width)
    let height = max(0, view.bounds.height)
    let engineFrames = engineSplitColumnFrames(view, activeCols: activeCols, height: height)
    if engineFrames.count == activeCols.count {
      fallbackWidths.removeValue(forKey: outlet)
      return engineFrames
    }
    // After a measured placement, missing rows can mean the engine
    // has folded the stack but the host still has two controllers.
    guard let specs = fallbackWidths[outlet] else { return [] }
    let rtl = view.effectiveUserInterfaceLayoutDirection == .rightToLeft
    var cursor: CGFloat = 0
    return activeCols.enumerated().map { index, column in
      let remaining = activeCols.count - index - 1
      let available = max(0, totalWidth - cursor - CGFloat(remaining))
      var width = available
      if remaining > 0 {
        let spec = specs[column]
        var preferred = spec?.width ?? min(320, totalWidth / CGFloat(activeCols.count))
        if let spec, spec.min > 0 { preferred = max(preferred, spec.min) }
        if let spec, spec.max > 0 { preferred = min(preferred, spec.max) }
        width = min(preferred, available)
      }
      let x = rtl ? max(0, totalWidth - cursor - width) : cursor
      cursor += width
      return CGRect(x: x, y: 0, width: width, height: height)
    }
  }

  private func makeNav(
    view: SessionView,
    outlet: UInt32,
    frame: CGRect,
    factory: (UInt32) -> UINavigationController
  ) -> UINavigationController {
    let nav = factory(outlet)
    nav.delegate = view
    let host = makeColumnContainer(view, nav)
    view.hostViewController()?.addChild(host)
    view.addSubview(host.view)
    host.view.frame = frame
    host.didMove(toParent: host.parent)
    if host !== nav { host.view.layoutIfNeeded() }
    return nav
  }

  private func removeNav(forKey k: UInt64) {
    guard let nav = columnNavs.removeValue(forKey: k) else { return }
    let host = columnContainer(nav)
    host.willMove(toParent: nil)
    host.view.removeFromSuperview()
    host.removeFromParent()
  }
}

private func emptyDetailFrames<T: UIView>(
  _ host: T, outlet: UInt32, searching: Bool, projected: () -> [CGRect]
) -> [CGRect]? { nil }

private func shareSplitColumns<T: UIViewController>(
  _ primary: T, _ secondary: T, _ frames: [CGRect]
) -> Bool { false }

@inline(__always) private func makeColumnContainer<T: UIView>(
  _ view: T, _ nav: UINavigationController
) -> UIViewController { nav }
@inline(__always) private func columnContainer<T: UIViewController>(_ nav: T) -> UIViewController {
  nav
}

// Default zero-cost split column rect hook when `FoldHost.swift` is not linked (`P9`).
private func engineSplitColumnFrames(_: some UIView, activeCols: [UInt32], height: CGFloat)
  -> [CGRect]
{ [] }

private func searchDetailStack<T: UINavigationController>(
  _ nav: T, _ pages: [UIViewController]
) -> [UIViewController]? { nil }
private func searchDetailBase<T: UIViewController>(_ controller: T?) -> UInt64? {
  nil
}
