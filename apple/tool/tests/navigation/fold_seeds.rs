use std::fs;
use std::path::{Path, PathBuf};

pub const CLOCK: &str = include_str!("FoldClock.swift");
pub const STRIPS: &str = concat!(
    include_str!("../../../swift/ScrollPositionAxes.swift"),
    include_str!("../../../swift/ScrollPosition.swift"),
    include_str!("../../../swift/Reveal.swift"),
    include_str!("../ScrollPositionScene.swift"),
    include_str!("InsetStrips.swift"),
    include_str!("CompactStrip.swift"),
);

pub fn viewport_seeds(
    compile: &dyn Fn(&str, &str, &str) -> PathBuf,
) -> [(PathBuf, &'static str, bool); 86] {
    [
        ("split_bar_origin", "frameY = y.frameY", "frameY = x.frameY", "moving below the bar lost the reader"),
        ("wrong_bar_move", "abs(released - moved) < scroll.halfPixel", "true", "a partial bar move changed the reader"),
        ("lost_bar_offset", "shift.y = released", "shift.y = 0", "moving below the bar lost the reader"),
        ("stationary_list", "moved > 0, ", "", "a fractional inset moved a stationary list"),
        (
            "result_title",
            "shift.y = position.leading.y - after.top",
            "shift.y = position.leading.y - before.top",
            "the expanded result title covered the reader",
        ),
        (
            "window_adjustment",
            "scroll.contentInsetAdjustmentBehavior != .never",
            "scroll.contentInsetAdjustmentBehavior == .automatic",
            "window padding moved an adjusted reader",
        ),
        (
            "window_manual",
            "scroll.contentInsetAdjustmentBehavior != .never",
            "true",
            "window padding undid a manual scroll",
        ),
        (
            "window_motion",
            "scroll.contentInsetAdjustmentBehavior != .never, scroll.canRestoreReader",
            "scroll.contentInsetAdjustmentBehavior != .never",
            "window padding replayed live motion",
        ),
        (
            "window_horizontal",
            "horizontal: axes & 1 != 0 ? current : prior",
            "horizontal: prior",
            "window padding lost scrollLeft",
        ),
        (
            "window_vertical",
            "vertical: axes & 2 != 0 ? current : prior",
            "vertical: current",
            "window padding lost scrollLeft",
        ),
        (
            "window_edge",
            "top = y.top",
            "top = false",
            "window padding lost the first row",
        ),
        (
            "search_new_bottom",
            "scrollInsets.floatingSearch[id] = nil\n        _ = takeSearchOrigin(self, id, scroll)",
            "scrollInsets.floatingSearch[id] = nil",
            "header overrode a new bottom request",
        ),
        (
            "find_new_bottom",
            "scrollInsets.floatingSearch[id] = nil",
            "",
            "find overrode a new bottom request",
        ),
        (
            "search_horizontal",
            "if axes & 2 != 0 {",
            "if axes & 1 != 0 { _ = takeSearchOrigin(self, id, scroll) }\n      if axes & 2 != 0 {",
            "header lost its reader on a horizontal request",
        ),
        (
            "unchanged_outlet",
            "settleWindowPlacement(self, from: previous)",
            "_ = previous",
            "unchanged placement kept the temporary window size",
        ),
        (
            "pending_outlet",
            "rotatingFrom == nil && acknowledgement == nil",
            "rotatingFrom == nil",
            "pending scene replayed an old placement",
        ),
        (
            "indicator_keyboard",
            "old.keyboard ? CGFloat(old.keyboardDepth) : nil, CGFloat(bottom)",
            "old.keyboard ? old.indicators.bottom : nil, indicators.bottom",
            "changing the indicator policy reclaimed a manual scroll",
        ),
        (
            "clipped_title",
            "bar.setNeedsLayout()",
            "_ = bar",
            "contained list clipped the large title without a bar layout",
        ),
        (
            "title_on_resize",
            "previousTop != newValue.minY",
            "true",
            "bottom clearance invalidated the large title",
        ),
        (
            "title_on_sibling",
            "controller.contentScrollView(for: .top) === self",
            "true",
            "unselected list invalidated the large title",
        ),
        (
            "display_change",
            "old.width == size.height && old.height == size.width",
            "true",
            "a display change became a rotation",
        ),
        (
            "plain_resize",
            "!transform.isIdentity && ",
            "",
            "a plain resize became a rotation",
        ),
        (
            "double_exchange",
            "let before = beforeExchange ?? after",
            "let before = after",
            "inset exchange moved",
        ),
        (
            "cross_axis_exchange",
            "shift.x == 0 ? after.left : before.left",
            "before.left",
            "credited inset exchange moved",
        ),
        (
            "missing_side_unit",
            "(value * 64).rounded() == (edge * 64).rounded()",
            "abs(value - edge) <= 1.0 / 64",
            "a missing layout unit counted as full clearance",
        ),
        (
            "repeated_list_credit",
            "let safe = listSides[id]",
            "scrollPaddingHook(self, snapshot!.header.revision, id) != nil, let safe = listSides[id]",
            "repeated gallery clearance reads",
        ),
        (
            "repeated_list_insets",
            "let safe = listSides[id]",
            "listSides[id] != nil, let safe = Optional(parent.safeAreaInsets)",
            "repeated parent inset reads for eight galleries",
        ),
        (
            "stale_list_insets",
            "sameLayoutLength(after.left, 0), sameLayoutLength(after.right, 0)",
            "sameLayoutLength(before.left, 0), sameLayoutLength(before.right, 0)",
            "a pixel of side clearance clipped the gallery",
        ),
        (
            "short_list_strip",
            "parent.contentSize.width <= parent.bounds.width,",
            "parent.contentSize.width <= parent.bounds.width, parent.contentSize.height > parent.bounds.height,",
            "a fitting list clipped the gallery at the safe edge",
        ),
        (
            "wide_list_strip",
            "parent.contentSize.width <= parent.bounds.width,",
            "true,",
            "a scrolling parent lent its horizontal clearance",
        ),
        (
            "staged_strip",
            "sides == .zero || limit < saved.x || nearEnd",
            "sides == .zero",
            "sidebar resize expected 21.0",
        ),
        (
            "early_strip_end",
            " || nearEnd {",
            " {",
            "sidebar resize expected 21.0 at 22.0",
        ),
        (
            "near_strip_end",
            "guard moved || previous != nil else { return }",
            "guard moved else { return }",
            "inset exchange requested the fractional end",
        ),
        (
            "strip_before_resize",
            "inset.left - expected) > halfPixel",
            "inset.left - expected) > 0.5",
            "compact gallery at width 350.0 expected 282.",
        ),
        (
            "strip_after_resize",
            "saved.expected) <= halfPixel",
            "saved.expected) <= 0.5",
            "a new scroll lost to an earlier position",
        ),
        (
            "strip_pixel_edge",
            "!left && offset.x >= size.width + inset.right - scroll.bounds.width - tolerance",
            "!left && offset.x >= size.width + inset.right - scroll.bounds.width - 0.5",
            "sidebar resize expected 21.0 at 22.0",
        ),
        (
            "strip_new_extent",
            "guard abs(contentOffset.x + inset.left - expected)",
            "guard saved.size == contentSize, abs(contentOffset.x + inset.left - expected)",
            "inset exchange requested the fractional end",
        ),
        (
            "idle_strip",
            "guard moved || previous != nil else { return }",
            "if !moved && previous == nil { contentOffset.x = bounds.minX }",
            "idle gallery wrote its offset",
        ),
        (
            "gallery_end",
            "prior.sameCardsAtEnd,",
            "false,",
            "taller gallery misplaced reader at 40.0",
        ),
        (
            "gallery_append",
            "right && sameChildren &&",
            "right &&",
            "taller gallery misplaced reader at 110.0",
        ),
        (
            "trailing_strip",
            "guard next.width != bounds.width",
            "guard next.width > bounds.width",
            "sidebar resize expected 56.0",
        ),
        (
            "fitted_strip",
            "bounds.width >= contentSize.width && newValue.width",
            "bounds.width > contentSize.width && newValue.width",
            "sidebar resize expected 0.0",
        ),
        (
            "reset_strip",
            "strip.rememberStripReader(.init(strip))",
            "_ = strip",
            "sidebar resize expected 0.0 at 40.0 points of travel, got 21.0",
        ),
        (
            "compact_rotation",
            "guard fitting || scrolled,",
            "guard fitting,",
            "compact gallery at width 648.0 expected 10.0, got 0.0",
        ),
        (
            "compact_padding",
            "saved.size == contentSize || fits,",
            "saved.size == contentSize,",
            "compact gallery at width 375.0 expected 54.0, got 0.0",
        ),
        (
            "fresh_strip",
            "guard fitting || scrolled,",
            "guard scrolled,",
            "sidebar resize expected 0.0 at 40.0 points of travel, got 40.0",
        ),
        (
            "lost_inspector",
            "target.offset.y = held.y - prior.leading.y",
            "target.offset.y = prior.offset.y",
            "the returning list lost",
        ),
        (
            "fitting_inspector",
            "clamped || atExpected",
            "!(prior.top && prior.atBottom) && (clamped || atExpected)",
            "a fitting inspector lost the reader",
        ),
        (
            "staged_inspector",
            "guard let held = saved else",
            "guard let held = saved, entry.column != 3 else",
            "the narrower inspector lost its recovered travel",
        ),
        (
            "padded_inspector",
            "scrollInsets.inspectorReader = saved",
            "scrollInsets.inspectorReader = nil",
            "inspector padding lost the reader",
        ),
        (
            "changed_inspector",
            "scroll.contentSize.height == prior.size.height + growth",
            "growth.isFinite",
            "the returning list followed an append",
        ),
        (
            "inspector_frame",
            "let resized = reflow || prior.height != scroll.bounds.height",
            "let resized = reflow",
            "inspector height 564.0 expected 33.0",
        ),
        (
            "inspector_extent",
            "guard positions[id] == nil else { return }",
            "",
            "an append during resize restored the previous reader",
        ),
        (
            "return_drag",
            "moved(old.y",
            "!scroll.isDragging && moved(old.y",
            "returned to clamp during dragging",
        ),
        (
            "return_glide",
            "moved(old.y",
            "!scroll.isDecelerating && moved(old.y",
            "returned to clamp during decelerating",
        ),
        (
            "return_bounce",
            "moved(old.y, current.y, -inset.top, size.height + inset.bottom - port.height)",
            "true",
            "edge bounce replaced the saved row",
        ),
        (
            "return_tracking",
            "scroll.readerIsMoving,",
            "(inspector && scroll.isTracking) || scroll.readerIsMoving,",
            "returned to clamp during tracking",
        ),
        (
            "return_detached",
            "views[id] === scroll",
            "true",
            "a detached list replaced the saved row",
        ),
        (
            "swipe_window",
            "bounds.width >= contentSize.width && newValue.width",
            "bounds.width == contentSize.width && newValue.width",
            "compact gallery at width 382.0 expected 190.0, got 276.0",
        ),
        (
            "relative_strip",
            "before.x == after.x ? 0 : 1",
            "0",
            "compact gallery at width 375.0 expected 283.0, got 54.0",
        ),
        (
            "relative_inspector",
            "if axes != 0 { acceptScrollPosition",
            "if axes != 0 && scrollInsets.inspectorReader?.id != id { acceptScrollPosition",
            "relative command restored the old inspector row",
        ),
        (
            "relative_bounce",
            "let before = clamp(current)",
            "let before = current",
            "compact gallery at width 375.0 expected 54.0, got 283.0",
        ),
        (
            "relative_axes",
            "id: id, axes: axes)",
            "id: id, axes: 3)",
            "horizontal scrollBy lost the pending window position",
        ),
        (
            "swipe_drag",
            "if strip && moved(old.x",
            "if strip && !scroll.isDragging && moved(old.x",
            "compact gallery at width 375.0 expected 283.0, got 54.0",
        ),
        (
            "swipe_glide",
            "if strip && moved(old.x",
            "if strip && !scroll.isDecelerating && moved(old.x",
            "compact gallery at width 375.0 expected 283.0, got 54.0",
        ),
        (
            "swipe_bounce",
            "if strip && moved(old.x, current.x, -inset.left, size.width + inset.right - port.width)",
            "if strip",
            "compact gallery at width 375.0 expected 54.0, got 283.0",
        ),
        (
            "swipe_tracking",
            "scroll.readerIsMoving,",
            "(strip && scroll.isTracking) || scroll.readerIsMoving,",
            "compact gallery at width 375.0 expected 54.0, got 283.0",
        ),
        (
            "swipe_report",
            "if sides != stripInsets || contentInsetAdjustmentBehavior != .automatic",
            "if true",
            "compact gallery at width 375.0 expected 54.0, got 283.0",
        ),
        (
            "handoff_inspector",
            "&& route.flatMap({ entryByNode[$0] })?.column == 3",
            "",
            "owner change lost the sheet position",
        ),
        (
            "local_inspector",
            "positions[id] ?? (attached ? .init(scroll) : nil)",
            "positions[id]",
            "local clearance 34.0 expected 20.0",
        ),
        (
            "native_inspector",
            "clamped || atExpected",
            "clamped || (atExpected && scroll.contentInsetAdjustmentBehavior != .always)",
            "native clearance 34.0 left",
        ),
        (
            "early_clearance",
            "let atExpected = abs(distance",
            "let atExpected = !resized && abs(distance",
            "clearance before resize expected 69.0, got 0.0",
        ),
        (
            "interior_inspector",
            "target.bottom = !resized && held.followsEnd",
            "target.bottom = !resized",
            "local clearance 34.0 expected 7.0",
        ),
        (
            "pixel_bar",
            "lost > scroll.halfPixel",
            "lost > 0.5",
            "the returning bar lost a pixel",
        ),
        (
            "pixel_top",
            "-inset.top + tolerance",
            "-inset.top + 0.5",
            "the returning bar lost a pixel",
        ),
        (
            "pixel_bottom",
            "inset.bottom - height - tolerance",
            "inset.bottom - height - 0.5",
            "inspector height 489.0 expected 32.",
        ),
        (
            "pixel_interior",
            "abs(distance - reader.expected) < tolerance",
            "abs(distance - reader.expected) <= (resized ? tolerance : 0.5)",
            "lost a one-pixel move to 6.",
        ),
        (
            "pixel_end",
            "reader.expected + tolerance",
            "reader.expected + 0.5",
            "lost a one-pixel move to 20.0",
        ),
        (
            "pixel_clamp",
            "y > limit + tolerance",
            "y > limit + 0.5",
            "inspector height 489.0 expected 33.",
        ),
        (
            "pixel_fitting",
            "limit > tolerance || (saved?.followsEnd",
            "limit > 0.5 || (saved?.followsEnd",
            "local clearance 34.0 expected 34.",
        ),
        (
            "end_inspector",
            "limit > tolerance || (saved?.followsEnd ?? prior.bottom)",
            "limit > tolerance",
            "local clearance 180.0 expected 166.0",
        ),
        (
            "moved_inspector",
            "prior.atBottom && distance <= reader.expected + tolerance",
            "prior.atBottom",
            "the sheet overrode a move to the new end",
        ),
        (
            "repeat_inspector",
            "!sameLayoutLength(restored.x, current.x) || !sameLayoutLength(restored.y, current.y)",
            "position.bottom || restored != current",
            "repeated clearance rewrote the origin",
        ),
        (
            "extra_native",
            "if reported == Float(paid) { return 0 }",
            "if reported == Float(paid) { return paid == 0 ? 0 : CGFloat(reported.ulp) }",
            "withdrawal discarded another writer's contribution",
        ),
        (
            "past_inspector_end",
            "guard let held = saved else",
            "guard let held = saved, resized || !prior.bottom || !held.followsEnd else",
            "native clearance 15.0 left 20.0 from 108.0, expected 1.0",
        ),
        (
            "short_inspector",
            "guard let held = saved else",
            "guard let held = saved, resized else",
            "an inset did not recover travel from a fitting list",
        ),
    ]
    .map(|(name, old, new, expected)| (compile(name, old, new), expected, false))
}

pub fn animated_scroll_seeds(
    compile: &dyn Fn(&str, &str, &str) -> PathBuf,
) -> [(PathBuf, &'static str, bool); 3] {
    [
        (
            "animated_row",
            "scroll.readerIsMoving,",
            "scroll.isDragging || scroll.isDecelerating || (strip && scroll.readerIsMoving),",
            "smooth reveal restored the old inspector row",
        ),
        (
            "animated_card",
            "scroll.readerIsMoving,",
            "scroll.isDragging || scroll.isDecelerating || (inspector && scroll.readerIsMoving),",
            "compact gallery at width 375.0 expected 283.0, got 190.0",
        ),
        (
            "animated_resize",
            "!isTracking && !readerIsMoving",
            "!isTracking && !isDragging && !isDecelerating",
            "compact gallery at width 375.0 expected 111.0, got 190.0",
        ),
    ]
    .map(|(name, old, new, expected)| (compile(name, old, new), expected, false))
}

/// Compile each W1 seeded mutation of `FoldHost.swift` and `ContentOwners.swift`.
pub fn compile_seeds(
    tmp: &Path,
    fold_src: &str,
    fold_path: &Path,
    owners: &str,
    owner_path: &Path,
    compile: &dyn Fn(&Path, &Path),
) -> Vec<(PathBuf, &'static str, bool)> {
    let mut seeds = Vec::new();
    for (name, old, new, expected, ios_27_1_only) in [
        (
            "s1_fold_host_all_readable",
            "families == 0 || families & 4 != 0",
            "true",
            "margin-only reader sampled unrelated regions",
            false,
        ),
        (
            "s1_fold_host_seed_regions",
            "out.present = true",
            "out.present = false",
            "ExactLayoutRegions.present = true",
            false,
        ),
        (
            "s1_fold_host_seed_horiz",
            "ySplit = (relY, relY + f.height)",
            "ySplit = nil",
            "tabletop",
            false,
        ),
        (
            "s1_fold_host_seed_anim",
            "animations: layout)",
            "animations: {})\n  layout()",
            "the button laid out outside",
            true,
        ),
        (
            "s1_fold_host_seed_size_guard",
            "guard abs(previous.width - sample.width) < 1 && abs(previous.height - sample.height) < 1 else {",
            "if false {",
            "orientation change animated",
            false,
        ),
        (
            "s1_fold_host_seed_paint_spring",
            "layer.add(animation, forKey: key)",
            "_ = animation",
            "FoldHost.applyLayout missed paint layer springs",
            true,
        ),
        (
            "s1_fold_host_seed_settle_displayed",
            "displayed = (sample.fold, sample.width, sample.height)",
            "_ = sample",
            "settleDisplayed left a stale fold transition armed",
            false,
        ),
        (
            "s1_fold_host_seed_clear_unchanged_pos",
            "    removeVerified(live, from: layer)\n    return ([:], from)",
            "    return ([:], from)",
            "FoldHost.applyLayout did not clear unchanged position spring",
            true,
        ),
        (
            "s1_fold_host_seed_instant_frame",
            "return object.superview !== target || replaced.contains(id)",
            "return false",
            "instantFrame gating failed",
            true,
        ),
        (
            "s1_fold_host_seed_visible_ancestor",
            r"sequence(first: view, next: \.superview)",
            "[view]",
            "hidden ancestor wrapper ran a fold spring",
            true,
        ),
        (
            "s1_fold_host_seed_reconcile",
            "      reconcileActiveTargets()",
            "",
            "unanimated horizontal edit did not cancel superseded horizontal fold spring",
            true,
        ),
        (
            "s1_fold_host_seed_paint_tree_sublayers",
            "cancelTrackedLayer(sub, verticalOnly: verticalOnly)",
            "_ = sub",
            "cancelPaintTree left border sublayer spring running",
            true,
        ),
        (
            "s1_fold_host_seed_vertical_only_keeps_x",
            "keyPath: \"position.x\", current: layer.position.x, from: startX,",
            "keyPath: \"position.x\", current: layer.position.x, from: layer.position.x,",
            "verticalOnly height handoff dropped horizontal fold springs",
            true,
        ),
        (
            "s1_fold_host_seed_vertical_drag_claim",
            "verticalDragHolds[key] = VerticalDragHold(view: view, node: node)",
            "_ = (key, view, node)",
            "mid-hold fold animated vertical geometry during active vertical drag",
            true,
        ),
        (
            "s1_fold_host_seed_keep_horizontal_on_repeat",
            "equal(current, savedTarget)",
            "false",
            "repeated verticalOnly cancel restarted horizontal fold springs",
            true,
        ),
        (
            "s1_fold_host_seed_superseded_width_split",
            "let startW = hasSize ? fromSize.width : layer.bounds.size.width",
            "let startW = fromSize.width",
            "vertical handoff restarted a superseded width spring",
            true,
        ),
        (
            "s1_fold_host_seed_parent_child_isolation",
            "where activeTargets[ObjectIdentifier(sub)]?.paintRoot == rootKey {",
            "{",
            "parent policy cancellation removed independent child fold spring",
            true,
        ),
        (
            "s1_fold_host_seed_foreign_paint_key",
            "if let existing = layer.animation(forKey: key), owned[key] !== existing {",
            "if false, let existing = layer.animation(forKey: key), owned[key] !== existing {",
            "schedulePaint overwrote or removed foreign animation reusing a fold key",
            true,
        ),
        (
            "s1_fold_host_seed_tx_delegate_filter",
            "let del = a.delegate, (del as AnyObject) === txDelegate",
            "let _ = txDelegate as Any?",
            "verticalOnly cancel removed synchronous position-preview animation",
            true,
        ),
        (
            "s1_fold_host_seed_keep_horizontal_on_second_fold",
            "        activeTargets[id] = Self.scheduleHorizontalOnly(\n          layer, fromPosition: before.position, fromSize: before.size,\n          existing: existing, paintRoot: paintRoot, duration: duration)",
            "        if let existing { Self.removeVerified(existing.posAnims, from: layer) }\n        activeTargets[id] = Self.scheduleHorizontalOnly(\n          layer, fromPosition: before.position, fromSize: before.size,\n          existing: nil, paintRoot: paintRoot, duration: duration)",
            "pre-commit second Y-only fold dropped or restarted horizontal springs while held",
            true,
        ),
        (
            "s1_fold_host_seed_height_policy_retarget",
            "heightPolicy(node) || isVerticallyHeld(node: node, view: viewForNode(node))",
            "isVerticallyHeld(node: node, view: viewForNode(node))",
            "pre-commit height-policy Y-only fold restarted horizontal springs",
            true,
        ),
        (
            "window_regions",
            "FoldHost.sampleRegions(of: content)",
            "FoldHost.sampleRegions(of: host)",
            "wrong controller regions",
            false,
        ),
    ] {
        let src = fold_src.replacen(old, new, 1);
        assert_ne!(src, fold_src, "missing W1 anchor {old:?}");
        let path = tmp.join(format!("{name}.swift"));
        let out = tmp.join(name);
        fs::write(&path, src).unwrap();
        compile(&path, &out);
        seeds.push((out, expected, ios_27_1_only));
    }
    for (name, old, new, expected) in [
        (
            "resize_without_rotation",
            "host.rotatingFrom != nil && ",
            "",
            "nonrotating resize forced an owner report",
        ),
        (
            "early_page",
            "host.viewportUpdatePending,",
            "false,",
            "page ran ahead of a pending display resize",
        ),
        (
            "old_columns",
            "host.layoutEntries(containersOnly: true)",
            "",
            "detail used its old column at transition completion",
        ),
        (
            "late_owner",
            "OwnerReport.forContent(content).deliver(content)",
            "host.scheduleOwnerReport(content)",
            "rotation waited for the next turn",
        ),
        (
            "late_sheet_resize",
            "sheet.detents.count > 1",
            "sheet.detents.count > 2",
            "sheet resize waited for the next turn",
        ),
        (
            "early_sheet_insets",
            "old != content.bounds.size",
            "old == content.bounds.size",
            "sheet reported insets against the old bounds",
        ),
        (
            "late_sheet_ack",
            " || host.modals.resizingSheet",
            "",
            "sheet acknowledgement waited for the run loop",
        ),
        (
            "window_depth",
            "content.bounds.intersection(content.convert(rect, from: host)).height",
            "content.convert(content.bounds, to: host).intersection(rect).height",
            "keyboard depth outside sheet coordinates",
        ),
    ] {
        let src = owners.replace(old, new);
        assert_ne!(src, owners, "missing W1 anchor {old:?}");
        fs::write(owner_path, src).unwrap();
        let out = tmp.join(name);
        compile(fold_path, &out);
        seeds.push((out, expected, false));
    }
    seeds
}

/// Compile the production `ApplierApply.swift` + `FoldHost.swift` mount/reversal probe and its
/// paired W1 seeds forcing `instantFrame = false` and bypassing `applyFoldLayout`.
pub fn compile_applier_probe(
    tmp: &Path,
    root: &Path,
    sdk: &str,
    triple: &str,
    fold_path: &Path,
) -> (PathBuf, Vec<(PathBuf, &'static str, bool)>) {
    let applier_src = fs::read_to_string(root.join("apple/swift/ApplierApply.swift")).unwrap();
    let applier_path = tmp.join("ApplierApply.swift");
    let no_test_ids = root.join("apple/swift/NoTestIdentifiers.swift");
    let probe_path = root.join("apple/tool/tests/navigation/FoldApplierProbe.swift");
    let links_path = tmp.join("FoldLinks.swift");
    fs::write(&applier_path, &applier_src).unwrap();
    let applier = include_str!("../../../swift/Applier.swift");
    let extents = &applier[applier.find("    func preGrowScrollExtents").unwrap()..];
    let (extents, _) = extents.split_once("\n  #endif\n}").unwrap();
    let hooks = exact_apple_tool::build::emit_fold_hooks(true);
    fs::write(
        &links_path,
        format!("{hooks}\nextension SessionView {{\n{extents}}}\n"),
    )
    .unwrap();

    let compile = |applier: &Path, probe: &Path, out: &Path| {
        let files = [applier, fold_path, &links_path, &no_test_ids, probe];
        let mut args = vec![
            "--sdk".to_owned(),
            "iphonesimulator".to_owned(),
            "swiftc".to_owned(),
            "-parse-as-library".to_owned(),
            "-sdk".to_owned(),
            sdk.to_owned(),
            "-target".to_owned(),
            triple.to_owned(),
            "-swift-version".to_owned(),
            "5".to_owned(),
            "-D".to_owned(),
            "SCROLL".to_owned(),
            "-D".to_owned(),
            "TYPOGRAPHY".to_owned(),
            "-Xcc".to_owned(),
            "-DNATIVE_HINTS".to_owned(),
            "-I".to_owned(),
            tmp.to_str().unwrap().to_owned(),
            "-I".to_owned(),
            root.join("apple/include").to_str().unwrap().to_owned(),
            "-import-objc-header".to_owned(),
            tmp.join("ProbeBridge.h").to_str().unwrap().to_owned(),
        ];
        let clock = probe_path.with_file_name("FoldClock.swift");
        args.push(clock.to_str().unwrap().to_owned());
        for file in files {
            args.push(file.to_str().unwrap().to_owned());
        }
        args.push(tmp.join("stubs.o").to_str().unwrap().to_owned());
        args.push("-o".to_owned());
        args.push(out.to_str().unwrap().to_owned());
        let res = std::process::Command::new("xcrun")
            .args(&args)
            .output()
            .expect("run swiftc");
        assert!(
            res.status.success(),
            "FoldApplierProbe swiftc failed:\n{}",
            String::from_utf8_lossy(&res.stderr)
        );
    };

    let base_bin = tmp.join("fold_applier_probe");
    compile(&applier_path, &probe_path, &base_bin);

    let mut seeds = Vec::new();
    for (name, old, new, expected) in [
        (
            "leaf_rows_only",
            "sameChildren, let view = views[n.node]",
            "oldKids.isEmpty, sameChildren, let view = views[n.node]",
            "translation reconfigured 514 container rows",
        ),
        (
            "ignore_child_order",
            "sameChildren, let view = views[n.node]",
            "oldKids.count == children.count, let view = views[n.node]",
            "child order, row and caption edits need updates",
        ),
        (
            "skip_group_name",
            "&& (oldKids.isEmpty || !accessCustom.contains(n.node))",
            "",
            "translated group kept a stale name",
        ),
        (
            "vertical_rows_only",
            "old.x != n.x || old.y != n.y",
            "old.x == n.x && old.y != n.y",
            "side change reconfigured 514 direct rows",
        ),
        (
            "reuse_narrow_label",
            "old.width == n.width, old.height == n.height,",
            "old.height == n.height,",
            "the narrower label needs a content update",
        ),
        (
            "snap_owner",
            "let animateFrames = inheritResize",
            "let animateFrames = false",
            "rotation snapped to final width",
        ),
        (
            "animate_ordinary_placement",
            "let animateFrames = inheritResize",
            "let animateFrames = true",
            "an ordinary placement inherited a rotation",
        ),
        (
            "fold_applier_seed_instant_frame",
            "let instantFrame = foldInstantFrame(self, id, object, target)",
            "let instantFrame = false",
            "fresh button animated from zero frame",
        ),
        (
            "fold_applier_seed_bypass_wrapper",
            "applyFoldLayout(self, enabled: prevAnim && !whole, frames: frames, replaced: replacedSet) {",
            "do {",
            "button never displayed intermediate presentation width during fold",
        ),
    ] {
        assert_eq!(
            applier_src.matches(old).count(),
            1,
            "missing ApplierApply W1 anchor {old:?}"
        );
        let seed_path = tmp.join(format!("{name}.swift"));
        fs::write(&seed_path, applier_src.replacen(old, new, 1)).unwrap();
        let out = tmp.join(name);
        compile(&seed_path, &probe_path, &out);
        seeds.push((out, expected, true));
    }
    // Also verify omitting the reversal apply or disabling its animation fails FoldApplierProbe.
    let probe_src = fs::read_to_string(&probe_path).unwrap();
    for (name, old, new, expected) in [
        (
            "explicit_strip_height",
            "width: 840, height: 0",
            "width: 840, height: 183.390625",
            "strip gained travel from pixel alignment",
        ),
        (
            "fold_applier_seed_skip_reverse",
            "sendFold(active: false)\n    _ = try! hostView.apply(r3)",
            "sendFold(active: false)",
            "button never displayed increasing intermediate width during reversal",
        ),
        (
            "fold_applier_seed_unanimated_reverse",
            "sendFold(active: false)\n    _ = try! hostView.apply(r3)",
            "sendFold(active: false)\n    UIView.performWithoutAnimation { _ = try! hostView.apply(r3) }",
            "button never displayed increasing intermediate width during reversal",
        ),
    ] {
        assert_eq!(
            probe_src.matches(old).count(),
            1,
            "missing FoldApplierProbe anchor {old:?}"
        );
        let seed_probe = tmp.join(format!("{name}.swift"));
        fs::write(&seed_probe, probe_src.replacen(old, new, 1)).unwrap();
        let out = tmp.join(name);
        compile(&applier_path, &seed_probe, &out);
        seeds.push((out, expected, true));
    }
    (base_bin, seeds)
}

/// Prepare `Scene.h`, `Bridge.h`, `ProbeBridge.h`, and `stubs.o` for fold simulator probes.
pub fn prepare_fold_bridge(dir: &Path, root: &Path, sdk: &str, triple: &str) -> PathBuf {
    let scene_h = dir.join("Scene.h");
    fs::write(&scene_h, exact_scene::NATIVE_C_HEADER).unwrap();
    let bridge_h = dir.join("Bridge.h");
    fs::write(&bridge_h, "#include \"Session.h\"\n").unwrap();

    // Stub C symbols referenced by Session.h / FoldHost.swift / Viewport.swift so the simulator
    // binary links cleanly against the real Session.h C ABI layout without needing the full app.
    let stubs_c = dir.join("stubs.c");
    fs::write(
        &stubs_c,
        concat!(
            r#"
#define NATIVE_HINTS 1
#include "Session.h"
#include <string.h>

static ExactViewportSample g_last_sample;
static int g_sample_calls = 0;
static int32_t g_sample_result = 1;
static int g_insets_calls = 0;
static ExactColumnRect g_cols[4];
static size_t g_col_count = 0;

int32_t exact_session_resize_with_insets(void *s, float w, float h, float font, ExactSafeAreaInsets insets) {
    (void)s; (void)w; (void)h; (void)font; (void)insets;
    g_insets_calls++;
    return 1;
}

int32_t exact_session_resize_placed(void *s, const ExactViewportSample *sample, float gap) {
    (void)s;
    if (!sample || gap < 0 || gap > sample->keyboard_height) return -1;
    g_last_sample = *sample;
    g_sample_calls++;
    return g_sample_result;
}

void probe_set_sample_result(int32_t r) { g_sample_result = r; }

"#,
            include_str!("OwnerProbe.c"),
            r#"
bool exact_session_viewport_cover(void *s) {
    (void)s;
    return g_cover;
}

size_t exact_session_column_rects(void *s, ExactColumnRect *out, size_t cap) {
    (void)s;
    size_t n = g_col_count < cap ? g_col_count : cap;
    for (size_t i = 0; i < n; i++) out[i] = g_cols[i];
    return n;
}

void probe_set_column_rects(const ExactColumnRect *cols, size_t count) {
    g_col_count = count < 4 ? count : 4;
    for (size_t i = 0; i < g_col_count; i++) g_cols[i] = cols[i];
}

int probe_sample_calls(void) { return g_sample_calls; }
int probe_insets_calls(void) { return g_insets_calls; }
ExactViewportSample probe_last_sample(void) { return g_last_sample; }
"#
        ),
    )
    .unwrap();
    let stubs_o = dir.join("stubs.o");
    let clang_out = std::process::Command::new("xcrun")
        .args([
            "--sdk",
            "iphonesimulator",
            "clang",
            "-c",
            "-target",
            triple,
            "-isysroot",
            sdk,
            "-I",
            dir.to_str().unwrap(),
            "-I",
            root.join("apple/include").to_str().unwrap(),
            stubs_c.to_str().unwrap(),
            "-o",
            stubs_o.to_str().unwrap(),
        ])
        .output()
        .expect("clang stubs.c");
    assert!(
        clang_out.status.success(),
        "clang stubs.c failed:\n{}",
        String::from_utf8_lossy(&clang_out.stderr)
    );

    let probe_h = dir.join("ProbeBridge.h");
    fs::write(&probe_h, include_str!("OwnerProbe.h")).unwrap();
    stubs_o
}

/// Compile the production `ApplierApply` + `FoldHost` + `Button` + `NativeAppearance` +
/// `TextStyle` + `ButtonSymbol` + `GlassHost` + `HatchHost` probe and its paired W1 seeds for
/// fold/resize stability of configured and plain hatched buttons.
pub fn compile_button_hatch_fold_probe(
    tmp: &Path,
    root: &Path,
    sdk: &str,
    triple: &str,
    fold_path: &Path,
) -> (PathBuf, Vec<(PathBuf, &'static str, bool)>) {
    let applier_src = fs::read_to_string(root.join("apple/swift/ApplierApply.swift")).unwrap();
    let applier_path = tmp.join("ButtonFoldApplierApply.swift");
    fs::write(&applier_path, &applier_src).unwrap();
    let no_test_ids = root.join("apple/swift/NoTestIdentifiers.swift");
    let button_src = fs::read_to_string(root.join("apple/swift/Button.swift")).unwrap();
    let button_path = tmp.join("Button.swift");
    fs::write(&button_path, &button_src).unwrap();
    let native_app_src =
        fs::read_to_string(root.join("apple/swift/NativeAppearance.swift")).unwrap();
    let native_app_path = tmp.join("NativeAppearance.swift");
    fs::write(&native_app_path, &native_app_src).unwrap();
    let text_style_path = root.join("apple/swift/TextStyle.swift");
    let button_symbol_src =
        fs::read_to_string(root.join("apple/image-pipeline/ButtonSymbol.swift")).unwrap();
    let button_symbol_path = tmp.join("ButtonSymbol.swift");
    fs::write(&button_symbol_path, &button_symbol_src).unwrap();
    let glass_src = fs::read_to_string(root.join("apple/glass/GlassHost.swift")).unwrap();
    let glass_path = tmp.join("GlassHost.swift");
    fs::write(&glass_path, &glass_src).unwrap();
    let button_config_path = root.join("apple/glass/ButtonConfiguration.swift");
    let hatch_host_path = root.join("apple/native-views/HatchHost.swift");
    let hatch_provider_path = root.join("apple/native-views/ExactHatchProvider.swift");
    let native_providers_path = root.join("apple/native-views/NativeProviders.swift");
    let app_modules_path = root.join("modules/apple-runtime/ExactAppModules.swift");
    let probe_path = root.join("apple/tool/tests/navigation/FoldButtonHatchProbe.swift");

    let hatch_stubs_c = tmp.join("hatch_fold_stubs.c");
    fs::write(
        &hatch_stubs_c,
        r#"#include <stddef.h>
#include <stdint.h>
extern const uint8_t *exact_fold_side_text(const void *raw, uint32_t table, uint64_t key, size_t *count);
const uint8_t *exact_snapshot_side_text(const void *raw, uint32_t table, uint64_t key, size_t *count) {
  return exact_fold_side_text(raw, table, key, count);
}
const void *exact_snapshot_row(const void *raw, uint32_t table, uint64_t key) {
  (void)raw; (void)table; (void)key;
  return NULL;
}
void exact_session_free(void *raw) { (void)raw; }
"#,
    )
    .unwrap();
    let hatch_stubs_o = tmp.join("hatch_fold_stubs.o");
    let cc = std::process::Command::new("xcrun")
        .args([
            "--sdk",
            "iphonesimulator",
            "clang",
            "-c",
            "-target",
            triple,
            "-isysroot",
            sdk,
            hatch_stubs_c.to_str().unwrap(),
            "-o",
            hatch_stubs_o.to_str().unwrap(),
        ])
        .output()
        .expect("clang hatch_fold_stubs.c");
    assert!(
        cc.status.success(),
        "clang hatch_fold_stubs.c failed:\n{}",
        String::from_utf8_lossy(&cc.stderr)
    );

    let links_path = tmp.join("FoldButtonHatchLinks.swift");
    let applier = include_str!("../../../swift/Applier.swift");
    let extents = &applier[applier.find("    func preGrowScrollExtents").unwrap()..];
    let (extents, _) = extents.split_once("\n  #endif\n}").unwrap();
    let fold_hooks = exact_apple_tool::build::emit_fold_hooks(true);
    let hatch_hooks = exact_apple_tool::build::native_views::HATCH_HOOKS;
    fs::write(
        &links_path,
        format!(
            "{fold_hooks}\n{hatch_hooks}\n\
             @MainActor @inline(__always) func materialFace(_ view: SessionView, _ id: UInt32) {{ view.syncMaterialFace(id) }}\n\
             extension SessionView {{\n{extents}}}\n"
        ),
    )
    .unwrap();

    let compile = |applier: &Path,
                   button: &Path,
                   native_app: &Path,
                   glass: &Path,
                   button_symbol: &Path,
                   out: &Path| {
        let mut args = vec![
            "--sdk".to_owned(),
            "iphonesimulator".to_owned(),
            "swiftc".to_owned(),
            "-parse-as-library".to_owned(),
            "-sdk".to_owned(),
            sdk.to_owned(),
            "-target".to_owned(),
            triple.to_owned(),
            "-swift-version".to_owned(),
            "5".to_owned(),
            "-D".to_owned(),
            "SCROLL".to_owned(),
            "-D".to_owned(),
            "BUTTON".to_owned(),
            "-D".to_owned(),
            "IMAGES".to_owned(),
            "-D".to_owned(),
            "TEXT_STYLES".to_owned(),
            "-D".to_owned(),
            "VISUAL_STYLE".to_owned(),
            "-Xcc".to_owned(),
            "-DNATIVE_HINTS".to_owned(),
            "-I".to_owned(),
            tmp.to_str().unwrap().to_owned(),
            "-I".to_owned(),
            root.join("apple/include").to_str().unwrap().to_owned(),
            "-import-objc-header".to_owned(),
            tmp.join("ProbeBridge.h").to_str().unwrap().to_owned(),
        ];
        let clock = probe_path.with_file_name("FoldClock.swift");
        for file in [
            clock.as_path(),
            applier,
            fold_path,
            links_path.as_path(),
            no_test_ids.as_path(),
            button,
            native_app,
            text_style_path.as_path(),
            button_symbol,
            glass,
            button_config_path.as_path(),
            app_modules_path.as_path(),
            native_providers_path.as_path(),
            hatch_provider_path.as_path(),
            hatch_host_path.as_path(),
            probe_path.as_path(),
        ] {
            args.push(file.to_str().unwrap().to_owned());
        }
        args.push(tmp.join("stubs.o").to_str().unwrap().to_owned());
        args.push(hatch_stubs_o.to_str().unwrap().to_owned());
        args.push("-o".to_owned());
        args.push(out.to_str().unwrap().to_owned());
        let res = std::process::Command::new("xcrun")
            .args(&args)
            .output()
            .expect("run swiftc");
        assert!(
            res.status.success(),
            "FoldButtonHatchProbe swiftc failed:\n{}",
            String::from_utf8_lossy(&res.stderr)
        );
    };

    let base_bin = tmp.join("fold_button_hatch_probe");
    compile(
        &applier_path,
        &button_path,
        &native_app_path,
        &glass_path,
        &button_symbol_path,
        &base_bin,
    );

    let mut seeds = Vec::new();
    for (name, old, new, expected) in [
        (
            "fold_button_idempotent",
            "if button.configuration != nil, button.faceSignature == signature { return }",
            "if false { return }",
            "unchanged fold re-ran hatch update",
        ),
        (
            "fold_button_hatch_invalidate",
            "    button.applySceneConfiguration(config)\n    invalidateHatchFace(self, id)",
            "    button.applySceneConfiguration(config)",
            "title change must re-layer hatch once",
        ),
    ] {
        assert_eq!(
            button_src.matches(old).count(),
            1,
            "missing Button W1 anchor {old:?}"
        );
        let seed_path = tmp.join(format!("{name}.swift"));
        fs::write(&seed_path, button_src.replacen(old, new, 1)).unwrap();
        let out = tmp.join(name);
        compile(
            &applier_path,
            &seed_path,
            &native_app_path,
            &glass_path,
            &button_symbol_path,
            &out,
        );
        seeds.push((out, expected, false));
    }

    for (name, old, new, expected) in [
        (
            "fold_button_symbol_idempotent",
            "if button.symbolKey == key, button.symbolImage != nil { return false }",
            "if false { return false }",
            "unchanged fold reloaded button symbols",
        ),
        (
            "fold_button_symbol_legibility",
            "traits.legibilityWeight",
            ".unspecified",
            "legibilityWeight change must reload button symbol",
        ),
        (
            "fold_button_symbol_direction",
            "traits.layoutDirection",
            ".unspecified",
            "layoutDirection change must reload button symbol",
        ),
    ] {
        assert_eq!(
            button_symbol_src.matches(old).count(),
            1,
            "missing ButtonSymbol W1 anchor {old:?}"
        );
        let seed_path = tmp.join(format!("{name}.swift"));
        fs::write(&seed_path, button_symbol_src.replacen(old, new, 1)).unwrap();
        let out = tmp.join(name);
        compile(
            &applier_path,
            &button_path,
            &native_app_path,
            &glass_path,
            &seed_path,
            &out,
        );
        seeds.push((out, expected, false));
    }

    let anim_old =
        "applyFoldLayout(self, enabled: prevAnim && !whole, frames: frames, replaced: replacedSet) {";
    assert_eq!(
        applier_src.matches(anim_old).count(),
        1,
        "missing ApplierApply fold layout anchor"
    );
    let anim_seed = tmp.join("fold_button_bypass_fold_layout.swift");
    fs::write(&anim_seed, applier_src.replacen(anim_old, "do {", 1)).unwrap();
    let anim_out = tmp.join("fold_button_bypass_fold_layout");
    compile(
        &anim_seed,
        &button_path,
        &native_app_path,
        &glass_path,
        &button_symbol_path,
        &anim_out,
    );
    seeds.push((
        anim_out,
        "stacked button never displayed intermediate presentation width during fold",
        true,
    ));

    (base_bin, seeds)
}
