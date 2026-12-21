import UIKit

@MainActor func hidesNavigationBar(_ host: SessionView, _ entries: [ExactSceneEntry]) -> Bool {
  entries.count == 1 && entries.first?.node == 30 && entries.first?.column == 1
}

@MainActor func engineSplitColumnFrames(_ host: SessionView, activeCols: [UInt32], height: CGFloat)
  -> [CGRect]
{
  host.reportedColumns
}

// Ending a search edit can lay out the split during the move.
final class ReenteringSidebar: UINavigationController {
  var onRemoval: (() -> Void)?

  override func willMove(toParent parent: UIViewController?) {
    if parent == nil, let reenter = onRemoval {
      onRemoval = nil
      reenter()
    }
    super.willMove(toParent: parent)
  }
}

extension SessionView {
  func checkColumnPush(_ home: ExactSceneEntry, _ check: (Bool, String) -> Void) {
    split = SplitHost()
    columns = 2
    let root = ExactSceneEntry(visit: 6, node: 60, outlet: 100, column: 1)
    let child = ExactSceneEntry(visit: 7, node: 70, outlet: 100, order: 1, column: 1)
    let other = ExactSceneEntry(visit: 8, node: 80, outlet: 100, column: 1)
    func show(_ pages: [ExactSceneEntry], animate: Bool = true) {
      let entries = [home] + pages
      snapshot?.entries = entries
      snapshot?.all = [100] + entries.map(\.node)
      entryByNode = Dictionary(uniqueKeysWithValues: entries.map { ($0.node, $0) })
      UIView.performWithoutAnimation { try! presentEntries(animatePush: animate) }
    }
    show([root])
    guard let nav = split?.nav(outlet: 100, column: 1) else {
      check(false, "missing secondary stack")
      return
    }
    secondary = nav
    check(nav.transitionCoordinator == nil, "animated initial split selection")
    show([other, child])
    check(nav.transitionCoordinator == nil, "animated a replaced split root")
    show([root])
    show([root, child], animate: false)
    check(nav.transitionCoordinator == nil, "animated a suppressed split push")
    show([root])
    let previous = nav.topViewController
    show([root, child])
    let transition = nav.transitionCoordinator
    check(
      transition?.isAnimated == true && transition?.viewController(forKey: .from) === previous
        && transition?.viewController(forKey: .to) === controllers[child.visit],
      "missing native push in the detail column")
    check(navigation[100]?.viewControllers.count == 1, "split push changed the sidebar")
  }

  func checkColumnPop(_ check: (Bool, String) -> Void) {
    guard let snapshot, let nav = secondary, let sidebar = navigation[100],
      let leaving = snapshot.entries.last, let source = nav.topViewController,
      let destination = nav.viewControllers.dropLast().last
    else {
      check(false, "missing column pop source")
      return
    }
    let primary = sidebar.topViewController
    let child = UIView(frame: CGRect(x: 0, y: 0, width: 40, height: 40))
    source.view.addSubview(child)
    snapshot.entries.removeLast()
    snapshot.all.removeAll { $0 == leaving.node }
    entryByNode[leaving.node] = nil
    retainDepartingLayers([leaving.visit], replacing: [], with: snapshot, animated: false)
    check(departingLayers.isEmpty, "suppressed split pop retained its source")
    retainDepartingLayers([leaving.visit], replacing: [], with: snapshot)
    check(retireNavigationView(child), "split pop released outgoing content")
    UIView.performWithoutAnimation { try! presentEntries(animatePush: true) }
    check(nav.topViewController === source, "split pop replaced its source before commit")
    let deferred = deferPendingNavigationBarHidden(self, outlet: 100, column: 1, hidden: true)
    let sidebarDeferred = deferPendingNavigationBarHidden(self, outlet: 100, hidden: false)
    check(deferred && !sidebarDeferred && !nav.isNavigationBarHidden, "incorrect split bar owner")
    clearDepartingLayers()
    finishPendingPops()
    check(nav.isNavigationBarHidden && pendingBarHidden.isEmpty, "split bar change was lost")
    let transition = nav.transitionCoordinator
    check(
      transition?.isAnimated == true && transition?.viewController(forKey: .from) === source
        && transition?.viewController(forKey: .to) === destination,
      "missing native pop in the detail column")
    check(
      sidebar.topViewController === primary && nav.topViewController === destination,
      "split pop used the wrong controller")
  }

