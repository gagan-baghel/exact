import ObjectiveC
import UIKit

let chromeReadoutFlag: UInt32 = 1 << 5

// A module can install a menu anywhere in the navigation item. Replace
// only the buttons created here, in UIKit order from the outside edge.
private class ProjectedBarButton: UIBarButtonItem {
  var toolbarGroup: UInt32?
  weak var owner: UIViewController?

  // A tab can return to the window before the next projection of its navigation item.
  func detachReadout() {
    guard customView != nil else { return }
    if let bar = owner?.navigationItem {
      func remaining(_ items: [UIBarButtonItem]) -> [UIBarButtonItem]? {
        groupedBarItems(items.filter { $0 !== self && !($0 is ProjectedBarSpace) })
      }
      if let left = bar.leftBarButtonItems, left.contains(self) {
        bar.installLeadingItems(remaining(left) ?? [])
      }
      if let right = bar.rightBarButtonItems, right.contains(self) {
        bar.rightBarButtonItems = remaining(right)
      }
    }
    customView = nil
  }

  #if BUTTON
    private var foreground: UInt64?
    func applyTint(_ id: UInt32, in scene: Snapshot, host: SessionView) {
      let ink: ExactSceneTextColour? = scene.row(id, .textcolour)
      let next = ink.map { UInt64($0.light) << 32 | UInt64($0.dark) }
      guard next != foreground else { return }
      foreground = next
      tintColor = ink.map { host.packedControlColour($0.light, $0.dark) }
    }
  #endif
}

private final class ProjectedBarSpace: ProjectedBarButton {}

@MainActor
private func groupedBarItems(_ items: [UIBarButtonItem]) -> [UIBarButtonItem]? {
  if items.isEmpty { return nil }
  guard #available(iOS 26, *), items.count > 1 else { return items }
  // UIKit separates successive glass groups with a native fixed space.
  var result: [UIBarButtonItem] = []
  for item in items {
    if let previous = result.last as? ProjectedBarButton, !(previous is BoundBackItem),
      let next = item as? ProjectedBarButton, previous.toolbarGroup != next.toolbarGroup
    {
      result.append(ProjectedBarSpace(barButtonSystemItem: .fixedSpace, target: nil, action: nil))
    }
    result.append(item)
  }
  return result
}

@MainActor
private func replacingProjectedButtons(
  _ current: [UIBarButtonItem]?, with buttons: [UIBarButtonItem]
) -> [UIBarButtonItem]? {
  guard let current, current.contains(where: { !($0 is ProjectedBarButton) }) else {
    return groupedBarItems(buttons)
  }
  var replacements = buttons.makeIterator()
  var result = current.compactMap { item -> UIBarButtonItem? in
    if item is ProjectedBarSpace { return nil }
    return item is ProjectedBarButton ? replacements.next() : item
  }
  result.append(contentsOf: replacements)
  if let back = buttons.first as? BoundBackItem { moveBackFirst(back, in: &result) }
  return groupedBarItems(result)
}

// The visible Back item owns both the guard and the native pop gesture.
@MainActor @discardableResult
private func moveBackFirst(_ back: BoundBackItem, in items: inout [UIBarButtonItem]) -> Bool {
  guard let index = items.firstIndex(of: back), index > 0 else { return false }
  items.insert(items.remove(at: index), at: 0)
  return true
}

private struct WeakViewRef: Equatable {
  weak var view: UIView?
  static func == (lhs: Self, rhs: Self) -> Bool { lhs.view === rhs.view }
}

private struct ChromeBarItemKey: Equatable {
  let group: UInt32?
  let id, generation, flags: UInt32
  let spec: String
  let readout: WeakViewRef?
}

private struct ChromeBackKey: Equatable {
  let id: UInt32
  let testId: String?
  let disabled: Bool
}

private final class BoundBackItem: ProjectedBarButton {
  var guardAction: UIAction?
}

extension UINavigationItem {
  // UIKit synthesizes another Back button if backAction stays set while a
  // custom item hides the system button. Keep the guard on the visible item.
  var routeBackAction: UIAction? {
    get { (leftBarButtonItem as? BoundBackItem)?.guardAction ?? backAction }
    set {
      if let bound = leftBarButtonItem as? BoundBackItem {
        bound.guardAction = newValue
      } else {
        backAction = newValue
      }
    }
  }

  fileprivate func installLeadingItems(_ items: [UIBarButtonItem]) {
    let previous = leftBarButtonItem as? BoundBackItem
    let bound = items.first as? BoundBackItem
    let action = routeBackAction
    bound?.guardAction = action
    if bound != nil && backAction != nil { backAction = nil }
    hidesBackButton = bound != nil
    leftItemsSupplementBackButton = bound == nil && !items.isEmpty
    leftBarButtonItems = items.isEmpty ? nil : items
    if previous != nil && bound == nil { backAction = action }
    if previous !== bound { previous?.guardAction = nil }
  }
}

