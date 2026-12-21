import Foundation
import UIKit

enum SceneTable: UInt32 { case scrollextent = 9 }
struct ExactSafeAreaInsets {
  var top: Float = 0, right: Float = 0, bottom: Float = 0, left: Float = 0
}
struct ExactLayoutRegions {
  var present = false
  var edges:
    (
      (Float, Float, Float, Float), (Float, Float, Float, Float), (Float, Float, Float, Float),
      (Float, Float, Float, Float), (Float, Float, Float, Float)
    ) = ((0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0), (0, 0, 0, 0))
}
struct ExactSegmentRect { var x: Float = 0, y: Float = 0, width: Float = 0, height: Float = 0 }
struct ExactViewportFold {
  var posture: UInt8 = 0, cols: UInt8 = 1, rows: UInt8 = 1, separating = false
  var hinge_x: Float = 0, hinge_w: Float = 0, hinge_y: Float = 0, hinge_h: Float = 0
  var segment_count: UInt8 = 0
  var segments: (ExactSegmentRect, ExactSegmentRect, ExactSegmentRect, ExactSegmentRect) = (
    .init(), .init(), .init(), .init()
  )
}
struct ExactViewportSample {
  var width: Float = 0, height: Float = 0, font: Float = 16
  var safe_area = ExactSafeAreaInsets()
  var regions = ExactLayoutRegions()
  var keyboard_height: Float = 0
  var fold = ExactViewportFold()
  var preferences: UInt32 = 0
}
struct ExactColumnRect {
  var column: UInt32 = 0, x_px: Float = 0, width_px: Float = 0, visible = false
}
struct ExactNativeBand { var available: UInt8 = 0 }
struct ExactScrollTerms {
  var overlap = ExactSafeAreaInsets(), keyboard = ExactSafeAreaInsets(),
    reach = ExactSafeAreaInsets()
}
struct ExactScrollClearance {
  var padding = ExactSafeAreaInsets(), credit = ExactSafeAreaInsets()
}
struct ExactSceneHeader { var revision: UInt64 = 1 }
struct ExactSceneNode {
  var node: UInt32 = 0, width: Float = 0, height: Float = 0
  var frame: CGRect { CGRect(x: 0, y: 0, width: CGFloat(width), height: CGFloat(height)) }
}
struct ExactSceneScrollExtent {
  var node: UInt32 = 0, width: Float = 0, height: Float = 0, keyboard_dismissal: UInt32 = 0
}
struct ExactSceneRemoval { var table: UInt32 = 0, key: UInt64 = 0 }
struct ReorderClearance: Equatable { let edges: UIEdgeInsets }

final class Snapshot {
  var header = ExactSceneHeader()
  var nodes: [UInt32: ExactSceneNode] = [:]
  var rows: [UInt32: ExactSceneScrollExtent] = [:]
  var extents: [UInt32: CGSize] = [:]
  func node(_ id: UInt32) -> ExactSceneNode? { nodes[id] }
  func row<T>(_ id: UInt32, _ table: SceneTable) -> T? { rows[id] as? T }
  func scrollExtent(_ id: UInt32) -> CGSize { extents[id] ?? .zero }
}

typealias ViewportScrollBase = UIScrollView

@MainActor var lastSentSample = ExactViewportSample()
@MainActor func exact_session_resize_placed(
  _: UnsafeMutableRawPointer?, _ sample: UnsafePointer<ExactViewportSample>, _: Float
) -> Int32 {
  lastSentSample = sample.pointee
  return 0
}
@MainActor func exact_session_resize_placed_chain(
  _: UnsafeMutableRawPointer?, _ sample: UnsafePointer<ExactViewportSample>, _: Float,
  _: UnsafePointer<ExactNativeBand>?, _: Int
) -> Int32 {
  lastSentSample = sample.pointee
  return 0
}
func exact_session_column_rects(
  _: UnsafeMutableRawPointer?, _: UnsafeMutablePointer<ExactColumnRect>?, _: Int
) -> Int { 0 }
func exact_session_viewport_cover(_: UnsafeMutableRawPointer?) -> Bool { false }
func exact_session_resize_with_insets(
  _: UnsafeMutableRawPointer?, _: Float, _: Float, _: Float, _: ExactSafeAreaInsets
) -> Int32 { 0 }
@MainActor func openKeyboardMinY(in _: UIView) -> CGFloat? { nil }
@MainActor func usesScrollTerms(_: SessionView) -> Bool { true }
@MainActor func scrollTermsHook(_ view: SessionView, _: UInt64, _ id: UInt32) -> ExactScrollTerms? {
  view.termsById[id]
}
@MainActor func usesScrollPadding(_: SessionView) -> Bool { true }
@MainActor func scrollPaddingHook(
  _ view: SessionView, _: UInt64, _ id: UInt32
) -> ExactScrollClearance? {
  view.clearanceById[id] ?? ExactScrollClearance()
}
@MainActor func scrollPolicyHook(_ view: SessionView, _ id: UInt32) -> ViewportScrollInsets.Policy?
{
  view.policyById[id]
}
@MainActor func appliedScrollMarginWidth(_ view: SessionView, _ id: UInt32) -> CGFloat {
  guard let margin = view.scrollInsets.applied[id]?.policy?.content else { return 0 }
  return margin.left + margin.right
}
@MainActor func hasRefreshControl(_: SessionView, _: UIScrollView) -> Bool { false }

