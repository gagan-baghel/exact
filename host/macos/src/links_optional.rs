//! Optional AppKit host-feature link emitters (`Scroll`, `RowRecycle`, `Router`, `Dialogs`,
//! `Menus`, `Chrome`, `Href`, `Material`, `DragDrop`, `ColourScopes`; `LLP 1252`, `P9`).
//!
//! Unselected subsystems emit `@inline(__always)` no-ops so release binaries like `apps/hello`
//! compile and link strictly zero bytes of unused AppKit chrome/dialog/scroll/menu machinery.

use crate::build::SelectedPlan;
use crate::links::{bindings, hooks, optional};
use exact_apple_tool::swift_sources;
use std::fmt::Write;

pub(crate) fn emit_wheel_links(selected: &SelectedPlan, swift: &mut String) {
    swift_sources!(swift; selected.wheel => [r#"class MacTextBase: SceneBitmapView {
  var wheelNode: UInt32?
  var acceptsWheel: Bool { wheelNode != nil && NSApp?.currentEvent?.type == .scrollWheel }
}
@MainActor func applyMacTextWheel(_ view: NSView, _ snapshot: Snapshot, _ id: UInt32) {
  guard let text = view as? SceneTextView else { return }
  let row: ExactScenePointerTarget? = snapshot.row(id, .pointertarget)
  text.wheelNode = (row?.wheel ?? 0) != 0 && snapshotEffectRow(snapshot, id)?.interactive != 0 ? id : nil
}
"#] else r#"typealias MacTextBase = SceneBitmapView
extension SceneTextView {
  @inline(__always) var acceptsWheel: Bool { false }
}
"#);
    if !selected.pointer {
        return;
    }
    if !selected.wheel {
        swift.push_str("@inline(__always) func applyMacTextWheel(_ view: NSView, _ snapshot: Snapshot, _ id: UInt32) {}\n");
        if !selected.history_swipe {
            swift.push_str(r#"struct MacWheelInput {
  @inline(__always) func route(_ host: SessionView, _ event: NSEvent, _ window: NSWindow?) -> Bool { false }
  @inline(__always) func cancel() {}
}
"#);
            return;
        }
        swift.push_str("extension SceneTextView { var wheelNode: UInt32? { nil } }\n");
    }
    swift.push_str(include_str!("../swift/Wheel.swift"));
    swift_sources!(swift; selected.scroll => [r#"@MainActor func macWheelScroll(_ view: NSView, _ dx: CGFloat, _ dy: CGFloat, _ choosing: Bool) -> (UInt32?, Bool) {
  guard let scroll = view as? SceneScrollView else { return (nil, view is NSScrollView) }
  return (scroll.nodeId, choosing && scroll.canConsumeWheel(dx: dx, dy: dy))
}
"#] else "@MainActor func macWheelScroll(_ view: NSView, _ dx: CGFloat, _ dy: CGFloat, _ choosing: Bool) -> (UInt32?, Bool) { (nil, view is NSScrollView) }\n");
    swift_sources!(swift; selected.history_swipe => [include_str!("../swift/HistorySwipe.swift")]
        else r#"struct MacHistoryInput {
  @inline(__always) func cancel() {}
  @inline(__always) func begin(_ event: NSEvent, _ send: @escaping (String) -> Void) -> Bool { false }
}
"#);
}

/// Only standalone products with captured sessions can answer placement requests.
pub(crate) fn list_placement_prefix(selected: &SelectedPlan) -> Option<&'static str> {
    (selected.scroll && selected.virtual_lists && !selected.origin && selected.captured.is_some())
        .then(|| selected.session_prefix())
}

pub(crate) fn emit_optional_host_links(
    selected: &SelectedPlan,
    header: &mut String,
    swift: &mut String,
) {
    let geometry = selected.scroll && selected.scroll_geometry && !selected.origin;
    let worker = geometry && selected.worker_engine;
    bindings! { header, swift, "exact_worker_";
        worker, "int32_t", "next_scroll_geometry",
            "void *, size_t *, ExactContentOwnerId *, uint8_t *, ExactScrollMeasurement *" => "let nextMacScrollGeometry";
        worker, "int32_t", "update_scroll_geometry",
            "void *, uint64_t, ExactContentOwnerId, const ExactScrollMeasurement *" => "let exact_session_update_scroll_geometry";
    }
    swift_sources!(swift; geometry => [
        optional(!worker, "let nextMacScrollGeometry = exact_session_next_scroll_sample\n"),
        include_str!("../swift/ScrollGeometry.swift"),
        include_str!("../swift/GeometryClip.swift")
    ] else r#"
typealias MacGeometryClip = NSClipView
struct MacScrollGeometry {
  func schedule(_ host: SessionView, node: UInt32? = nil) {}
  func retry(_ host: SessionView) {}
}
"#);
    if let Some(prefix) = list_placement_prefix(selected) {
        let worker = selected.worker_engine;
        let result = if worker { "bool" } else { "void" };
        let discard = if worker { "_ = " } else { "" };
        header.push_str(&format!(
            "size_t {prefix}list_rows(void *, uint32_t, double *);\n\
             bool {prefix}placed(void *, uint64_t, uint32_t, const ExactSceneTarget *, uint32_t, uint32_t, uint32_t, double, double, bool);\n\
             {result} {prefix}place_lists(void *, double);\n"
        ));
        swift.push_str(&format!(
            r#"let appListRows = {prefix}list_rows
let appListPlaced = {prefix}placed
typealias ListPlacementRow = ExactSceneScrollPlacement
func appListPlacementRow(_ snapshot: Snapshot?, _ id: UInt32) -> ExactSceneScrollPlacement? {{ snapshot?.row(id, .scrollplacement) }}
/// Core publishes placement requests once the host answers them, at this display's pixel.
@MainActor func enableAppListPlacement(_ host: SessionView, _ session: UnsafeMutableRawPointer) {{
  let scale = host.window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 0
  {discard}{prefix}place_lists(session, scale > 0 ? 1 / Double(scale) : 0)
}}
"#
        ));
    } else {
        swift_sources!(swift; selected.scroll => [r#"@inline(__always) func appListRows(_ session: UnsafeMutableRawPointer, _ node: UInt32, _ endSlack: UnsafeMutablePointer<Double>?) -> Int { 0 }
@inline(__always) func appListPlaced(_ session: UnsafeMutableRawPointer, _ sessId: UInt64, _ pubGen: UInt32, _ target: UnsafePointer<ExactSceneTarget>, _ sequence: UInt32, _ epoch: UInt32, _ run: UInt32, _ applied: Double, _ offset: Double, _ cancelled: Bool) -> Bool { true }
typealias ListPlacementRow = (sequence: UInt32, input_epoch: UInt32, kind: UInt32, run: UInt32, total: Float)
@inline(__always) func appListPlacementRow(_ snapshot: Snapshot?, _ id: UInt32) -> ListPlacementRow? { nil }
"#]);
        swift.push_str(
            "@inline(__always) func enableAppListPlacement(_ host: SessionView, _ session: UnsafeMutableRawPointer) {}\n",
        );
    }
    swift_sources!(swift; selected.archive_plan.images && selected.symbol_paint => [
        exact_scene_images::SYMBOL_INK_SWIFT,
        include_str!("../../../apple/image-pipeline/SymbolPaint.swift")
    ]);
    swift_sources!(swift; selected.focus_ring_override => [r#"@MainActor func syncMacFocusRing(_ view: NSView, _ flags: UInt32) {
  let suppress = flags & SceneFlag.suppressFocusRing != 0
  guard suppress || view.focusRingType == .none else { return }
  // A recycled control can move between declarations with different outlines.
  func apply(_ owner: NSView) {
    let normal: NSFocusRingType = owner is SceneControlView ? .exterior : .default
    let ring: NSFocusRingType = suppress ? .none : normal
    if owner.focusRingType != ring { owner.focusRingType = ring }
  }
  apply(view)
  let target = macFocusTargetView(view)
  if target !== view { apply(target) }
}
"#] else "@inline(__always) func syncMacFocusRing(_ view: NSView, _ flags: UInt32) {}\n");
    swift_sources!(swift; selected.field_keys => [r#"typealias MacKeyListeners = MacProjectionIndex<UInt32>
@MainActor func syncMacKeyListeners(
  _ host: SessionView, _ snapshot: Snapshot, _ revision: Revision,
  _ changed: Set<UInt32>, _ removed: [UInt32], _ reordered: Bool
) {
  var candidates = Set<UInt32>()
  for row in revision.nodes where row.flags & SceneFlag.fieldKey != 0 {
    candidates.insert(row.node)
  }
  if candidates.isEmpty && host.keyListeners.order.isEmpty { return }
  // Inherited availability is checked at dispatch. Only membership and order are cached.
  _ = host.keyListeners.update(
    whole: revision.header.whole != 0, candidates: candidates, changed: changed, removed: removed,
    reordered: reordered, refreshAll: false, roots: revision.children.prefix(Int(revision.header.roots)),
    inherits: false, parent: { snapshot.parent($0) }, children: snapshot.children
  ) { id in
    guard let node = snapshot.node(id), node.flags & SceneFlag.fieldKey != 0 else { return nil }
    return id
  }
}
"#] else r#"struct MacKeyListeners { var order: [UInt32] { [] } }
@inline(__always) func syncMacKeyListeners(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, _ changed: Set<UInt32>, _ removed: [UInt32], _ reordered: Bool) {}
"#);
    if selected.viewport && !selected.origin {
        let opening = if selected.worker_engine {
            selected.opening_cover.to_string()
        } else {
            "exact_session_viewport_cover(session)".to_owned()
        };
        swift.push_str(&format!(
            "func openingViewportCover(_ session: UnsafeMutableRawPointer) -> Bool {{ {opening} }}\n"
        ));
        if selected.system_scheme || selected.window_content_insets || selected.screen_insets {
            let prefix = selected.session_prefix();
            let scheme = optional(selected.system_scheme, "_and_scheme");
            let flags = optional(selected.system_scheme, ", bool, bool");
            header.push_str(
                "typedef struct { float x, y, width, height; } ExactWindowRect;\n\
                 typedef struct { ExactWindowRect session, content, display; ExactSafeAreaInsets content_safe; double page_zoom; } ExactWindowFrames;\n"
            );
            bindings! { header, swift, prefix;
                true, "int32_t", format_args!("resize_with_window_insets{scheme}"),
                    format_args!("void *, float, float, float, ExactSafeAreaInsets, bool, ExactSafeAreaInsets, bool, ExactSafeAreaInsets, const ExactWindowFrames *{flags}") => "private let reportWindowInsets";
            }
            for (name, enabled) in [
                ("readsWindowContent", selected.window_content_insets),
                ("readsScreen", selected.screen_insets),
                ("readsNativeChain", selected.native_chain),
            ] {
                writeln!(swift, "private let {name} = {enabled}").unwrap();
            }
            if selected.native_chain
                && (selected.route_sheets || selected.dialog_sheets)
                && selected.captured.is_some()
            {
                header.push_str("typedef struct { ExactWindowRect pane, presenter, session, display; ExactSafeAreaInsets pane_safe, presenter_safe, session_safe, content, screen; uint32_t has_screen; } ExactSheetGeometry;\n");
                bindings! { header, swift, prefix;
                    true, "int32_t", "update_sheet",
                        "void *, ExactContentOwnerId, const ExactOwnerSample *, const ExactSheetGeometry *" => "private let reportSheet";
                    selected.route_inspectors, "int32_t", "update_column",
                        "void *, ExactContentOwnerId, const ExactOwnerSample *, const ExactSheetGeometry *, const ExactWindowFrames *" => "private let reportColumn";
                }
                swift_sources!(swift; !selected.route_inspectors => ["private func reportColumn(_ h: UnsafeMutableRawPointer, _ id: ExactContentOwnerId, _ sample: UnsafePointer<ExactOwnerSample>, _ geometry: UnsafePointer<ExactSheetGeometry>, _ frames: UnsafePointer<ExactWindowFrames>) -> Int32 { -1 }\n"]);
            }
            swift.push_str(include_str!("../swift/WindowInsets.swift"));
            swift_sources!(swift; selected.system_scheme => [include_str!("../swift/SystemScheme.swift")]
                else include_str!("../swift/GeometryOnly.swift"));
        } else {
            swift.push_str(include_str!("../swift/ViewInsets.swift"));
        }
        swift.push_str(include_str!("../swift/Viewport.swift"));
    } else {
        swift.push_str(
            r#"
@MainActor struct AppViewport {
  let opening = false
  private var lastSize: CGSize = .zero
  func stop() {}

  mutating func start(_ view: SessionView, _ session: UnsafeMutableRawPointer) {
    lastSize = view.bounds.size
  }

  @inline(__always) func applied(_ view: SessionView, _ session: UnsafeMutableRawPointer, _ revision: Revision) {}

  mutating func resize(_ view: SessionView, _ session: UnsafeMutableRawPointer) -> Int32 {
    let size = view.bounds.size
    guard size.width > 0, size.height > 0, size != lastSize else { return 0 }
    guard exact_session_resize(session, Float(size.width), Float(size.height), Float(NSFont.systemFontSize)) else { return -1 }
    lastSize = size
    return 1
  }
}
"#,
        );
    }
    emit_host_init_and_window_links(selected, swift);
    if selected.choice_states || selected.collects_menu_rows() {
        use exact_scene::state::{CHECKED, PRESSED, SELECTED};
        let mask = CHECKED | PRESSED | SELECTED;
        writeln!(swift, "let macChoiceMask: UInt32 = {mask}").unwrap();
    }
    swift_sources!(swift; selected.choice_states => [include_str!("../swift/Choices.swift")]
        else r#"typealias MacChoiceBox = SceneBoxView
@inline(__always) func syncMacChoice(_ view: SceneControlView, _ snapshot: Snapshot) {}
@inline(__always) func paintMacChoice(_ view: SceneControlView, _ layer: CALayer, _ pressed: Bool) {}
"#);
    swift_sources!(swift; selected.tab_indices => [r#"let macHasTabRanks = true
func macTabRank(_ snapshot: Snapshot, _ id: UInt32) -> Int64? {
  guard let row: ExactSceneKeyboardHints = snapshot.row(id, .keyboardhints), row.flags & 1 != 0 else { return nil }
  return row.rank
}
func macTabRanksChanged(_ revision: Revision) -> Bool {
  !revision.keyboard_hints.isEmpty || revision.removals.contains { $0.table == SceneTable.keyboardhints.rawValue }
}
"#] else r#"let macHasTabRanks = false
@inline(__always) func macTabRank(_ snapshot: Snapshot, _ id: UInt32) -> Int64? { nil }
@inline(__always) func macTabRanksChanged(_ revision: Revision) -> Bool { false }
"#);
    swift_sources!(swift; selected.retain_focus => [r#"func macRetainsFocus(_ snapshot: Snapshot, _ id: UInt32) -> Bool {
  var node: UInt32? = id
  while let at = node {
    if let row: ExactSceneKeyboardHints = snapshot.row(at, .keyboardhints), row.flags & 2 != 0 { return true }
    node = UInt32(exactly: snapshot.parent(at))
  }
  return false
}
"#] else "@inline(__always) func macRetainsFocus(_ snapshot: Snapshot, _ id: UInt32) -> Bool { false }\n");
    swift_sources!(swift; selected.return_presses => [r#"func macReturnPresses(_ control: SceneControlView) -> Bool {
  guard let snapshot = control.enclosingSessionView()?.snapshot else { return false }
  var node = control.nodeId
  while let parent = UInt32(exactly: snapshot.parent(node)) {
    if let row: ExactSceneKeyboardHints = snapshot.row(parent, .keyboardhints), row.flags >> 2 != 0 {
      return row.flags >> 2 == 2
    }
    node = parent
  }
  return false
}
"#] else "@inline(__always) func macReturnPresses(_ control: SceneControlView) -> Bool { false }\n");
    hooks! { swift, selected.tooltips;
        "macHasTitle(_ snapshot: Snapshot, _ id: UInt32) -> Bool" =>
            "exact_snapshot_row(snapshot.raw, SceneTable.advisorytitle.rawValue, UInt64(id)) != nil", "false";
        "macAdvisoryTitle(_ snapshot: Snapshot, _ id: UInt32) -> String?" => [r#"{
  let text = snapshot.sideText(id, .advisorytitle)
  return text.isEmpty ? nil : text
}"#], "nil";
        @MainActor "applyMacTitle(_ view: NSView, _ snapshot: Snapshot, _ id: UInt32)" => [r#"{
  let help = macAdvisoryTitle(snapshot, id)
  if view.toolTip != help {
    view.toolTip = help
    view.setAccessibilityHelp(help)
  }
}"#];
    }
    let tabs = selected.segmented_controls();
    swift_sources!(swift; tabs => [include_str!("../swift/TabStrip.swift"), &format!(r#"let macSelectedMask: UInt32 = {}
let macCheckedMask: UInt32 = {}
func macTabContainer(_ snapshot: Snapshot, _ id: UInt32) -> Bool {{
  macTabContainer(snapshot.role(id))
}}
func macTabContainer(_ role: SceneRole) -> Bool {{
  ({} && role == .tablist) || ({} && role == .radiogroup)
}}
"#,
        exact_scene::state::SELECTED,
        exact_scene::state::CHECKED,
        selected.tab_strips,
        selected.radio_strips,
    )] else r#"@inline(__always) func macTabContainer(_ snapshot: Snapshot, _ id: UInt32) -> Bool { false }
@inline(__always) func macTabContainer(_ role: SceneRole) -> Bool { false }
@MainActor func cacheMacDisplay(_ host: SessionView, _ view: NSView, _ bitmap: NSBitmapImageRep) {
  view.cacheDisplay(in: view.bounds, to: bitmap)
}
"#);
    hooks! { swift, tabs;
        @MainActor "syncMacTabs(_ host: SessionView, _ snapshot: Snapshot, _ ids: [UInt32])" =>
            "MacTabStrip.sync(host, snapshot, ids)";
        @MainActor "macTabKeyView(_ view: NSView?) -> NSView?" => "MacTabStrip.inGroup(view)", "nil";
        @MainActor "macTabFocusNode(_ view: NSView) -> UInt32?" => "(view as? MacTabStrip)?.selectedNode", "nil";
    }
    emit_scroll_and_recycle_links(selected, header, swift);
    swift_sources!(swift; selected.hover => [include_str!("../swift/Hover.swift")]
        else "extension SessionView { @inline(__always) func updateHover(_ hit: NSView?) {} }\n");
    emit_router_and_href_links(selected, header, swift);
    emit_dialog_and_menu_links(selected, swift);
    emit_chrome_material_and_scope_links(selected, swift);
}

fn emit_host_init_and_window_links(selected: &SelectedPlan, swift: &mut String) {
    hooks! { swift, selected.workspace;
        @MainActor "installMacDocumentCommands()" => ["{ ExactTextDocument.installCommands() }"];
        @MainActor "installMacWorkspace(_ window: ExactWindow, _ host: SessionView)" =>
            "(host.workspaceStorage as? MacWorkspace)?.install(in: window)";
        @MainActor "syncMacWorkspace(_ host: SessionView, _ snapshot: Snapshot, _ whole: Bool, _ changed: Set<UInt32>, _ removed: [UInt32], _ revision: Revision)" =>
            "(host.workspaceStorage as? MacWorkspace)?.sync(snapshot, whole: whole, changed: changed, removed: removed, revision: revision)";
        @MainActor "canCloseMacWorkspace(_ window: ExactWindow) -> Bool" =>
            "(window.sessionView?.workspaceStorage as? MacWorkspace)?.windowShouldClose(window) ?? true", "true";
        @MainActor "reviewMacQuit() -> NSApplication.TerminateReply" => [r#"{
  MacWorkspace.review(windows: NSApp.windows.compactMap { $0 as? ExactWindow }) {
    NSApp.reply(toApplicationShouldTerminate: $0)
  }
}"#], ".terminateNow";
    }
    swift_sources!(swift; !selected.workspace => ["@inline(__always) func trimMacWorkspaceCaches(_ host: SessionView) {}\n"]);
    if selected.workspace {
        use exact_scene::state::*;
        let mask = SELECTED | PRESSED;
        swift.push_str(include_str!("../swift/Workspace.swift"));
        swift_sources!(swift; selected.archive_plan.mac_table => [include_str!("../swift/WorkspaceColumns.swift")]
            else include_str!("../swift/WorkspaceList.swift"));
        if selected.archive_plan.mac_table {
            let ids = serde_json::to_string(&selected.workspace_columns).unwrap();
            writeln!(swift, "let macTableIDs = {ids}").unwrap();
            writeln!(swift, "let macAscending: UInt32 = {SORTASCENDING}").unwrap();
            writeln!(swift, "let macDescending: UInt32 = {SORTDESCENDING}").unwrap();
        }
        writeln!(swift, "let macTableSelectionMask: UInt32 = {mask}").unwrap();
    }
    let key_view = if selected.field {
        "(host.views[id] as? SceneTextAreaScroll)?.textArea"
    } else {
        "nil"
    };
    swift_sources!(swift; selected.workspace => [r#"@MainActor func workspaceKeyView(_ host: SessionView, _ id: UInt32) -> NSView? {
  (host.workspaceStorage as? MacWorkspace)?.keyView(id) ?? (host.views[id] as? SceneTextAreaScroll)?.textArea
}
"#] else &format!("@inline(__always) func workspaceKeyView(_ host: SessionView, _ id: UInt32) -> NSView? {{ {key_view} }}\n"));
    swift_sources!(swift; !selected.field => [r#"@inline(__always) func addMacPlainPaste(to menu: NSMenu) {}
@inline(__always) func macWorkspaceComposing(_ host: SessionView) -> Bool { false }
@inline(__always) func finishAppFieldComposition(_ host: SessionView) -> Bool { false }
@inline(__always) func prepareAppFieldPress(_ host: SessionView, _ valid: () -> Bool) -> Bool { true }
"#]);
    swift_sources!(swift; selected.local_drops => [
        include_str!("../../../apple/swift/LocalDrop.swift"),
        include_str!("../swift/DropLinks.swift")
    ] else r#"@inline(__always) func isLocalDropHit(_ box: SceneBoxView) -> Bool { false }
extension SessionView { @inline(__always) func exitLocalDrag(_ sender: NSDraggingInfo?) {} }
extension SessionView { @inline(__always) func localLinkDrop(_ sender: NSDraggingInfo, commit: Bool) -> Bool? { nil } }
"#);
    swift.push_str(
        "@inline(__always) @MainActor func initMacOptionalHosts(_ host: SessionView) {\n",
    );
    swift_sources! { swift;
        selected.workspace => ["  host.workspaceStorage = MacWorkspace(host: host)\n"];
        selected.has_menu_host() => ["  let mh = MacMenuHost(); mh.host = host; host.menuHostStorage = mh\n"];
        selected.dialogs => ["  let dh = MacDialogHost(); dh.host = host; host.dialogHostStorage = dh\n"];
        selected.field => ["  let dd = MacDragDropHost(); dd.host = host; dd.register(on: host); host.dragDropHostStorage = dd\n"];
        selected.local_drops => ["  host.registerForDraggedTypes([.string, .html, .fileURL])\n"];
    }
    swift.push_str("}\n");

    hooks! { swift, selected.field;
        @MainActor "validateAppDrag(_ host: SessionView, _ sender: NSDraggingInfo) -> NSDragOperation" =>
            "(host.dragDropHostStorage as? MacDragDropHost)?.validateDrag(sender, in: host) ?? []", "[]";
        @MainActor "performAppDrop(_ host: SessionView, _ sender: NSDraggingInfo) -> Bool" =>
            "(host.dragDropHostStorage as? MacDragDropHost)?.performDrop(sender, in: host) ?? false", "false";
    }
}

fn emit_scroll_and_recycle_links(selected: &SelectedPlan, header: &mut String, swift: &mut String) {
    let active = selected.scroll && selected.worker_engine && !selected.origin;
    bindings! { header, swift, "exact_worker_";
        active, "void", "scroll_active", "void *, bool" => "let setAppScrollActive";
    }
    swift_sources!(swift; selected.scroll && !active => ["@inline(__always) func setAppScrollActive(_ session: UnsafeMutableRawPointer, _ active: Bool) {}\n"]);
    swift_sources!(swift; selected.scroll || (selected.box_shadow && selected.native_hints) => [include_str!("../swift/BitmapCache.swift")]);
    swift_sources!(swift; !selected.scroll => ["@inline(__always) func appRowImage(_ view: NSView, _ label: MacLabel, _ ink: CGColor, _ scale: CGFloat, _ space: CGColorSpace, _ draw: () -> CGImage?, centered: Bool = false) -> CGImage? { draw() }\n"]);
    if selected.grouped_rows {
        let metric = exact_schema::metrics::named("-exact-grouped-separator-end").unwrap();
        let exact_schema::MetricValue::Number(end) = metric.macos else {
            panic!("the Mac separator inset must resolve to points")
        };
        swift.push_str(&format!("let macGroupedLineInset: CGFloat = {end}\n"));
    }
    swift_sources!(swift; selected.grouped_rows => [include_str!("../swift/GroupedLines.swift")]
        else r#"struct MacGroupedLines {
  var shape: CAShapeLayer? { nil }
  @inline(__always) func clear() {}
  @inline(__always) func paint(_ layer: CALayer, _ fill: CALayer?, _ dark: Bool) {}
}
@inline(__always) func applyMacGroupedLines(_ host: SessionView, _ snapshot: Snapshot, _ ids: [UInt32]) {}
"#);
    swift_sources!(swift; selected.pinned_headers => [include_str!("../swift/SectionHeaders.swift")]
        else r#"struct MacHeaderFace: Equatable {
  static func pins(_ node: ExactSceneNode) -> Bool { false }
  var pinned: Bool { false }
  func ground(_ dark: Bool) -> CGColor? { nil }
}
struct MacSectionHeaders {
  func reset() {}
  func position(_ list: NSScrollView) {}
}
@inline(__always) func applyMacSectionHeaders(_ host: SessionView, _ snapshot: Snapshot, _ ids: [UInt32], changed: Set<UInt32>?) {}
"#);
    swift_sources!(swift; selected.scroll && selected.reveal => [include_str!("../swift/Reveal.swift")]
        else "struct MacReveal { @inline(__always) func apply(_ host: SessionView, _ id: UInt32, _ kind: UInt32) {} }
");
    hooks! { swift, selected.scroll;
        @MainActor "macScrollIsLive(_ view: NSView) -> Bool" =>
            ["{ (view as? SceneScrollView)?.isLiveScrolling == true }"], "false";
        "isMacScrollView(_ view: NSView) -> Bool" => ["{ view is SceneScrollView }"], "false";
        @MainActor r#"revealMacKeyView(
  _ host: SessionView?, from origin: NSView? = nil, expecting field: NSView? = nil
)"# => [r#"{
  guard let host, let id = host.activeFocusedMacNodeId(), let target = host.views[id],
    field == nil || field === target, origin?.isDescendant(of: target) != true,
    !target.isHiddenOrHasHiddenAncestor,
    let window = target.window, window === macInputWindow(host)
  else { return }
  // A parent gesture must also keep the nested document under the pointer.
  let path = macScrollPath(target)
  guard !path.contains(where: macScrollIsLive) else { return }
  for case let scroll as SceneScrollView in path {
    // AppKit counts the clip insets. Only the document's share scrolls away.
    let credit = scroll.documentCredit
    let doc = scroll.flippedDoc
    var rect = doc.convert(target.bounds, from: target)
    rect.origin.x -= credit.left
    rect.origin.y -= credit.top
    rect.size.width += credit.left + credit.right
    rect.size.height += credit.top + credit.bottom
    _ = doc.scrollToVisible(rect)
  }
}"#];
        @MainActor "appDefersRestingPointer(_ hit: NSView?) -> Bool" => [r#"{
  guard let hit else { return false }
  return macScrollPath(hit).contains(where: macScrollIsLive)
}"#], "false";
        "makeMacScrollView(_ id: UInt32, host: SessionView) -> NSView" => [r#"{
  let s = SceneScrollView(nodeId: id)
  s.host = host
  return s
}"#], "SceneBoxView(nodeId: id, frame: .zero)";
        "macScrollDocumentContainer(_ view: NSView) -> NSView?" => "(view as? SceneScrollView)?.flippedDoc", "nil";
        "macScrollDocumentNode(_ view: NSView) -> UInt32?" =>
            "(view as? FlippedDocumentView)?.scrollOwner?.nodeId", "nil";
        @MainActor "deferAppScrollOrder(_ parent: NSView, _ desired: [NSView]) -> Bool" =>
            "macCoreOffMain && (parent as? FlippedDocumentView)?.deferOrder(desired) == true", "false";
        @MainActor "forwardBoxWheelToScrollOwner(_ box: NSView, _ event: NSEvent) -> Bool" => [r#"{
  guard let owner = macScrollOwner(box) else { return false }
  owner.scrollWheel(with: event)
  return true
}"#], "false";
        "scriptAppScroll(_ host: SessionView, _ id: UInt32, _ offset: Double) -> Bool" => [r#"{
  guard let scroll = host.views[id] as? SceneScrollView else { return false }
  if !scroll.isLiveScrolling { scroll.beginScrollGesture() }
  let axis = scroll.mainAxis()
  scroll.acceptScrollRequest(axis.across ? 1 : 2)
  let clamped = max(0, min(axis.maximum, offset))
  let pt = axis.across ? NSPoint(x: clamped, y: 0) : NSPoint(x: 0, y: clamped)
  scroll.contentView.scrollToPosition(pt)
  scroll.reflectScrolledClipView(scroll.contentView)
  host.enqueueMacScroll(scroll, allowQuiet: true, interactive: true)
  host.flushMacScrollReports()
  return true
}"#], "false";
        "scriptAppScrollSettle(_ host: SessionView, _ id: UInt32) -> Bool" => [r#"{
  guard let scroll = host.views[id] as? SceneScrollView else { return false }
  scroll.finishScrollSettle()
  return true
}"#], "false";
    }
    swift_sources!(swift; selected.scroll => [
        include_str!("../../../apple/list-placement/AppliedPlacement.swift"),
        include_str!("../swift/StripReader.swift"),
        include_str!("../swift/DeferredDisplays.swift"),
        r#"@MainActor func configureMacScrollView(_ view: NSView, _ id: UInt32, _ snapshot: Snapshot, _ host: SessionView, _ testId: String?, _ axHidden: Bool) -> Bool {
  guard let scroll = view as? SceneScrollView else { return false }
  scroll.host = host
  let extent: ExactSceneScrollExtent? = snapshot.row(id, .scrollextent)
  scroll.reportAxis = extent?.report_axis ?? 0
"#,
        optional(selected.refresh, "  MacRefreshControl.sync(scroll, id, snapshot)\n"),
        optional(selected.scroll_policy, r#"  let policy: ExactSceneScrollPolicy? = snapshot.row(id, .scrollpolicy)
  scroll.setScrollPolicy(policy.map { row in
    MacScrollPolicy(
      manual: row.mode == 4, automaticIndicators: row.indicators != 2,
      content: NSEdgeInsets(
        top: CGFloat(row.content_top), left: CGFloat(row.content_left),
        bottom: CGFloat(row.content_bottom), right: CGFloat(row.content_right)),
      track: NSEdgeInsets(
        top: CGFloat(row.vertical_top), left: CGFloat(row.horizontal_left),
        bottom: CGFloat(row.vertical_bottom), right: CGFloat(row.horizontal_right)))
  }, placing: true)
"#),
        r#"  if macosHasScrollIndicators, let node = snapshot.node(id) {
    scroll.setIndicators(
      hidden: node.flags & SceneFlag.scrollbarHidden != 0,
      thin: node.flags & SceneFlag.scrollbarThin != 0)
  }
  scroll.snapAxis = macosHasSnap ? (snapshotSnapPortRow(snapshot, id)?.axes ?? 0) : 0
  let paint = snapshot.row(id, .paint) ?? ExactScenePaint()
  scroll.fill = (paint.background_light, paint.background_dark)
  scroll.applyRoundedClip(
    radius: CGFloat(paint.top_left_x),
    border: NSEdgeInsets(
      top: CGFloat(paint.top), left: CGFloat(paint.left),
      bottom: CGFloat(paint.bottom), right: CGFloat(paint.right)))
  // A content-derived name could visit every mounted row on each scroll.
  let label: ExactSceneLabel? = snapshot.row(id, .label)
  scroll.syncAccessibility(label: label == nil ? "" : snapshot.name(id), identifier: testId ?? "", hidden: axHidden)
  return true
}
func appRowRecycleContainsOld(_ plan: MacRowRecyclePlan, _ id: UInt32) -> Bool {
  plan.contains { $0.old == id }
}
"#
    ] else r#"@inline(__always) func deferMacScrollText(_ view: NSView) -> Bool { false }
@inline(__always) func trimMacScrollReports(_ host: SessionView) -> Bool { true }
struct MacScrollReports {
  var quietHitCount: Int { 0 }
  var postedCount: Int { 0 }
  func cancel() {}
  func revisitOrder(_ parents: inout [ObjectIdentifier: NSView]) {}
}
extension SessionView {
  var scrollReports: MacScrollReports { MacScrollReports() }
  @inline(__always) func prepareMacRowRecycle(_ snapshot: Snapshot, _ revision: Revision, _ removed: [UInt32]) -> Int { 0 }
  @inline(__always) func detachMacRecycledViews(_ plan: Int) -> Int { 0 }
  @inline(__always) func adoptMacRecycledViews(_ detached: Int) {}
}
@inline(__always) func appRowRecycleContainsOld(_ plan: Int, _ id: UInt32) -> Bool { false }
@inline(__always) func updateAppScrollExtent(
  _ view: NSView, _ extent: @autoclosure () -> CGSize, paneSize: CGSize? = nil,
  extentDirty: Bool = true, place: () -> Void = {}
) { place() }
@inline(__always) func configureMacScrollView(_ view: NSView, _ id: UInt32, _ snapshot: Snapshot, _ host: SessionView, _ testId: String?, _ axHidden: Bool) -> Bool { false }
@discardableResult @inline(__always) func flushAppScrollReports(_ host: SessionView, beforeDrop: Bool = false) -> Bool { true }
"#);
}

fn emit_router_and_href_links(selected: &SelectedPlan, header: &mut String, swift: &mut String) {
    swift_sources!(swift; selected.router && selected.dialogs && selected.native_hints => [r#"@MainActor func waitingForDialog(_ host: SessionView) -> Bool {
  guard let dialogs = host.dialogHostStorage as? MacDialogHost else { return false }
  return dialogs.transitions.waitForDismissal { [weak host] in
    if let host { host.routeSheets.settle(host) }
  }
}
"#] else "@inline(__always) func waitingForDialog(_ host: SessionView) -> Bool { false }\n");
    swift_sources!(swift; selected.dialogs || !selected.route_heights.is_empty() => [include_str!("../swift/SheetHeight.swift")]);
    let captured = selected.captured.is_some() && !selected.origin;
    if captured && selected.route_sheets {
        if selected.route_heights.is_empty() {
            swift.push_str(r#"struct MacRouteHeight {
  @inline(__always) mutating func open(_ route: UInt32, _ height: CGFloat, _ parent: NSWindow) -> CGFloat { height }
  @inline(__always) func fit(_ sheet: MacRouteSheet, _ pane: NSView, _ id: ExactContentOwnerId) {}
}
"#);
        } else {
            swift.push_str(include_str!("../swift/RouteHeight.swift"));
            swift.push_str("private func routeDetent(_ route: UInt32) -> MacSheetHeight? {\n  switch route {\n");
            for (route, word) in &selected.route_heights {
                writeln!(
                    swift,
                    "  case {route}: return MacSheetHeight({word:?}, initial: 0)"
                )
                .unwrap();
            }
            swift.push_str("  default: return nil\n  }\n}\n");
        }
        swift.push_str(include_str!("../swift/RouteSheets.swift"));
        let drops = selected.field || selected.local_drops;
        swift_sources!(swift; drops => [include_str!("../swift/SheetDrops.swift")]);
        swift_sources!(swift; !(selected.nav_chrome && selected.native_hints) => ["@inline(__always) func syncRouteToolbars(_ host: SessionView, _ snapshot: Snapshot) {}\n"]);
    } else {
        swift.push_str(
            r#"struct AppRouteSheets {
  @inline(__always) var front: NSWindow? { nil }
  @inline(__always) var toolbar: AnyObject? { nil }
  @inline(__always) func prepare(_ groups: [[ExactSceneEntry]]) -> UInt32? { nil }
  @inline(__always) var transitioning: Bool { false }
  @inline(__always) var probePending: Bool { false }
  @inline(__always) func deferTake() -> Bool { false }
  @MainActor @inline(__always) func settle(_ host: SessionView) { host.routeRoots.restoreFocus(host) }
  @inline(__always) func changedChrome() {}
  @inline(__always) func retry(_ host: SessionView) {}
  @inline(__always) func retire() {}
}
"#,
        );
    }
    if captured && (selected.route_sheets || selected.dialog_sheets) {
        crate::links_desktop::emit_route_owners(selected, header, swift);
        swift_sources!(swift; selected.dialog_sheets => [include_str!("../swift/DialogOwner.swift")]);
    } else {
        swift.push_str(
            r#"struct AppRouteOwners {
  @inline(__always) func fitChanged() {}
  @inline(__always) var hasMounts: Bool { false }
  @inline(__always) func pane(_ id: UInt32, _ generation: UInt32) -> NSView? { nil }
  @inline(__always) func localOrigin(_ id: UInt32, _ generation: UInt32, _ origin: CGPoint) -> CGPoint { .zero }
  @inline(__always) func retainMounted(_ snapshot: Snapshot) {}
  @inline(__always) func retry(_ host: SessionView) {}
}
"#,
        );
    }
    swift_sources!(swift; !selected.router => [r#"struct AppRouteRoots {
  @inline(__always) func restoreFocus(_ host: SessionView) {}
  var toolbarRoutes: Set<UInt32> { [] }
  var showBack: Bool { false }
  var backAllowed: Bool { false }
  var backRoute: UInt32? { nil }
  @inline(__always) func contains(_ node: UInt32) -> Bool { false }
  @inline(__always) func hides(_ node: UInt32) -> Bool { false }
  @inline(__always) func update(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision) -> Set<UInt32> { [] }
}
extension SessionView {
  @inline(__always) func performNavigationBack() -> Bool { false }
}
"#]);

    let hrefs = selected.hrefs && selected.native_hints;
    swift_sources!(swift; selected.drag_links && hrefs => [
        include_str!("../../../apple/swift/LinkOffer.swift"),
        include_str!("../swift/DragLinks.swift")
    ] else "@inline(__always) func bindDragLink(_ view: SceneControlView, _ node: ExactSceneNode?, _ snapshot: Snapshot?) {}\n");
    swift_sources!(swift; selected.spring_links && hrefs => [include_str!("../swift/SpringLinks.swift")]
        else "typealias AppSceneControl = SceneControlView\n\
             @inline(__always) func bindSpringLink(_ view: SceneControlView, _ node: ExactSceneNode, _ snapshot: Snapshot) {}\n");
    swift_sources!(swift; hrefs || selected.open_url => [&r#"struct AppExternalLinks {
  var open: (URL) -> Bool = { NSWorkspace.shared.open($0) }

  static func destination(_ text: String) -> URL? {
    guard !text.unicodeScalars.contains(where: { $0.properties.generalCategory == .control }),
      let url = URL(string: text), let scheme = url.scheme?.lowercased(),
      ["$schemes"].contains(scheme)
    else { return nil }
    return url
  }
}
"#.replace("$schemes", &crate::links::href_schemes())] else "struct AppExternalLinks {}\n");
    swift_sources!(swift; selected.open_url => [include_str!("../swift/OpenURL.swift")]
        else "struct MacURLCommand { @MainActor @inline(__always) mutating func consume(_ host: SessionView, _ kind: UInt32, _ arg: UInt32) -> Bool { false } }\n");
    swift_sources!(swift; hrefs => [r#"private func appHrefValue(_ snapshot: Snapshot, _ id: UInt32) -> String {
  snapshot.sideText(id, .href)
}
private func appExternalURL(_ snapshot: Snapshot, _ id: UInt32) -> URL? {
  AppExternalLinks.destination(appHrefValue(snapshot, id))
}
extension SceneControlView {
  override func accessibilityURL() -> URL? {
    guard axRole == .link, !axHidden, let host = enclosingSessionView(), !host.retired,
      host.views[nodeId] === self, let snapshot = host.snapshot,
      let row: ExactSceneHref = snapshot.row(nodeId, .href), row.external != 0
    else { return nil }
    return appExternalURL(snapshot, nodeId)
  }
}
func followAppHref(_ host: SessionView, _ id: UInt32, _ snapshot: Snapshot) -> Bool {
  guard let row: ExactSceneHref = snapshot.row(id, .href), let session = host.session,
    let node = snapshot.node(id)
  else { return false }
  if row.external == 0 {
    let target = ExactSceneTarget(
      revision: snapshot.header.revision, node: id, generation: node.generation)
    // Native event wire: navigate = 3.
    if postAppNativeEvent(session, target, 3, snapshot.sideText(id, .href), snapshot) {
      host.take()
    }
    return true
  }
  if let url = appExternalURL(snapshot, id) {
    _ = host.externalLinks.open(url)
  }
  return true
}
"#] else "@inline(__always) func followAppHref(_ host: SessionView, _ id: UInt32, _ snapshot: Snapshot) -> Bool { false }\n");
}

fn emit_dialog_and_menu_links(selected: &SelectedPlan, swift: &mut String) {
    swift_sources!(swift; selected.status_items => [
        include_str!("../swift/StatusItems.swift"),
        if selected.archive_plan.images {
            include_str!("../swift/StatusImages.swift")
        } else {
            "@inline(__always) func macStatusImage(_ host: SessionView, _ snapshot: Snapshot, _ id: UInt32) -> NSImage? { nil }\n"
        }
    ] else r#"@inline(__always) func hasMacStatusItems(_ host: SessionView) -> Bool { false }
@inline(__always) func macStatusButton(_ host: SessionView, _ id: UInt32) -> NSStatusBarButton? { nil }
@inline(__always) func retireMacStatusItems(_ host: SessionView) {}
"#);
    swift_sources!(swift; selected.native_hints && (selected.has_menu_host() || selected.nav_chrome) => [r#"private func decodeLenPrefixed3(_ raw: String) -> (String, String, String) {
  var bytes = ArraySlice(raw.utf8)
  func nextPart() -> String {
    guard let colon = bytes.firstIndex(of: 58),
      let length = Int(String(decoding: bytes[..<colon], as: UTF8.self)),
      length >= 0, length < bytes.endIndex - colon
    else { return "" }
    let start = colon + 1
    let end = start + length
    defer { bytes = bytes[end...] }
    return String(decoding: bytes[start..<end], as: UTF8.self)
  }
  return (nextPart(), nextPart(), nextPart())
}
"#]);
    swift_sources!(swift; selected.native_hints && selected.has_menu_host() => [
        if selected.dock {
            include_str!("../swift/Dock.swift")
        } else {
            r#"@inline(__always) func activateMacDock(_ controller: MacMainMenuController, _ owner: MacMenuHost) {}
"#
        },
        r#"@MainActor func activateAppWindowMenus(_ host: SessionView) {
  guard let menuHost = host.menuHostStorage as? MacMenuHost,
    let delegate = NSApp?.delegate as? ExactMacAppDelegate
  else { return }
  let controller = (delegate.mainMenuControllerStorage as? MacMainMenuController) ?? MacMainMenuController()
  delegate.mainMenuControllerStorage = controller
  controller.activate(menuHost)
}
@MainActor func syncAppEditorKeys(_ window: ExactWindow) {
  guard let host = window.sessionView, host.isWindowKey else { return }
  (host.menuHostStorage as? MacMenuHost)?.syncEditorKeys()
}
@MainActor func syncAppMenuCommands(
  _ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, whole: Bool,
  changed: Set<UInt32>, removed: [UInt32], reordered: Bool
) {
  guard let menuHost = host.menuHostStorage as? MacMenuHost else { return }
  var candidates = Set(revision.menu_commands.map(\.node))
  candidates.formUnion(revision.shortcuts.map(\.node))
  var refresh = !revision.entries.isEmpty || !revision.dialogs.isEmpty
  for removal in revision.removals {
    switch removal.table {
    case SceneTable.menucommand.rawValue, SceneTable.shortcut.rawValue:
      candidates.insert(UInt32(truncatingIfNeeded: removal.key))
    case SceneTable.entry.rawValue, SceneTable.dialog.rawValue: refresh = true
    default: break
    }
  }
  let updated = menuHost.commands.update(
    whole: whole, candidates: candidates, changed: changed, removed: removed, reordered: reordered,
    refreshAll: refresh, roots: revision.children.prefix(Int(revision.header.roots)),
    parent: { snapshot.parent($0) }, children: snapshot.children
  ) { id in
    let menu: ExactSceneMenuCommand? = snapshot.row(id, .menucommand)
    let shortcut: ExactSceneShortcut? = snapshot.row(id, .shortcut)
    guard menu != nil || shortcut != nil, let node = snapshot.node(id) else { return nil }
    let enabled = (node.flags & SceneFlag.disabled) == 0 && !snapshot.inert(id)
      && ((menu?.flags ?? 0) & 1) == 0 && host.hasCommandLayout(node, in: snapshot)
    let spec = menu.map { _ in decodeLenPrefixed3(snapshot.sideText(id, .menucommand)) }
    let keys = shortcut.map { _ in snapshot.sideText(id, .shortcut) } ?? spec?.1 ?? ""
    let chords = keys.split(whereSeparator: \.isWhitespace).compactMap { MacKeyChord.parse(String($0)) }
    var item: MacProjectedMenuItem?
    if let menu, let (placement, _, title) = spec, let destination = macMenuPlacement(placement) {
      let label = title.isEmpty ? snapshot.name(id) : title
      item = MacProjectedMenuItem(
        menuTitle: destination.title, title: label.isEmpty ? "Command" : label, nodeId: id,
        generation: node.generation, chord: chords.first, enabled: enabled,
        checked: (menu.flags & 2) != 0, startsSection: destination.startsSection,
        toolTip: macAdvisoryTitle(snapshot, id), inDock: destination.dock)
    } else if (spec?.0 ?? "").isEmpty && chords.contains(.settings) {
      item = MacProjectedMenuItem(
        menuTitle: "", title: "Settings…", nodeId: id,
        generation: node.generation, chord: .settings,
        enabled: enabled, checked: false, startsSection: true,
        toolTip: macAdvisoryTitle(snapshot, id), isDefaultSettings: true)
    }
    return MacMenuHost.Command(nodeId: id, item: item, chords: enabled ? chords : [])
  }
  if updated { menuHost.publishCommands() }
"#,
        optional(selected.status_items, "  syncMacStatusItems(menuHost, host, snapshot, updated || whole || reordered || refresh, changed, removed)\n"),
        "}\n"
    ] else r#"@inline(__always) func activateAppWindowMenus(_ host: SessionView) {}
@inline(__always) func syncAppEditorKeys(_ window: ExactWindow) {}
@inline(__always) func syncAppMenuCommands(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, whole: Bool, changed: Set<UInt32>, removed: [UInt32], reordered: Bool) {}
"#);
    hooks! { swift, selected.dialogs && selected.native_hints;
        "appDialogRowsChanged(_ revision: Revision) -> Bool" => ["{ !revision.dialogs.isEmpty }"], "false";
        "retireAppPopovers(_ host: SessionView)" => "(host.dialogHostStorage as? MacDialogHost)?.retirePopovers()";
        "appRemovesDialog(_ row: ExactSceneRemoval) -> Bool" => ["{ row.table == SceneTable.dialog.rawValue }"], "false";
        "isExternallyHostedAppDialog(_ host: SessionView, _ dialogId: UInt32) -> Bool" =>
            "(host.dialogHostStorage as? MacDialogHost)?.isExternallyHostedDialog(dialogId) ?? false", "false";
        "macInputWindow(_ host: SessionView) -> NSWindow?" =>
            "(host.dialogHostStorage as? MacDialogHost)?.inputWindow ?? host.routeSheets.front ?? host.window", "host.routeSheets.front ?? host.window";
        "appDialogsPresentedCount(_ host: SessionView) -> Int" =>
            "(host.dialogHostStorage as? MacDialogHost)?.presentedCount ?? 0", "0";
        "appOpenDialogsCount(_ host: SessionView) -> Int" =>
            "(host.dialogHostStorage as? MacDialogHost)?.openDialogCount ?? 0", "0";
        "requestCloseAppDialog(_ host: SessionView, _ dialogId: UInt32) -> Bool" =>
            "(host.dialogHostStorage as? MacDialogHost)?.requestCloseDialog(dialogId) ?? false", "false";
        "requestCloseTopmostAppDialog(_ host: SessionView)" =>
            "(host.dialogHostStorage as? MacDialogHost)?.requestCloseTopmost()";
        "isInsideOpenAppDialog(_ host: SessionView, _ nodeId: UInt32, _ snapshot: Snapshot) -> Bool" =>
            "(host.dialogHostStorage as? MacDialogHost)?.containsDescendant(nodeId, in: snapshot) ?? false", "false";
        "syncAppDialogs(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision)" =>
            "(host.dialogHostStorage as? MacDialogHost)?.syncDialogs(in: snapshot, revision: revision)";
        "isClosedAppDialog(_ host: SessionView, _ id: UInt32, _ snapshot: Snapshot) -> Bool" => [r#"{
  guard let row: ExactSceneDialog = snapshot.row(id, .dialog), row.commanded != 0 else { return false }
  return (host.dialogHostStorage as? MacDialogHost)?.isOpenDialog(id) != true
}"#], "false";
        r#"handleAppDialogPress(_ host: SessionView, _ id: UInt32, _ snapshot: Snapshot, _ mouseValue: String = "") -> Bool"# =>
            "(host.dialogHostStorage as? MacDialogHost)?.handleInvokerOrPart(id, snapshot, mouseValue) ?? false", "false";
    }
    swift_sources!(swift; selected.dialogs && selected.native_hints => [
        if selected.material {
            include_str!("../swift/GlassPanel.swift")
        } else {
            "@inline(__always) func macGlassPanel(_ dialogs: MacDialogHost, _ id: UInt32, _ snapshot: Snapshot, _ frame: NSRect) -> NSPanel? { nil }\n"
        },
        optional(!selected.page_zoom || selected.origin, "@inline(__always) func macPopoverContent(_: SessionView, _ content: NSView, _: NSView) -> NSView { content }\n"),
        r#"func applyAppDialogCommands(_ host: SessionView, _ commands: [MacDialogCommand]) {
  (host.dialogHostStorage as? MacDialogHost)?.applyDialogCommands(commands)
}
func snapshotDialogSpec(_ snapshot: Snapshot, _ id: UInt32) -> MacDialogSpec? {
  guard let row: ExactSceneDialog = snapshot.row(id, .dialog), row.commanded != 0,
    let node = snapshot.node(id)
  else { return nil }
  let (title, detents) = snapshot.dialogAttributes(row)
  var msgParts: [String] = []
  var actions: [MacDialogActionSpec] = []
  for sub in snapshot.subtree([id]) where sub != id {
    guard let sn = snapshot.node(sub) else { continue }
    let part: ExactSceneDialogPart? = snapshot.row(sub, .dialogpart)
    let kind = SceneKind(rawValue: sn.kind) ?? .box
    if part?.part == 2 || (kind == .text && snapshot.parent(sub) == Int64(id)) {
      let t = snapshot.text(sub)
      if !t.isEmpty { msgParts.append(t) }
    } else if part?.part == 4 {
      let label = snapshot.name(sub).isEmpty ? snapshot.text(sub) : snapshot.name(sub)
      actions.append(MacDialogActionSpec(
        node: sub, generation: sn.generation, title: label.isEmpty ? "OK" : label,
        enabled: (sn.flags & SceneFlag.disabled) == 0 && !snapshot.inert(sub),
        destructive: (part?.style ?? 0) == 2))
    }
  }
  return MacDialogSpec(
    kind: row.kind, closedBy: row.closedby, title: title,
    detents: detents,
    message: msgParts.joined(separator: "\n"),
    size: node.frame.size, actions: actions)
}
"#,
        optional(!selected.worker_engine, r#"func queryAppNativeDecisionAllowed(_ session: UnsafeMutableRawPointer, _ reqId: UInt64, _ nodeId: UInt32) -> Bool? {
  var dec = ExactSceneNativeDecision()
  guard exact_session_native_decision(session, &dec), dec.request == reqId, dec.node == nodeId else {
    return true
  }
  return dec.allowed != 0
}
"#)
    ] else r#"@inline(__always) func trimMacDialogCaches(_ host: SessionView) {}
@inline(__always) func applyAppDialogCommands<T>(_ host: SessionView, _ commands: [T]) {}
@inline(__always) func queryAppNativeDecisionAllowed(_ session: UnsafeMutableRawPointer, _ reqId: UInt64, _ nodeId: UInt32) -> Bool { true }
"#);
}

fn emit_chrome_material_and_scope_links(selected: &SelectedPlan, swift: &mut String) {
    swift_sources!(swift; selected.nav_chrome && selected.field && selected.worker_engine => [r#"@MainActor func prepareAppBackEdit(_ host: SessionView) -> Bool {
  guard let toolbar = host.toolbarHostStorage as? MacToolbarHost,
    let snapshot = host.snapshot else { return false }
  // The field that confirmed the edit can lose focus before the worker replies.
  if let pending = toolbar.confirmingField {
    if let node = snapshot.node(pending.id), node.generation == pending.generation,
      !macFieldSettled(host, node) { return false }
    toolbar.confirmingField = nil
  }
  if let id = host.activeFocusedMacNodeId(), let node = snapshot.node(id) {
    guard macFieldSettled(host, node) else { return false }
    if macWorkspaceComposing(host) { toolbar.confirmingField = (id, node.generation) }
  }
  return true
}
"#] else "@inline(__always) func prepareAppBackEdit(_ host: SessionView) -> Bool { true }\n");
    let search = selected.header_search && selected.nav_chrome && selected.native_hints;
    swift_sources!(swift; search => [include_str!("../swift/ToolbarSearch.swift")]
        else "@inline(__always) func appSearchField(_ host: SessionView, _ id: UInt32) -> NSTextField? { nil }\n\
             @inline(__always) func focusAppSearchField(_ host: SessionView, _ id: UInt32, _ notifyEngine: Bool) -> Bool? { nil }\n");
    swift_sources!(swift; selected.nav_chrome && selected.native_hints => [
        include_str!("../swift/NavigationCover.swift"),
        optional(!search, "@inline(__always) func macToolbarSearch(_: SessionView, _: Snapshot, _: NSWindow, _: MacToolbarHost, _: Set<UInt32>, _: [MacToolbarHost.Action]) -> NSToolbarItem? { nil }\n"),
        if selected.navigation_scroll && !selected.origin {
            r#"private func syncNavigationScroll(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, _ th: MacToolbarHost, whole: Bool) {
  let previous = th.primaryScrolls
  if whole {
    th.primaryScrolls.removeAll(keepingCapacity: true)
  } else {
    for removal in revision.removals where removal.table == SceneTable.chrome.rawValue {
      th.primaryScrolls.removeValue(forKey: UInt32(truncatingIfNeeded: removal.key))
    }
  }
  for row in revision.chrome {
    th.primaryScrolls[row.node] = row.scroll != 0 ? row.scroll : nil
  }
  for (route, id) in previous where th.primaryScrolls[route] != id {
    (host.views[id] as? SceneScrollView)?.setNavigationInsets(primary: false, creditLimit: NSEdgeInsets())
  }
  refreshNavigationInsets(host)
}
func refreshNavigationInsets(_ host: SessionView, route: UInt32? = nil) {
  guard let th = host.toolbarHostStorage as? MacToolbarHost,
    let session = host.session, let snapshot = host.snapshot else { return }
  func refresh(_ id: UInt32) {
    guard let scroll = host.views[id] as? SceneScrollView else { return }
    var measured = ExactNavigationClearance()
    guard exact_session_navigation_clearance(session, snapshot.header.revision, id, &measured) else { return }
    func edges(_ value: ExactSafeAreaInsets) -> NSEdgeInsets {
      NSEdgeInsets(top: CGFloat(value.top), left: CGFloat(value.left),
        bottom: CGFloat(value.bottom), right: CGFloat(value.right))
    }
    scroll.setNavigationInsets(primary: true, creditLimit: edges(measured.credit),
      padding: edges(measured.padding), readsInset: measured.edges != 0)
  }
  if let route {
    if let id = th.primaryScrolls[route] { refresh(id) }
  } else {
    for id in th.primaryScrolls.values { refresh(id) }
  }
}
"#
        } else {
            "@inline(__always) private func syncNavigationScroll(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, _ th: MacToolbarHost, whole: Bool) {}\n"
        },
        r#"@MainActor func syncAppToolbarChrome(
  _ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, whole: Bool,
  changed: Set<UInt32>, removed: [UInt32], reordered: Bool
) {
  guard let win = host.window else { return }
  let th = (host.toolbarHostStorage as? MacToolbarHost)
    ?? MacToolbarHost(identifier: "exact.macos.toolbar.\(ObjectIdentifier(host).hashValue)", host: host)
  host.toolbarHostStorage = th
  syncNavigationScroll(host, snapshot, revision, th, whole: whole)
  var candidates = Set(revision.chrome_items.map(\.node))
  var routesChanged = !revision.entries.isEmpty || !revision.chrome.isEmpty
  var modalChanged = !revision.dialogs.isEmpty
  for removal in revision.removals {
    switch removal.table {
    case SceneTable.chrome.rawValue, SceneTable.entry.rawValue: routesChanged = true
    case SceneTable.chromeitem.rawValue: candidates.insert(UInt32(truncatingIfNeeded: removal.key))
    case SceneTable.dialog.rawValue: modalChanged = true
    default: break
    }
  }
  var fieldChanged = false
  let updated = th.actions.update(
    whole: whole, candidates: candidates, changed: changed, removed: removed, reordered: reordered,
    refreshAll: routesChanged || modalChanged,
    roots: revision.children.prefix(Int(revision.header.roots)),
    parent: { snapshot.parent($0) }, children: snapshot.children
  ) { id in
    guard let row = appToolbarChromeRow(snapshot, id),
      let node = snapshot.node(id) else { return nil }
    if node.kind == SceneKind.field.rawValue {
      fieldChanged = true
      let item = MacToolbarHost.ItemSpec(identifier: "exact.search.\(id).\(node.generation)",
        title: snapshot.name(id), toolTip: nil, symbolName: nil, nodeId: id,
        enabled: snapshot.acceptsTarget(id, generation: node.generation), leading: false)
      return MacToolbarHost.Action(route: row.route, ordinal: row.ordinal, item: item, field: true)
    }
    let (title, symbol, label) = decodeLenPrefixed3(snapshot.sideText(id, .chromeitem))
    let display = title.isEmpty ? (label.isEmpty ? "Action" : label) : title
    // The native action replaces its covered header. Scene admission excludes
    // that cover alone while retaining disabled, authored inert and modal checks.
    let enabled = snapshot.acceptsTarget(id, generation: node.generation) && (row.flags & (1 << 1)) == 0
    let item = MacToolbarHost.ItemSpec(identifier: "exact.chrome.\(id)", title: display,
      toolTip: macAdvisoryTitle(snapshot, id), symbolName: symbol.isEmpty ? nil : symbol,
      nodeId: id, enabled: enabled, leading: (row.flags & 1) == 0)
    return MacToolbarHost.Action(route: row.route, ordinal: row.ordinal, item: item)
  }
  let backChanged = appToolbarBack(host).map { changed.contains($0.id) || removed.contains($0.id) } ?? false
  guard updated || whole || routesChanged || modalChanged || backChanged || fieldChanged else { return }
  host.routeSheets.changedChrome()
  installMacToolbar(host, snapshot, win, th, th, host.routeRoots.toolbarRoutes,
    host.routeRoots.showBack, host.routeRoots.backRoute)
}
@MainActor private func installMacToolbar(_ host: SessionView, _ snapshot: Snapshot, _ win: NSWindow,
  _ source: MacToolbarHost, _ th: MacToolbarHost, _ activeRoutes: Set<UInt32>,
  _ showBack: Bool, _ backRoute: UInt32?) {
    let actions = source.actions.values
    let search = macToolbarSearch(host, snapshot, win, th, activeRoutes, actions)
    let items = actions.filter { action in
      !action.field && (activeRoutes.isEmpty || action.route == 0 || activeRoutes.contains(action.route))
    }.sorted {
      $0.item.leading != $1.item.leading ? $0.item.leading : $0.ordinal < $1.ordinal
    }.map(\.item)
    if let route = backRoute, route != 0,
      let chrome: ExactSceneChrome = snapshot.row(route, .chrome),
      chrome.header != 0, chrome.bar != 2, chrome.back != 0 {
      th.bindBack(chrome, in: snapshot, dialogOpen: appOpenDialogsCount(host) > 0)
    } else {
      th.back = nil
    }
    let toolbar: NSToolbar? = items.isEmpty && !showBack && search == nil ? nil : th.toolbar
    th.sync(items: items, showBack: showBack, search: search)
    let attached = win.toolbar === th.toolbar
    guard attached != (toolbar != nil) else { return }
    // AppKit sizes the window in points even when its content has zoomed bounds.
    let prevSize = win.contentView?.frame.size ?? .zero
    if toolbar != nil, win is ExactWindow,
      let options = Bundle.main.object(forInfoDictionaryKey: "ExactWindow") as? [String: Any],
      options["compactToolbar"] as? Bool == true
    {
      win.toolbarStyle = .unifiedCompact
    }
    win.toolbar = toolbar
    if prevSize.width > 0 && prevSize.height > 0 {
      win.setContentSize(prevSize)
    }
}
"#,
        optional(selected.route_sheets && selected.captured.is_some() && !selected.origin, r#"@MainActor func syncRouteToolbars(_ host: SessionView, _ snapshot: Snapshot) {
  guard let th = host.toolbarHostStorage as? MacToolbarHost else { return }
  for sheet in host.routeSheets.windows {
    guard let route = sheet.route else { continue }
    let owner = sheet.toolbarStorage as? MacToolbarHost
      ?? MacToolbarHost(identifier: "exact.sheet.\(ObjectIdentifier(sheet).hashValue)", host: host)
    sheet.toolbarStorage = owner
    let title = snapshot.sideText(route, .chrome)
    if sheet.title != title { sheet.title = title }
    installMacToolbar(host, snapshot, sheet, th, owner, [route], sheet.pushed, sheet.pushed ? route : nil)
  }
}
"#),
        r#"
func appToolbarBack(_ host: SessionView) -> (id: UInt32, enabled: Bool)? {
  ((host.routeSheets.toolbar ?? host.toolbarHostStorage) as? MacToolbarHost)?.back
}
func appToolbarChromeRow(_ snapshot: Snapshot, _ id: UInt32) -> ExactSceneChromeItem? {
  (snapshot.row(id, .chromeitem) as ExactSceneChromeItem?).flatMap { ($0.flags & (1 << 5)) == 0 ? $0 : nil }
}
func isAppToolbarChromeNode(_ snapshot: Snapshot, _ id: UInt32) -> Bool {
  appToolbarChromeRow(snapshot, id) != nil
}
"#
    ] else "@inline(__always) func restoreMacCovers(_: SessionView, _: Snapshot, _: Revision, _: inout [UInt32]) {}\n\
             @inline(__always) func macHeaderCovered(_: Snapshot, _: UInt32) -> Bool { false }\n\
             @inline(__always) func syncAppToolbarChrome(_ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, whole: Bool, changed: Set<UInt32>, removed: [UInt32], reordered: Bool) {}\n\
             @inline(__always) func appToolbarBack(_ host: SessionView) -> (id: UInt32, enabled: Bool)? { nil }\n\
             @inline(__always) func isAppToolbarChromeNode(_ snapshot: Snapshot, _ id: UInt32) -> Bool { false }\n");
    swift_sources!(swift; selected.material && selected.native_hints && selected.field => [include_str!("../swift/FieldMaterials.swift")]
        else r#"struct MacFieldMaterials {
  @inline(__always) func compact(floor: Int) {}
  @inline(__always) subscript(_ id: UInt32) -> NSView? { nil }
  @inline(__always) func place(_ field: NSView, _ node: ExactSceneNode, _ snapshot: Snapshot) {}
  @inline(__always) func remove(_ id: UInt32) {}
}
"#);
    swift_sources!(swift; selected.button_face && selected.native_hints => [r#"func macButtonFaceSpec(_ snapshot: Snapshot, _ id: UInt32) -> MacButtonFaceSpec? {
guard let row: ExactSceneButtonFace = snapshot.row(id, .buttonface) else { return nil }
return MacButtonFaceSpec(style: row.style, controlSize: row.control_size, imagePlacement: row.image_placement, textAlign: row.text_align, lineBreak: row.line_break)
}
"#] else "@inline(__always) func macButtonFaceSpec(_ snapshot: Snapshot, _ id: UInt32) -> MacButtonFaceSpec? { nil }\n");
    if selected.material && selected.native_hints {
        emit_materials(swift);
    } else {
        swift.push_str(
            "@inline(__always) func isAppBackdropSubview(_ view: NSView) -> Bool { false }\n\
             @inline(__always) func macGlassContent(_ view: NSView) -> NSView? { nil }\n\
             @inline(__always) func macGlassOwner(_ view: NSView) -> UInt32? { nil }\n\
             struct MacMaterialCapture { mutating func prepare(_ view: NSView) {}\n func restore() {} }\n\
             @inline(__always) func trimMacMaterialCaches(_ host: SessionView) {}\n\
             struct MacGlassBackdrops {}\n\
             extension SessionView { @inline(__always) func prepareDialogGlass(_ opening: UInt32? = nil) {} }\n\
             @inline(__always) func removeAppMaterialFromBox(_ box: SceneBoxView, savingFor host: SessionView? = nil) {}\n\
             @inline(__always) func macHasMaterial(_ snapshot: Snapshot, _ id: UInt32) -> Bool { false }\n\
             @inline(__always) func applyAppMaterialOnBox(_ box: SceneBoxView, _ id: UInt32, _ snapshot: Snapshot, _ host: SessionView, closed: Bool) {}\n\
             @inline(__always) func refreshAppMaterialAppearance(_ box: SceneBoxView, _ ap: NSAppearance?) {}\n",
        );
    }

    hooks! { swift, selected.caret_color;
        @MainActor "syncAppCaret(_ host: SessionView, field: UInt32? = nil)" => [r#"{
  guard let snapshot = host.snapshot, let id = field ?? host.activeFocusedMacNodeId(),
    let view = host.views[id],
    let editor = (view as? SceneTextAreaScroll)?.textArea
      ?? ((view as? NSTextField)?.currentEditor() as? NSTextView)
  else { return }
  // The window reuses its field editor, including its previous insertion point colour.
  var color = NSColor.textInsertionPointColor
  var current: UInt32? = id
  while let node = current {
    if let scope: ExactSceneColourScope = snapshot.row(node, .colourscope),
      scope.caret != SceneScopeAccent.inherit.rawValue {
      if scope.caret == SceneScopeAccent.rgba.rawValue {
        color = packedNSColor(macViewIsDark(view) ? scope.caret_dark : scope.caret_light)
      }
      break
    }
    current = UInt32(exactly: snapshot.parent(node))
  }
  if editor.insertionPointColor != color { editor.insertionPointColor = color }
}"#];
        @MainActor "syncAppCaretRevision(_ host: SessionView, _ revision: Revision, _ topology: Bool)" => [r#"{
  if topology || !revision.scopes.isEmpty || revision.removals.contains(where: {
    $0.table == SceneTable.colourscope.rawValue
  }) {
    syncAppCaret(host)
  }
}"#];
    }
    hooks! { swift, selected.scene_admission;
        @MainActor r#"applyAppColourScopes(
  _ host: SessionView, _ snapshot: Snapshot, _ revision: Revision, whole: Bool,
  changed: Set<UInt32>, removed: [UInt32]
)"# => [r#"{
  // A whole publication can retire scopes without explicit removal rows.
  var candidates = whole ? host.installedColourScopes : changed.intersection(host.installedColourScopes)
  candidates.formUnion(revision.scopes.map(\.node))
  for id in removed where host.installedColourScopes.contains(id) { candidates.insert(id) }
  guard !candidates.isEmpty else { return }
  var roots: [UInt32] = []
  for id in candidates {
    guard let view = host.views[id] else {
      host.installedColourScopes.remove(id)
      continue
    }
    let scope: ExactSceneColourScope? = snapshot.row(id, .colourscope)
    let desired = macSchemeAppearance(scope?.scheme ?? 0)
    if desired != nil { host.installedColourScopes.insert(id) }
    else { host.installedColourScopes.remove(id) }
    if view.appearance?.name != desired?.name {
      view.appearance = desired
      host.fieldMaterials[id]?.appearance = desired
      roots.append(id)
    }
  }
  if !roots.isEmpty { host.refreshAppearances(in: snapshot.subtree(roots)) }
}"#];
    }
}

fn emit_materials(swift: &mut String) {
    swift.push_str(include_str!("../swift/Materials.swift"));
    swift.push_str("\nprivate func macBackdrop(_ row: ExactSceneMaterial) -> MacMaterial? {\n  switch row.material {\n");
    for (index, name) in exact_schema::MATERIALS.iter().enumerate() {
        let native = exact_schema::material(name)
            .unwrap()
            .macos
            .trim_start_matches('~');
        let material = match native {
            "glass" | "glassClear" => format!(
                ".glass(clear: {}, prominent: false)",
                native == "glassClear"
            ),
            _ => format!(".blur(.{native})"),
        };
        writeln!(swift, "  case {}: return {material}", index + 1).unwrap();
    }
    swift.push_str("  default: return nil\n  }\n}\n\nprivate func macButtonBackdrop(_ row: ExactSceneButtonFace) -> MacMaterial? {\n  switch row.style {\n");
    for (index, name) in exact_schema::BUTTON_STYLES.iter().enumerate() {
        let style = exact_schema::button_style(name).unwrap();
        if let Some(glass) = style.macos.trim_start_matches('~').strip_prefix("glass") {
            writeln!(
                swift,
                "  case {}: return .glass(clear: {}, prominent: {})",
                index + 1,
                name.contains("clear"),
                glass == "-accent"
            )
            .unwrap();
        }
    }
    swift.push_str("  default: return nil\n  }\n}\n");
}