private struct ChromeBarSignature: Equatable {
  let route: UInt32
  let back: ChromeBackKey?
  let leading: [ChromeBarItemKey]
  let trailing: [ChromeBarItemKey]
}

// Keep title styling local to the item. A controller can outlive the heading
// that supplied its font, or change between transparent and standard edges.
@MainActor
private final class ChromeTitle {
  weak var controller: UIViewController?
  private let saved: [UINavigationBarAppearance?]
  private var weight: UInt32 = 0
  private var transparent = false
  private(set) var subtitle: UInt32 = 0
  var projected = false
  var needsAppearance = false

  init(_ controller: UIViewController) {
    self.controller = controller
    let item = controller.navigationItem
    saved = [
      item.standardAppearance, item.compactAppearance, item.scrollEdgeAppearance,
      item.compactScrollEdgeAppearance,
    ]
  }

  func apply(
    _ row: ExactSceneChrome?, in scene: Snapshot, traits: UITraitCollection, on bar: UINavigationBar
  ) {
    let previous = subtitle
    subtitle = row?.subtitle ?? 0
    if subtitle != 0 || previous != 0 { updateSubtitle(in: scene) }
    let next = row?.title_weight ?? 0
    let clear = row?.mode == 2
    if next != weight || clear != transparent || needsAppearance {
      weight = next
      transparent = clear
      updateAppearance(traits, on: bar)
    }
  }

  func updateSubtitle(in scene: Snapshot) {
    #if os(iOS)
      if #available(iOS 26.0, *), let item = controller?.navigationItem {
        let raw = subtitle == 0 ? "" : scene.text(subtitle)
        let text = raw.components(separatedBy: CharacterSet(charactersIn: " \t\n\r"))
          .filter { !$0.isEmpty }.joined(separator: " ")
        let value = text.isEmpty ? nil : text
        if item.subtitle != value { item.subtitle = value }
      }
    #endif
  }

  func updateAppearance(_ traits: UITraitCollection, on bar: UINavigationBar) {
    guard let item = controller?.navigationItem else { return }
    needsAppearance = false
    func face(_ index: Int, _ base: UINavigationBarAppearance?) -> UINavigationBarAppearance? {
      let clear = index >= 2 && transparent
      if !clear && weight == 0 { return saved[index] }
      let appearance: UINavigationBarAppearance
      if clear {
        appearance = UINavigationBarAppearance()
        appearance.configureWithTransparentBackground()
      } else {
        appearance = (saved[index] ?? base ?? bar.standardAppearance).copy()
      }
      #if TEXT_STYLES
        if weight != 0 {
          func font(_ style: UIFont.TextStyle) -> UIFont {
            let size = UIFont.preferredFont(forTextStyle: style, compatibleWith: traits).pointSize
            return .systemFont(ofSize: size, weight: textWeight(weight))
          }
          appearance.titleTextAttributes[.font] = font(.headline)
          #if !os(tvOS)
            appearance.largeTitleTextAttributes[.font] = font(.largeTitle)
          #endif
        }
      #endif
      return appearance
    }
    item.standardAppearance = face(0, bar.standardAppearance)
    item.compactAppearance = face(1, bar.compactAppearance)
    item.scrollEdgeAppearance = face(2, bar.scrollEdgeAppearance)
    item.compactScrollEdgeAppearance = face(3, bar.compactScrollEdgeAppearance)
  }
}

@MainActor
final class ChromeBarCache {
  private struct Entry {
    weak var controller: UIViewController?
    var signature: ChromeBarSignature
  }
  struct BackBinding {
    weak var controller: UIViewController?
    var routeNode: UInt32
  }
  private static let token = NSObject()
  private static let key = UnsafeRawPointer(Unmanaged.passUnretained(token).toOpaque())
  private var entries: [ObjectIdentifier: Entry] = [:]
  fileprivate var titles: [ObjectIdentifier: ChromeTitle] = [:]
  var itemsByNode: [UInt32: UIBarButtonItem] = [:]
  var backByNode: [UInt32: BackBinding] = [:]

  var releasedReadouts: [UInt32] = []
  var restoredBars: Set<UINavigationController>?

  fileprivate func updateSignature(_ next: ChromeBarSignature?, for controller: UIViewController)
    -> Bool
  {
    let key = ObjectIdentifier(controller)
    if let old = entries[key] {
      let prior = old.signature
      // A different tab can take the same node while this controller is detached.
      func owns(_ item: ChromeBarItemKey) -> Bool {
        (itemsByNode[item.id] as? ProjectedBarButton)?.owner === controller
      }
      if old.controller === controller, prior == next,
        prior.leading.allSatisfy(owns), prior.trailing.allSatisfy(owns)
      {
        return false
      }
      // UIKit can be tracking an action while another button changes.
      var buttons: [UInt32: ChromeBarItemKey] = [:]
      if let next, old.controller === controller, prior.route == next.route {
        for item in next.leading + next.trailing where item.readout == nil {
          buttons[item.id] = item
        }
      }
      let trackReadouts = chromeReadoutCacheEnabled(self)
      for item in prior.leading + prior.trailing where owns(item) {
        if buttons[item.id] == item { continue }
        if trackReadouts, (item.flags & chromeReadoutFlag) != 0 { releasedReadouts.append(item.id) }
        itemsByNode[item.id] = nil
      }
    }
    entries[key] = next.map { Entry(controller: controller, signature: $0) }
    return true
  }