final class TrackingRootView: UIView {
  var layoutRequests = 0
  override func setNeedsLayout() {
    layoutRequests += 1
    super.setNeedsLayout()
  }
}

@MainActor func usesDocumentRegions(_ view: SessionView) -> Bool { view.readsRegions }

final class SessionView: UIView {
  var readsRegions = true
  var session: UnsafeMutableRawPointer? = UnsafeMutableRawPointer.allocate(
    byteCount: 8, alignment: 8)
  var snapshot: Snapshot? = Snapshot()
  var views: [UInt32: UIView] = [:]
  var scrollInsets = ViewportScrollInsets()
  var viewport = CGSize.zero
  var rotatingFrom: CGSize?
  var acknowledgement: CFRunLoopObserver?
  var acknowledgeViewport: ((CFRunLoopObserver?, CFRunLoopActivity) -> Void)?
  var font: Float = 16
  var viewportInsets = UIEdgeInsets.zero
  var viewportUpdatePending = false
  let applyingFieldRevision = false
  var contentRect: CGRect { bounds }
  var termsById: [UInt32: ExactScrollTerms] = [:]
  var clearanceById: [UInt32: ExactScrollClearance] = [:]
  var policyById: [UInt32: ViewportScrollInsets.Policy] = [:]
  deinit { session?.deallocate() }
  func take() {}
  func refuse(_ msg: String) {
    fputs("refused: \(msg)\n", stderr)
    exit(1)
  }
  func sessionError() -> String { "err" }
}

func check(_ cond: Bool, _ msg: String) {
  if !cond {
    fputs("FAIL: \(msg)\n", stderr)
    exit(1)
  }
}

@main
struct ProbeMain {
  @MainActor static func main() {
    // 1. FoldHost.sendSample reads the enclosing controller's margins rather than a plain
    //    SessionView subview's default 8 pt margins, converts them into SessionView bounds,
    //    keeps corner-adapted safe area on SessionView, and falls back to bare SessionView.
    let host = UIView(frame: CGRect(x: 0, y: 0, width: 669, height: 951))
    let controller = ScreenController()
    let rootView = TrackingRootView(frame: host.bounds)
    controller.view = rootView
    controller.viewRespectsSystemMinimumLayoutMargins = false
    rootView.insetsLayoutMarginsFromSafeArea = false
    rootView.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 59, leading: 20, bottom: 34, trailing: 20)
    host.addSubview(rootView)
    rootView.layoutIfNeeded()

    // Leave SessionView's own layoutMargins untouched (UIKit's default 8 pt subview margins).
    let session = SessionView(frame: rootView.bounds)
    rootView.addSubview(session)
    session.layoutIfNeeded()

    let fold = FoldHost.ensure(on: session)
    _ = fold.sendSample(
      session: session.session!, view: session, size: session.bounds.size, font: 16,
      insets: ExactSafeAreaInsets(), changed: true)
    check(
      lastSentSample.regions.present
        && lastSentSample.regions.edges.1.3 == 20 && lastSentSample.regions.edges.1.1 == 20,
      "controller document margins lost: got \(lastSentSample.regions.edges.1)")