  @available(iOS 26, *)
  func checkEmptyDetail(
    _ home: ExactSceneEntry, _ detail: ExactSceneEntry, _ leading: CGRect, _ trailing: CGRect,
    _ check: (Bool, String) -> Void
  ) {
    guard let sidebar = navigation[100], let parent = sidebar.parent else {
      check(false, "missing primary before selection")
      return
    }
    let columns = SplitHost()
    let primaryPage = sidebar.viewControllers[0]
    primaryPage.view.tag = Int(home.node)
    entryByNode[home.node] = home
    traitOverrides.horizontalSizeClass = .compact
    updateTraitsIfNeeded()
    check(splitPreference(self) == 1 << 30, "missing compact split preference")
    traitOverrides.horizontalSizeClass = .regular
    updateTraitsIfNeeded()
    check(splitPreference(self) == 0, "regular width retained compact split preference")
    traitOverrides.remove(UITraitHorizontalSizeClass.self)
    parent.traitOverrides.horizontalSizeClass = .regular
    parent.view.layoutIfNeeded()
    reportedColumns = [leading, trailing]
    columns.layoutColumns(self, outlet: 100)
    check(columns.columnCount(outlet: 100) == 0, "ordinary route became a sidebar")
    splitSpecs = [home.route: (320, 0, 0)]
    columns.layoutColumns(self, outlet: 100)
    let empty = columns.nav(outlet: 100, column: 1)
    func hasSidebarItem() -> Bool {
      guard let empty, empty.viewControllers.count == 1, let page = empty.topViewController else {
        return false
      }
      return !empty.isNavigationBarHidden && empty.navigationBar.topItem === page.navigationItem
    }
    let blank = empty?.topViewController
    check(
      hasSidebarItem() && empty?.splitViewController != nil
        && sidebar.splitViewController === empty?.splitViewController,
      "empty detail lost native sidebar")
    columns.layoutColumns(self, outlet: 100)
    check(
      columns.nav(outlet: 100, column: 1) === empty && empty?.topViewController === blank,
      "recreated empty detail")
    let selected = UIViewController()
    func select(_ entries: [ExactSceneEntry]) {
      _ = columns.syncColumns(
        self, outlet: 100, entries: entries,
        buildController: { $0.column == 0 ? primaryPage : selected },
        makeNavController: { _ in UINavigationController() })
      columns.layoutColumns(self, outlet: 100)
    }
    select([home])
    final class SidebarSearch: UISearchController {
      override var isActive: Bool {
        get { searching }
        set { searching = newValue }
      }
      var searching = false
    }
    let search = SidebarSearch(searchResultsController: nil)
    primaryPage.navigationItem.searchController = search
    search.isActive = true
    let shared = sidebar.splitViewController
    columns.layoutColumns(self, outlet: 100)
    check(shared?.viewController(for: .compact) == nil, "blank detail displaced search")
    reportedColumns = []
    columns.layoutColumns(self, outlet: 100)
    check(
      shared != nil && sidebar.splitViewController === shared
        && columns.nav(outlet: 100, column: 1) === empty,
      "fold replaced the active search split")
    reportedColumns = [leading, trailing]
    columns.layoutColumns(self, outlet: 100)
    check(sidebar.splitViewController === shared, "expansion replaced the search split")
    select([home, detail])
    check(shared?.viewController(for: .compact) === empty, "selection lost its compact stack")
    search.isActive = false
    primaryPage.navigationItem.searchController = nil
    check(
      columns.nav(outlet: 100, column: 1) === empty && empty?.topViewController === selected
        && empty?.viewControllers.count == 1 && blank?.navigationController == nil,
      "selection replaced empty detail")
    empty?.setNavigationBarHidden(true, animated: false)
    select([home])
    check(
      columns.nav(outlet: 100, column: 1) === empty && hasSidebarItem()
        && selected.navigationController == nil && sidebar.splitViewController != nil,
      "clearing selection replaced the split")
    reportedColumns = [leading, trailing.offsetBy(dx: 1, dy: 0)]
    columns.layoutColumns(self, outlet: 100)
    check(
      columns.columnCount(outlet: 100) == 0 && sidebar.parent === parent,
      "empty detail crossed hinge")
    reportedColumns = [leading, trailing]
    columns.layoutColumns(self, outlet: 100)
    reportedColumns = []
    columns.layoutColumns(self, outlet: 100)
    check(
      columns.columnCount(outlet: 100) == 0 && sidebar.parent === parent
        && sidebar.viewControllers == [primaryPage] && posts == 0,
      "empty detail changed route on fold")
    splitSpecs = [:]
    parent.traitOverrides.remove(UITraitHorizontalSizeClass.self)
  }

  @available(iOS 26, *)
  func checkInspectorTransfer(_ info: ExactSceneEntry, _ check: (Bool, String) -> Void) {
    guard let original = secondary, let parent = window?.rootViewController,
      let controller = controllers[info.visit], let entries = snapshot?.entries
    else {
      check(false, "missing inspector before transfer")
      return
    }
    let replacement = UINavigationController(rootViewController: UIViewController())
    let split = makeColumnContainer(self, replacement) as! UISplitViewController
    split.traitOverrides.horizontalSizeClass = .regular
    parent.addChild(split)
    addSubview(split.view)
    split.view.frame = CGRect(x: 0, y: 0, width: 1050, height: 700)
    split.didMove(toParent: parent)
    split.view.layoutIfNeeded()
    guard let (panel, _) = inspectorChrome(self) else {
      check(false, "missing panel before transfer")
      return
    }
    paintProbe.implicit_backgrounds = 1
    refreshInspectorPaint(self, panel, info)
    func checkFills() {
      let clear = ExactScenePaint(background_light: 0, background_dark: 0)
      check(
        paintProbe.applied[info.node] == clear
          && paintProbe.applied[paintProbe.scroll] == paintProbe.paint,
        "transfer erased authored scroll or covered route")
    }
    checkFills()
    secondary = replacement
    check(syncInspector(self, entries) == info.visit, "replacement inspector unavailable")
    checkFills()
    secondary = original
    check(mountedInspector(self) == nil, "previous split retained inspector")
    check(syncInspector(self, entries) == info.visit, "inspector did not return to original split")
    split.willMove(toParent: nil)
    split.view.removeFromSuperview()
    split.removeFromParent()
    checkFills()
    check(
      controller.navigationController === inspectorChrome(self)?.0
        && controller.view.backgroundColor == .clear && !controller.view.isOpaque,
      "old panel restored the attached inspector")
  }
}