  func prune(liveControllers: [UInt64: UIViewController], in scene: Snapshot, on ui: SessionView) {
    var routes: [ObjectIdentifier: UInt32] = [:]
    for entry in scene.entries {
      if let c = liveControllers[entry.visit] { routes[ObjectIdentifier(c)] = entry.node }
    }
    let trackReadouts = chromeReadoutCacheEnabled(self)
    entries = entries.filter { key, e in
      e.controller != nil && routes[key] == e.signature.route
    }
    itemsByNode = itemsByNode.filter { id, item in
      if scene.node(id) != nil, let owner = (item as? ProjectedBarButton)?.owner,
        let row: ExactSceneChromeItem = scene.row(id, .chromeitem),
        entries[ObjectIdentifier(owner)]?.signature.route == row.route,
        item.customView == nil
          || (ui.views[id] === item.customView && chromeReadoutRoute(ui, id, scene) == row.route)
      {
        return true
      }
      if trackReadouts, item.customView != nil {
        (item as? ProjectedBarButton)?.detachReadout()
        releasedReadouts.append(id)
      }
      return false
    }
    titles = titles.filter { $0.value.controller != nil && routes[$0.key] != nil }
    backByNode = backByNode.filter { id, back in
      guard scene.node(id) != nil else { return false }
      let route = back.controller.flatMap { routes[ObjectIdentifier($0)] }
      let chrome = ui.chrome(back.routeNode)
      let keep = route == back.routeNode && chrome?.bar != 2 && chrome?.back == id
      if !keep { ui.projectBackTestIdentifier(id, native: false) }
      return keep
    }
  }

  static func attached(to view: SessionView) -> ChromeBarCache? {
    objc_getAssociatedObject(view, key) as? ChromeBarCache
  }

  static func ensure(on view: SessionView) -> ChromeBarCache {
    if let existing = attached(to: view) { return existing }
    let cache = ChromeBarCache()
    objc_setAssociatedObject(view, key, cache, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    return cache
  }
}

private func decodeChromeItemSpec(_ raw: String) -> (String, String, String) {
  var bytes = raw.utf8[...]
  func readField() -> String {
    guard let end = bytes.firstIndex(where: { !(48...57).contains($0) }), bytes[end] == 58,
      let length = Int(String(decoding: bytes[..<end], as: UTF8.self)), length >= 0
    else { return "" }
    let field = bytes[bytes.index(after: end)...].prefix(length)
    guard field.count == length else { return "" }
    bytes = bytes[field.endIndex...]
    return String(decoding: field, as: UTF8.self)
  }
  return (readField(), readField(), readField())
}

@MainActor func hidesNavigationBar(_ host: SessionView, _ entries: [ExactSceneEntry]) -> Bool {
  host.barHidden(entries.last, depth: entries.count)
}

extension SessionView {
  func chrome(_ id: UInt32) -> ExactSceneChrome? { snapshot?.row(id, .chrome) }
  private func chromeItemRoute(_ id: UInt32) -> UInt32? {
    (snapshot?.row(id, .chromeitem) as ExactSceneChromeItem?)?.route
  }
  // Read the old snapshot before applying moves or implicit side-row removals.
  func chromeItemRoutes(
    _ removals: some Sequence<ExactSceneRemoval>, _ items: some Sequence<ExactSceneChromeItem>,
    readout: (UInt32) -> Void = { _ in }
  ) -> Set<UInt32> {
    var routes = Set<UInt32>()
    for r in removals
    where r.table == SceneTable.node.rawValue || r.table == SceneTable.chromeitem.rawValue {
      let id = UInt32(truncatingIfNeeded: r.key)
      if let old: ExactSceneChromeItem = snapshot?.row(id, .chromeitem) {
        routes.insert(old.route)
        if (old.flags & chromeReadoutFlag) != 0 { readout(id) }
      }
    }
    for row in items {
      if let old = chromeItemRoute(row.node) { routes.insert(old) }
      routes.insert(row.route)
      if (row.flags & chromeReadoutFlag) != 0 { readout(row.node) }
    }
    return routes
  }
  private func chromeSideText(_ table: SceneTable, _ id: UInt32) -> String {
    guard let s = snapshot else { return "" }
    return stringBytes { exact_snapshot_side_text(s.raw, table.rawValue, UInt64(id), $0) }
  }
  func chromeTitle(_ id: UInt32) -> String { chromeSideText(.chrome, id) }
  func chromeRect(_ entry: ExactSceneEntry) -> CGRect {
    guard let c = controllers[entry.visit] else { return bounds }
    #if VIEWPORT
      if viewportCover { return c.view.bounds }
    #endif
    return chrome(entry.node)?.mode == 2 ? c.view.bounds : c.view.safeAreaLayoutGuide.layoutFrame
  }
  var nativeContentRect: CGRect? {
    if let rect = tabBarContentRectHook(self) { return rect }
    guard let outlet = viewportOutlet, let e = entryGroups()[outlet]?.last,
      let c = controllers[e.visit]
    else { return nil }
    let content = chromeRect(e)
    var whole = c.view.bounds
    if e.column != 0 {
      // UIKit can clip the old detail to a shrinking window. Only the part
      // of each inset inside the session can reduce the new viewport.
      let window = c.view.convert(bounds, from: self)
      whole = whole.intersection(window.union(content))
    }
    // The viewport pays only the platform's insets. An authored outlet may occupy
    // part of the session; feeding its height back into layout shrinks it each turn.
    return bounds.inset(
      by: UIEdgeInsets(
        top: content.minY - whole.minY, left: content.minX - whole.minX,
        bottom: whole.maxY - content.maxY, right: whole.maxX - content.maxX))
  }
  func chromeOwnsBackTestIdentifier(_ id: UInt32) -> Bool {
    ChromeBarCache.attached(to: self)?.backByNode[id]?.controller != nil
  }
  fileprivate func barHidden(_ entry: ExactSceneEntry?, depth: Int) -> Bool {
    entry.flatMap { chrome($0.node) }.map { $0.bar == 2 } ?? (depth <= 1)
  }