    // Margin-only update at fixed size triggers ScreenController.viewLayoutMarginsDidChange.
    rootView.layoutRequests = 0
    rootView.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 59, leading: 24, bottom: 34, trailing: 24)
    controller.viewLayoutMarginsDidChange()
    check(rootView.layoutRequests > 0, "viewLayoutMarginsDidChange did not schedule layout")
    rootView.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 59, leading: 20, bottom: 34, trailing: 20)

    // Inset non-cover session clears top/bottom edges while keeping side margins and its own
    // corner-adapted safe area.
    session.frame = CGRect(x: 0, y: 59, width: 669, height: 858)
    session.layoutIfNeeded()
    _ = fold.sendSample(
      session: session.session!, view: session, size: session.bounds.size, font: 16,
      insets: ExactSafeAreaInsets(), changed: true)
    check(
      lastSentSample.regions.edges.1.0 == 0 && lastSentSample.regions.edges.1.2 == 0
        && lastSentSample.regions.edges.1.3 == 20 && lastSentSample.regions.edges.1.1 == 20,
      "inset session regions not converted to session bounds: got \(lastSentSample.regions.edges.1)"
    )
    if #available(iOS 26.0, *) {
      let saV = session.edgeInsets(for: .safeArea(cornerAdaptation: .vertical))
      let saH = session.edgeInsets(for: .safeArea(cornerAdaptation: .horizontal))
      check(
        lastSentSample.regions.edges.0 == (
          Float(saV.top), Float(saH.right), Float(saV.bottom), Float(saH.left)
        ),
        "safe-area corner adaptation left session view: got \(lastSentSample.regions.edges.0)")
    }

    // Bare SessionView directly in a plain container with no controller uses its own margins.
    let bareHost = UIView(frame: CGRect(x: 0, y: 0, width: 466, height: 678))
    let bare = SessionView(frame: bareHost.bounds)
    bare.insetsLayoutMarginsFromSafeArea = false
    bare.preservesSuperviewLayoutMargins = false
    bare.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 12, leading: 16, bottom: 14, trailing: 18)
    bareHost.addSubview(bare)
    bare.layoutIfNeeded()
    _ = FoldHost.ensure(on: bare).sendSample(
      session: bare.session!, view: bare, size: bare.bounds.size, font: 16,
      insets: ExactSafeAreaInsets(), changed: true)
    check(
      lastSentSample.regions.edges.1.3 == 16 && lastSentSample.regions.edges.1.1 == 18,
      "bare session lost its own margins: got \(lastSentSample.regions.edges.1)")

    bare.readsRegions = false
    let plain = FoldHost.ensure(on: bare)
    _ = plain.sendSample(
      session: bare.session!, view: bare, size: bare.bounds.size, font: 16,
      insets: ExactSafeAreaInsets(top: 31), changed: true)
    check(
      !lastSentSample.regions.present && lastSentSample.safe_area.top == 31,
      "safe-area-only session sampled document regions")
    bare.layoutMargins.left += 10
    bare.layoutIfNeeded()
    let repeatReport = plain.sendSample(
      session: bare.session!, view: bare, size: bare.bounds.size, font: 16,
      insets: ExactSafeAreaInsets(top: 31), changed: false)
    check(repeatReport == nil, "unread margins triggered a viewport report")

    // 2. Document-region padding credit pays the native side band on a plain vertical scroll
    //    without adding contentInset or horizontal travel.
    let snap = session.snapshot!
    let credited = ViewportScroll(frame: CGRect(x: 0, y: 0, width: 466, height: 678))
    credited.tag = 9
    session.addSubview(credited)
    session.views[9] = credited
    session.locateScrollInset(9, under: session)
    snap.nodes[9] = ExactSceneNode(node: 9, width: 466, height: 678)
    snap.rows[9] = ExactSceneScrollExtent(node: 9, width: 0, height: 1315)
    snap.extents[9] = CGSize(width: 466, height: 1315)
    var ids: Set<UInt32> = [9]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    session.termsById[9] = ExactScrollTerms(
      overlap: ExactSafeAreaInsets(top: 0, right: 84, bottom: 0, left: 0))
    session.clearanceById[9] = ExactScrollClearance(
      padding: ExactSafeAreaInsets(top: 0, right: 104, bottom: 0, left: 20),
      credit: ExactSafeAreaInsets(top: 0, right: 84, bottom: 0, left: 0))
    session.applyReportedInsets()
    let rxCredited =
      credited.contentSize.width + credited.adjustedContentInset.left
      + credited.adjustedContentInset.right - credited.bounds.width
    check(
      credited.contentInset.right == 0 && credited.contentSize.width == 466 && rxCredited == 0,
      "credited document padding added inset or travel: inset=\(credited.contentInset.right) width=\(credited.contentSize.width) rx=\(rxCredited)"
    )

    // 3. A clipped port whose raw layout width rounds down on pixel snapping still fits the
    //    pixel-aligned port bounds without leaving subpixel horizontal travel.
    let clipped = ViewportScroll(frame: CGRect(x: 0, y: 0, width: 466, height: 678))
    clipped.tag = 10
    session.addSubview(clipped)
    session.views[10] = clipped
    session.locateScrollInset(10, under: session)
    let rawWidth: Float = 466.3
    snap.nodes[10] = ExactSceneNode(node: 10, width: rawWidth, height: 678)
    snap.rows[10] = ExactSceneScrollExtent(node: 10, width: rawWidth, height: 1315)
    snap.extents[10] = CGSize(width: CGFloat(rawWidth), height: 1315)
    ids = [10]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    check(
      clipped.contentSize.width <= clipped.bounds.width && clipped.contentSize.width == 466,
      "clipped fractional width exceeded port: width=\(clipped.contentSize.width) bounds=\(clipped.bounds.width)"
    )

    // 4. Genuine horizontal overflow keeps its full content width, and authored D5.1 content
    //    margins keep their travel across subsequent syncScrollExtents passes.
    let strip = ViewportScroll(frame: CGRect(x: 0, y: 0, width: 466, height: 100))
    strip.tag = 12
    session.addSubview(strip)
    session.views[12] = strip
    session.locateScrollInset(12, under: session)
    snap.nodes[12] = ExactSceneNode(node: 12, width: 466, height: 100)
    snap.rows[12] = ExactSceneScrollExtent(node: 12, width: 900, height: 0)
    snap.extents[12] = CGSize(width: 900, height: 100)
    ids = [12]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    check(strip.contentSize.width == 900, "horizontal scroller width was clipped")

    let authored = ViewportScroll(frame: CGRect(x: 0, y: 0, width: 240, height: 40))
    authored.tag = 13
    session.addSubview(authored)
    session.views[13] = authored
    session.locateScrollInset(13, under: session)
    snap.nodes[13] = ExactSceneNode(node: 13, width: 240, height: 40)
    snap.extents[13] = CGSize(width: 220, height: 40)
    ids = [13]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    session.termsById[13] = ExactScrollTerms()
    session.policyById[13] = ViewportScrollInsets.Policy(
      content: UIEdgeInsets(top: 10, left: 16, bottom: 10, right: 84))
    session.applyReportedInsets()
    ids = [13]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    let travel =
      authored.contentSize.width + authored.adjustedContentInset.left
      + authored.adjustedContentInset.right - authored.bounds.width
    check(
      authored.contentSize.width == 220 && travel == 80,
      "authored D5.1 margins lost horizontal travel: width=\(authored.contentSize.width) travel=\(travel)"
    )

    // 5. A plain unclipped port receiving a late side inset refits in the same pass without
    //    gaining sideways travel, and restores its full port width once the inset clears.
    let late = ViewportScroll(frame: CGRect(x: 0, y: 0, width: 466, height: 678))
    late.tag = 14
    session.addSubview(late)
    session.views[14] = late
    session.locateScrollInset(14, under: session)
    snap.nodes[14] = ExactSceneNode(node: 14, width: 466, height: 678)
    snap.rows[14] = ExactSceneScrollExtent(node: 14, width: 0, height: 1315)
    snap.extents[14] = CGSize(width: 466, height: 1315)
    ids = [14]
    session.syncScrollExtents(&ids, removals: [ExactSceneRemoval](), snapshot: snap) { s, _, sz in
      s.contentSize = sz
    }
    session.termsById[14] = ExactScrollTerms(
      overlap: ExactSafeAreaInsets(top: 0, right: 84, bottom: 0, left: 0))
    session.applyReportedInsets()
    let rxLate =
      late.contentSize.width + late.adjustedContentInset.left
      + late.adjustedContentInset.right - late.bounds.width
    check(
      late.contentSize.width == 382 && rxLate == 0,
      "late plain side inset gained sideways travel: width=\(late.contentSize.width) rx=\(rxLate)"
    )
    session.termsById[14] = ExactScrollTerms()
    session.applyReportedInsets()
    check(late.contentSize.width == 466, "clearing plain side inset did not restore port width")

    print("SCROLL_WIDTH_AND_REGIONS_OK")
  }
}