  func preparePopChrome(
    _ nav: UINavigationController, _ page: UIViewController, stack: (UInt32, [ExactSceneEntry])?,
    animated: Bool = true
  ) {
    // Read the destination bar from the stack that still includes the departing page.
    guard let (outlet, entries) = stack,
      navigation[outlet] === nav, searchDetailRoot(nav) == nil,
      let previous = entries.dropLast().last, controllers[previous.visit] === page
    else { return }
    let hidden = barHidden(previous, depth: entries.count - 1)
    // A second swipe can start while UIKit still shows the first swipe’s destination bar.
    if let change = nav.transitionCoordinator, change.initiallyInteractive || change.isInteractive {
      guard let from = change.viewController(forKey: .from), let origin = entries.last,
        change.animate(
          alongsideTransition: nil,
          completion: { [weak self, weak nav, weak from] context in
            guard context.isCancelled else { return }
            // UIKit finishes restoring its bar after the completion callbacks return.
            DispatchQueue.main.async { [weak self, weak nav, weak from] in
              guard let self, let nav, let from, nav.topViewController === from,
                self.controllers[origin.visit] === from
              else { return }
              // A revision can change the departing bar or replace its stack mid-swipe.
              let page =
                self.navigation[outlet] === nav
                ? self.entryGroups()[outlet]?.last { $0.column == origin.column }
                : self.snapshot?.entries.first { $0.visit == origin.visit }
              guard let page, page.visit == origin.visit else { return }
              let restoreHidden = self.barHidden(page, depth: nav.viewControllers.count)
              if self.navigation[outlet] === nav,
                deferPendingNavigationBarHidden(
                  self, outlet: outlet, column: 0, hidden: restoreHidden)
              {
                return
              }
              if nav.isNavigationBarHidden != restoreHidden {
                nav.setNavigationBarHidden(restoreHidden, animated: false)
              }
              nav.view.layoutIfNeeded()
              if !restoreHidden { restoreBarEdge(nav) }
            }
          })
      else { return }
    }
    if nav.isNavigationBarHidden != hidden {
      nav.setNavigationBarHidden(hidden, animated: animated)
    }
  }

  @discardableResult private func bindChromeBackItem(
    _ controller: UIViewController, routeNode: UInt32, chrome row: ExactSceneChrome?
  ) -> UInt32? {
    #if TEST_IDENTIFIERS || BACK_GUARDS
      guard let row, row.bar != 2, row.back != 0 else { return nil }
      let cache = ChromeBarCache.ensure(on: self)
      cache.backByNode[row.back] = .init(controller: controller, routeNode: routeNode)
      projectBackTestIdentifier(row.back, native: true)
      return row.back
    #else
      return nil
    #endif
  }
  private func syncChromeBackBindings(for entries: [ExactSceneEntry]) -> Bool {
    let hidden = barHidden(entries.last, depth: entries.count)
    #if TEST_IDENTIFIERS || BACK_GUARDS
      let cache = ChromeBarCache.ensure(on: self)
      let active = Set(
        entries.dropFirst().compactMap { entry -> UInt32? in
          guard !hidden, let c = controllers[entry.visit] else { return nil }
          return bindChromeBackItem(c, routeNode: entry.node, chrome: chrome(entry.node))
        })
      let routes = Set(entries.map(\.node))
      for (id, binding) in cache.backByNode
      where routes.contains(binding.routeNode) && !active.contains(id) {
        cache.backByNode.removeValue(forKey: id)
        projectBackTestIdentifier(id, native: false)
      }
    #endif
    return hidden
  }
  func sharingBarItem(_ id: UInt32, in window: UIWindow) -> (UIViewController, UIBarButtonItem)? {
    guard let item = projectedBarItems[id] as? ProjectedBarButton, let controller = item.owner,
      controller.viewIfLoaded?.window === window,
      let nav = controller.navigationController, nav.topViewController === controller,
      !nav.isNavigationBarHidden
    else { return nil }
    let bar = controller.navigationItem
    return bar.leftBarButtonItems?.contains(item) == true
      || bar.rightBarButtonItems?.contains(item) == true ? (controller, item) : nil
  }

  var projectedBarItems: [UInt32: UIBarButtonItem] {
    ChromeBarCache.attached(to: self)?.itemsByNode ?? [:]
  }
  private func barIdentifier(_ value: String?) -> String? {
    value?.isEmpty == false ? value : nil
  }
  func updateChromeBarItemTestIdentifier(_ id: UInt32, _ identifier: String?) {
    guard let cache = ChromeBarCache.attached(to: self) else { return }
    let next = barIdentifier(identifier)
    if let item = cache.itemsByNode[id], item.accessibilityIdentifier != next {
      item.accessibilityIdentifier = next
    }
    guard let binding = cache.backByNode[id], let s = snapshot else { return }
    refreshBarItems(binding.controller, binding.routeNode, s)
  }
  private func refreshBarItems(_ controller: UIViewController?, _ route: UInt32, _ s: Snapshot) {
    guard let controller else { return }
    applyChromeBarItems(controller, routeNode: route, chrome: chrome(route), in: s)
  }
  func applyChromeBarItems(
    _ controller: UIViewController, routeNode: UInt32, chrome: ExactSceneChrome?, in s: Snapshot
  ) {
    let cache = ChromeBarCache.ensure(on: self)
    let bar = controller.navigationItem
    var backKey: ChromeBackKey?
    #if TEST_IDENTIFIERS || BACK_GUARDS
      if let backNode = chrome?.back, cache.backByNode[backNode]?.controller === controller,
        let node = s.node(backNode)
      {
        let identifier = barIdentifier(testIdentifier(backNode))
        let disabled = node.flags & SceneFlag.disabled != 0
        if disabled || identifier != nil {
          backKey = ChromeBackKey(id: backNode, testId: identifier, disabled: disabled)
        }
      }
    #endif
    let hasHeader = chrome.map { $0.bar != 2 && $0.header != 0 } ?? false
    let projecting = hasHeader || backKey != nil
    var rows: [(UInt32, ChromeBarItemKey)] = []
    if let chrome, hasHeader {
      var stack = s.children(chrome.header).reversed().map { ($0, UInt32?.none) }
      var seen = Set<UInt32>()
      while let (id, group) = stack.popLast() {
        guard seen.insert(id).inserted else { continue }
        guard let row: ExactSceneChromeItem = s.row(id, .chromeitem),
          row.route == routeNode, row.header == chrome.header
        else {
          let enclosing = s.role(id) == .group ? id : group
          for child in s.children(id).reversed() { stack.append((child, enclosing)) }
          continue
        }
        guard let node = s.node(id), node.kind != SceneKind.field.rawValue else { continue }
        let readout = (row.flags & chromeReadoutFlag) != 0
        if readout && views[id] == nil { continue }
        let raw = chromeSideText(.chromeitem, id)
        let key = ChromeBarItemKey(
          group: group, id: id, generation: node.generation, flags: row.flags,
          spec: readout ? decodeChromeItemSpec(raw).2 : raw,
          readout: readout ? WeakViewRef(view: views[id]) : nil)
        rows.append((row.ordinal, key))
      }
      rows.sort { $0.0 < $1.0 }
    }
    let sig = ChromeBarSignature(
      route: routeNode, back: backKey,
      leading: rows.compactMap { $0.1.flags & 1 == 0 ? $0.1 : nil },
      trailing: rows.compactMap { $0.1.flags & 1 != 0 ? $0.1 : nil })
    guard cache.updateSignature(projecting ? sig : nil, for: controller) else { return }
    func makeBarItem(_ item: ChromeBarItemKey) -> UIBarButtonItem? {
      let (id, generation) = (item.id, item.generation)
      if let current = cache.itemsByNode[id] as? ProjectedBarButton, current.owner === controller {
        return current
      }
      if chromeReadoutCacheEnabled(cache) {
        (cache.itemsByNode[id] as? ProjectedBarButton)?.detachReadout()
      }
      let barButton: ProjectedBarButton
      if (item.flags & chromeReadoutFlag) != 0 {
        guard let view = item.readout?.view else { return nil }
        barButton = ProjectedBarButton(customView: view)
        view.isUserInteractionEnabled = false
        if #available(iOS 26, *) { barButton.hidesSharedBackground = true }
        if !item.spec.isEmpty { barButton.accessibilityLabel = item.spec }
      } else {
        barButton = ProjectedBarButton()
        let (title, symbol, label) = decodeChromeItemSpec(item.spec)
        let image = symbolImage(symbol, points: 22)
        barButton.menu = barMenu(self, id, barButton)
        if barButton.menu == nil {
          barButton.primaryAction = UIAction { [weak self, weak barButton] _ in
            guard let self, let snap = snapshot, chromeItemRoute(id) == routeNode,
              let barButton, projectedBarItems[id] === barButton,
              snap.acceptsTarget(id, generation: generation)
            else { return }
            self.dispatchPress(id, generation: generation, snapshot: snap)
          }
        }
        barButton.toolbarGroup = item.group
        barButton.title = image == nil ? title : nil
        barButton.image = image
        barButton.isEnabled = (item.flags & (1 << 1)) == 0
        let a11yLabel = !label.isEmpty ? label : title
        if !a11yLabel.isEmpty {
          // UIKit reads the item's title when it moves an icon into the overflow menu.
          if image != nil || title.isEmpty { barButton.title = a11yLabel }
          barButton.accessibilityLabel = a11yLabel
        }
        #if BUTTON
          barButton.applyTint(id, in: s, host: self)
        #endif
        projectChromeBadge(self, id, barButton)
      }
      // Identifiers can arrive after projection. Only Back changes its button when one arrives.
      barButton.accessibilityIdentifier = barIdentifier(testIdentifier(id))
      barButton.owner = controller
      cache.itemsByNode[id] = barButton
      return barButton
    }
    var leftItems: [UIBarButtonItem] = []
    if let back = sig.back {
      let backButton = BoundBackItem()
      backButton.primaryAction = UIAction(title: "", image: UIImage(systemName: "chevron.backward"))
      {
        [weak controller, weak backButton] _ in
        guard let controller, let backButton, backButton.isEnabled,
          controller.navigationItem.leftBarButtonItem === backButton,
          controller.navigationController?.topViewController === controller
        else { return }
        if let backAction = backButton.guardAction {
          backAction.performWithSender(nil, target: nil)
        } else {
          controller.navigationController?.popViewController(animated: true)
        }
      }
      backButton.isEnabled = !back.disabled
      backButton.accessibilityLabel = "Back"
      backButton.accessibilityIdentifier = back.testId
      leftItems.append(backButton)
    }
    leftItems.append(contentsOf: sig.leading.compactMap { makeBarItem($0) })
    if projecting || bar.hidesBackButton
      || bar.leftBarButtonItems?.contains(where: { $0 is ProjectedBarButton }) == true
    {
      bar.installLeadingItems(
        replacingProjectedButtons(bar.leftBarButtonItems, with: leftItems) ?? [])
    }
    if projecting || bar.rightBarButtonItems?.contains(where: { $0 is ProjectedBarButton }) == true
    {
      // UIKit puts the first trailing item at the outside edge.
      bar.rightBarButtonItems = replacingProjectedButtons(
        bar.rightBarButtonItems, with: sig.trailing.reversed().compactMap { makeBarItem($0) })
    }
  }

  func pushWithChrome(
    _ destination: UIViewController, _ entry: ExactSceneEntry?, on nav: UINavigationController
  ) {
    var reveal = false
    if let entry, let snapshot {
      // UIKit reads the title and subtitle before attaching the controller.
      let row = projectChromeTitle(destination, entry.node, in: snapshot, on: nav.navigationBar)
      if !nav.viewControllers.isEmpty {
        bindChromeBackItem(destination, routeNode: entry.node, chrome: row)
      }
      applyChromeBarItems(destination, routeNode: entry.node, chrome: row, in: snapshot)
      reveal = navigation[entry.outlet] === nav && nav.isNavigationBarHidden && row?.bar != 2
    }
    nav.pushViewController(destination, animated: true)
    // A late reveal draws the incoming title over the departing page's own header.
    if reveal { nav.setNavigationBarHidden(false, animated: true) }
  }

  @discardableResult
  func projectChromeTitle(
    _ c: UIViewController, _ node: UInt32, in scene: Snapshot, on bar: UINavigationBar
  ) -> ExactSceneChrome? {
    let row = chrome(node)
    if !arrangementOwnsBar(self, c) {
      c.navigationItem.largeTitleDisplayMode = row?.large == 1 ? .always : .never
    }
    syncBlankLargeTitle(self, c, node)
    let key = ObjectIdentifier(c)
    let prior = ChromeBarCache.attached(to: self)?.titles[key]
    let styled = row.map { $0.mode == 2 || $0.subtitle != 0 || $0.title_weight != 0 } ?? false
    guard styled || prior != nil else { return row }
    let title = prior.flatMap { $0.controller === c ? $0 : nil } ?? ChromeTitle(c)
    title.projected = true
    title.apply(row, in: scene, traits: traitCollection, on: bar)
    ChromeBarCache.ensure(on: self).titles[key] = styled ? title : nil
    return row
  }

  private func notifyNavigationObservers(_ controller: UIViewController) {
    let item = controller.navigationItem
    let back = item.leftBarButtonItem as? BoundBackItem
    projectNativeNavigationItem(self, controller)
    // A module menu must supplement system Back or follow the host's bound Back.
    if let back, var items = item.leftBarButtonItems, moveBackFirst(back, in: &items) {
      item.leftBarButtonItems = items
    }
    item.leftItemsSupplementBackButton = !item.hidesBackButton && item.leftBarButtonItem != nil
  }

  func refreshChromeTitles(_ touched: Set<UInt32>?, restored nav: UINavigationController? = nil) {
    guard let cache = ChromeBarCache.attached(to: self), let scene = snapshot else { return }
    if let nav, cache.restoredBars?.insert(nav) != nil { return }
    for title in cache.titles.values {
      guard let controller = title.controller else { continue }
      if let nav, !title.needsAppearance || controller.navigationController !== nav { continue }
      if let touched, title.subtitle == 0 || !touched.contains(title.subtitle) { continue }
      guard title.projected, let bar = controller.navigationController?.navigationBar else {
        title.needsAppearance = true
        continue
      }
      if title.subtitle != 0 && (touched != nil || title.needsAppearance) {
        title.updateSubtitle(in: scene)
      }
      if touched == nil || title.needsAppearance {
        title.updateAppearance(traitCollection, on: bar)
      }
      notifyNavigationObservers(controller)
    }
  }

  func applyModalChrome() {
    guard let s = snapshot else { return }
    for modalGroup in modalEntryGroups() {
      guard let nav = modals.navigation[modalGroup.group] else { continue }
      applyBar(nav, modalGroup.entries, s) {
        deferPendingModalBarHidden(self, group: modalGroup.group, hidden: $0)
      }
    }
    if let (nav, entry) = inspectorChrome(self) {
      refreshInspectorPaint(self, nav, entry)
      applyBar(nav, [entry], s)
    }
    scheduleModalBoundsSyncHook(self)
  }
  private func scrollEnd(_ reader: UIScrollView) -> CGFloat {
    reader.contentSize.height + reader.adjustedContentInset.bottom - reader.bounds.height
  }
  func applyBar(
    _ nav: UINavigationController, _ entries: [ExactSceneEntry], _ s: Snapshot,
    column: Bool = false, deferHidden: (Bool) -> Bool = { _ in false }
  ) {
    // A pushed page can hide its bar without changing the result root's title style.
    let results = column ? searchDetailRoot(nav) : nil
    let hidden =
      syncChromeBackBindings(for: entries)
      && !(results != nil && nav.topViewController === results)
    // Hide before clearing a large title so UIKit can expand it again on Back.
    let pending = deferHidden(hidden)
    if hidden && !pending && !nav.isNavigationBarHidden {
      nav.setNavigationBarHidden(true, animated: false)
    }
    nav.navigationBar.prefersLargeTitles =
      results != nil || entries.contains { chrome($0.node)?.large == 1 }
      || (nav.navigationBar.prefersLargeTitles && arrangementOwnsBar(self, nav))
    let zeroIsView = column && allowZeroScrollSeed()
    for entry in entries {
      guard let c = controllers[entry.visit] else { continue }
      if column { worked("chrome", entry.node) }
      let r = projectChromeTitle(c, entry.node, in: s, on: nav.navigationBar)
      let scroll = r.flatMap {
        $0.scroll != 0 || zeroIsView ? views[$0.scroll] as? UIScrollView : nil
      }
      if !arrangementOwnsBar(self, c) {
        let reader = scroll ?? nativeRootScrollView(self, views[entry.node] ?? c.viewIfLoaded)
        // When a fitting document first gains travel, UIKit can anchor its
        // old bottom to the new bottom. It was resting at the top as well.
        let top = reader.map { -$0.adjustedContentInset.top }
        let atTop = reader?.contentOffset.y == top
        let fitted = atTop && reader.map { scrollEnd($0) <= $0.contentOffset.y } == true
        c.setContentScrollView(reader, for: .top)
        if atTop, let reader, !reader.isTracking, !reader.isDragging, !reader.isDecelerating {
          let adjusted = -reader.adjustedContentInset.top
          if adjusted != top,
            reader.contentOffset.y == top
              || (fitted && abs(reader.contentOffset.y - scrollEnd(reader)) <= 0.5)
          {
            reader.contentOffset.y = adjusted
          }
        }
      }
      applyChromeBarItems(c, routeNode: entry.node, chrome: r, in: s)
      notifyNavigationObservers(c)
    }
    if pending { return }
    if !hidden && nav.isNavigationBarHidden {
      nav.setNavigationBarHidden(false, animated: false)
    }
    nav.view.layoutIfNeeded()
    if !hidden { restoreBarEdge(nav) }
  }
  func applyNavigationChrome(
    changed: Bool, coverage: Set<UInt32>, itemRoutes: Set<UInt32> = [], gates: Set<UInt32> = [],
    nodesRemoved: Bool = false, touched: Set<UInt32> = [], ancestors: Set<UInt32> = []
  ) {
    guard let s = snapshot else { return }
    // Reused buttons keep their identity. Refresh their faces before projecting the route.
    if !touched.isEmpty || !ancestors.isEmpty {
      #if BUTTON
        for (id, item) in projectedBarItems where touched.contains(id) {
          (item as? ProjectedBarButton)?.applyTint(id, in: s, host: self)
        }
      #endif
      refreshChromeBadges(self, touched, ancestors)
    }
    if !changed, !gates.isEmpty, let back = ChromeBarCache.attached(to: self)?.backByNode {
      for node in gates {
        guard let binding = back[node], !itemRoutes.contains(binding.routeNode) else { continue }
        refreshBarItems(binding.controller, binding.routeNode, s)
      }
    }
    if changed {
      ChromeBarCache.attached(to: self)?.titles.values.forEach { $0.projected = false }
      for (outlet, group) in entryGroups() {
        for (col, colGroup) in Dictionary(grouping: group, by: \.column) {
          guard let nav = (col == 0 ? navigation[outlet] : splitColumnNav(outlet, col)) else {
            continue
          }
          applyBar(nav, colGroup, s, column: true) {
            deferPendingNavigationBarHidden(self, outlet: outlet, column: col, hidden: $0)
          }
        }
      }
      applyModalChrome()
    } else if !itemRoutes.isEmpty {
      func refreshItems(_ group: [ExactSceneEntry]) {
        for entry in group where itemRoutes.contains(entry.node) {
          refreshBarItems(controllers[entry.visit], entry.node, s)
        }
      }
      for group in entryGroups().values { refreshItems(group) }
      if let (nav, entry) = inspectorChrome(self), itemRoutes.contains(entry.node) {
        refreshBarItems(nav.topViewController, entry.node, s)
      }
      for group in modalEntryGroups() { refreshItems(group.entries) }
    }
    for id in coverage {
      guard let view = views[id] else { continue }
      let row: ExactSceneCovered? = s.row(id, .covered)
      worked("visibility", id)
      let hidden = row?.whole == 1
      if view.isHidden != hidden { view.isHidden = hidden }
    }
    if changed || nodesRemoved || !itemRoutes.isEmpty {
      ChromeBarCache.attached(to: self)?.prune(liveControllers: controllers, in: s, on: self)
    }
    if !changed && !touched.isEmpty { refreshChromeTitles(touched) }
    remountReleasedReadoutsHook(self, s)
  }
}
private func projectNativeNavigationItem<T: UIView>(_: T, _: UIViewController) {}
private func restoreBarEdge(_: some UIViewController) {}
private func tabBarContentRectHook(_: some UIView) -> CGRect? { nil }
private func scheduleModalBoundsSyncHook(_: some UIView) {}
private func inspectorChrome(_: some UIView) -> (UINavigationController, ExactSceneEntry)? { nil }
private func deferPendingNavigationBarHidden(
  _: some UIView, outlet: UInt32, column: UInt32, hidden: Bool
) -> Bool { false }
private func deferPendingModalBarHidden(_: some UIView, group: UInt32, hidden: Bool) -> Bool {
  false
}
private func refreshInspectorPaint(_: some UIView, _: UINavigationController, _: ExactSceneEntry?) {
}
private func searchDetailRoot(_: some UINavigationController) -> UIViewController? { nil }

@MainActor
func syncBlankLargeTitle(_ host: SessionView, _ c: UIViewController, _ node: UInt32) {
  let raw = host.chromeTitle(node)
  let blank = raw.unicodeScalars.allSatisfy {
    $0.properties.isWhitespace || $0.properties.isDefaultIgnorableCodePoint
  }
  // UIKit quotes invisible titles; reserve a large title line separately on iOS 26+.
  c.title = blank ? "" : raw
  if #available(iOS 26.0, *) {
    let large =
      blank && !raw.isEmpty && c.navigationItem.largeTitleDisplayMode == .always ? raw : nil
    if c.navigationItem.largeTitle != large { c.navigationItem.largeTitle = large }
  }
}
@MainActor @inline(__always) private func chromeReadoutRoute<T>(_: T, _: UInt32, _: Snapshot)
  -> UInt32?
{ nil }
private func arrangementOwnsBar(_: some UIView, _: UIViewController) -> Bool { false }
@MainActor private func chromeReadoutCacheEnabled(_: some AnyObject) -> Bool { false }
@MainActor private func remountReleasedReadoutsHook(_: some UIView, _: Snapshot) {}
@MainActor private func nativeRootScrollView(_: some UIView, _: UIView?) -> UIScrollView? { nil }
