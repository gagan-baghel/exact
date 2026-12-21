//! Plan-level capability selection for macOS Core products (`LLP 1252`, `LLP 1258.001`, `P9`).

use crate::MacosAppConfig;
use exact_apple_tool::selection::appkit::{
    node_has, plan_uses_form_controls, plan_uses_menu_placement, plan_uses_segments,
    plan_uses_window_links, uses_shared_editor, worker_font_weights,
};
use exact_apple_tool::{
    build::{scene_catalogue, CapturedInputs, CoreArchivePlan},
    selection,
};
use exact_core_plan::{presentation, BindingKey};
use exact_plan::{EventKind, Plan};
use exact_schema::{NodeType, PropId, StyleId};
use PropId::{AccessibilityChecked, AccessibilityPressed, AccessibilitySelected};

// The flags used to generate Swift links and the template's capability set
// come from one declaration. Destructure Core exhaustively so new archive
// inputs require a compatibility decision. Swift rows give the template default,
// any native hint requirement, the emitted name and an independent plan predicate.
// Choices that depend on other flags are resolved in select_with_modules.
macro_rules! selection_flags {
    (hint $value:expr) => { $value };
    (
        core { $($core:ident: $linked:literal $(= $core_test:expr)?,)* }
        swift($plan:ident, $config:ident) {
            $($flag:ident: $enabled:literal $([$hint:ident])? $(=> $name:literal)? $(= $test:expr)?,)*
        }
    ) => {
        /// Resolved single-archive build selection for a macOS Core product (`P11`).
        #[derive(Clone, Debug, Default)]
        pub struct SelectedPlan {
            pub archive_plan: CoreArchivePlan,
            release_links: Option<Result<String, String>>,
            pub(crate) account: Option<exact_apple_tool::build::account_origin::Account>,
            pub(crate) workspace_columns: Vec<String>,
            pub worker_font_weights: Vec<u32>,
            pub image_events: exact_apple_tool::build::ImageEvents,
            pub route_heights: Vec<(u32, String)>,
            pub reader_loads: Vec<usize>,
            pub reader_messages: Vec<usize>,
            pub reader_closes: Vec<usize>,
            pub launch: Vec<String>,
            pub(crate) world_selector: String,
            pub captured: Option<CapturedInputs>,
            $(pub $flag: bool,)*
            pub no_std: bool,
        }

        /// Full-capability selection for the cached dynamic-core `ExactDevHost.app` template.
        pub(crate) fn dynamic_dev_selection(minimum_os: &str) -> SelectedPlan {
            SelectedPlan {
                $($flag: $enabled,)*
                archive_plan: CoreArchivePlan {
                    $($core: $linked,)*
                    target: macos_target_triple().to_owned(),
                    deployment_target: Some(minimum_os.to_owned()),
                    catalogue: "rust-vectors-admission-images".to_owned(),
                    piece: "inputs".to_owned(),
                    mac_store: None,
                    data_actor: None,
                    mac_store_package: None,
                    mac_store_sources: Vec::new(),
                },
                image_events: exact_apple_tool::build::ImageEvents {
                    load: true,
                    error: true,
                },
                captured: Some(CapturedInputs {
                    clock: true,
                    shown: true,
                }),
                ..Default::default()
            }
        }

        impl SelectedPlan {
            fn for_plan($plan: &Plan, $config: &MacosAppConfig) -> Self {
                use EventKind::*;
                Self {
                    archive_plan: CoreArchivePlan {
                        $($($core: $core_test,)?)*
                        ..Default::default()
                    },
                    $($($flag: $test,)?)*
                    ..Self::default()
                }
            }

            fn needs_native_hints(&self) -> bool {
                false $($(|| selection_flags!($hint self.$flag))?)*
            }

            pub(crate) fn emit_swift_flags(&self, swift: &mut String) {
                use std::fmt::Write;
                $(
                    $(writeln!(swift, "let {}: Bool = {}", $name, self.$flag).unwrap();)?
                )*
            }

            pub(crate) fn capabilities(&self) -> std::collections::BTreeSet<&'static str> {
                let CoreArchivePlan {
                    target: _, deployment_target: _, catalogue: _, piece: _,
                    mac_store, mac_store_package, mac_store_sources, data_actor, $($core,)*
                } = &self.archive_plan;
                let mut flags = std::collections::BTreeSet::new();
                let mut add = |name, enabled: bool| flags.extend(enabled.then_some(name));
                $(add(stringify!($flag), self.$flag);)*
                $(add(concat!("core.", stringify!($core)), *$core);)*
                add("data_actor", data_actor.is_some());
                add("image_load", self.image_events.load);
                add("image_error", self.image_events.error);
                add("captured_clock", self.captured.is_some_and(|c| c.clock));
                add("captured_shown", self.captured.is_some_and(|c| c.shown));
                add("store", mac_store.is_some() || mac_store_package.is_some() || !mac_store_sources.is_empty());
                add("launch", !self.launch.is_empty());
                add("route_heights", !self.route_heights.is_empty());
                add("reader", !self.reader_loads.is_empty() || !self.reader_messages.is_empty() || !self.reader_closes.is_empty());
                flags
            }
        }
    };
}

selection_flags! {
    core {
        development: true,
        images: true,
        worlds: false,
        tier2: false,
        gestures: false,
        tier2_stress_lab: false,
        literal_colours: true = true,
        debug_info: false,
        appkit_host: true = true,
        mac_reader: false,
        mac_table: false,
        selection_events: true,
        mac_replacements: false,
        markdown_runs: true,
        geometry_observers: true,
        host_requires_std: true,
        paint_order: true,
        ibex_carrier: false,
        app_modules: false,
        app_module_views: false,
        worker_haptics: false,
        delivery_check: false,
        wakelock: false = exact_core_plan::wakelock_required(plan),
        orientationlock: false,
        audio: false,
        clipboard_writer: false = exact_core_plan::clipboard_writer_required(plan),
        bar_menus: false,
        arrangement: false,
        hatches: false,
        key_routes: false,
        file_picker: false,
        bound_path: true,
        date_picker: true = selection::date_picker(plan, false, false),
        select_control: true = exact_core_link::plan_uses_select(plan),
        switch_control: false,
        grouped_rows: false,
        wall_clock: true = selection::reads_wall_clock(plan),
        bundle_version: false = exact_core_plan::host_facts::reads_bundle_version(plan),
        button_metrics: false,
        sheet_return: false,
        root_settings: false = plan.root_settings_required(),
        shared_settings: false,
        timer_delays: true = plan.has_timer_delays(),
    }
    swift(plan, config) {
        worker_engine: false,
        typography: true => "macosHasTypography" = selection::typography(plan)
            || exact_core_link::plan_uses_font_typography(plan),
        custom_fonts: true = exact_core_link::plan_uses_custom_fonts(plan),
        font_families: true,
        native_hints: true,
        native_events: true,
        scene_admission: true [hint] => "macosHasSceneAdmission" = selection::native(plan, "Head")
            || selection::landmarks(plan)
            || selection::colour_scopes(plan)
            || exact_core_link::plan_uses_set_scheme(plan),
        caret_color: true,
        appearance: true = selection::appearance(plan),
        visual_effects: true [hint] => "macosHasVisualEffects" = selection::visual_effects(plan),
        snap: true [hint] => "macosHasSnap" = selection::snap(plan),
        scroll_indicators: true => "macosHasScrollIndicators" = selection::scroll_indicators(plan),
        scroll_policy: true [hint] = selection::native_property(plan, &exact_schema::safe_area::SCROLL_PROPERTIES),
        refresh: true = exact_core_link::plan_uses_refresh(plan),
        scroll_positions: true = selection::native_property(plan, &[PropId::ScrollLeft, PropId::ScrollTop]),
        scroll_geometry: true [hint] = selection::geometry_scroll(plan),
        scroll: true => "macosHasScroll" = selection::native(plan, "Scroll"),
        virtual_lists: true,
        pinned_headers: true,
        grouped_rows: true = presentation::has_grouped_rows(plan),
        viewport: true [hint],
        system_scheme: true = selection::reads_resource(plan, "exactViewport", &["prefersColorScheme"]),
        window_content_insets: true,
        screen_insets: true,
        native_chain: true = selection::native_chain(plan),
        opening_cover: false,
        window_page: true = plan.resources.iter()
            .any(|row| exact_core_plan::host_facts::reads_window(plan, row, None)),
        window_name: true = selection::reads_resource(plan, exact_plan::page::SOURCE, &["name"]),
        keep_running: true = config.window.keep_running,
        accessory: true = config.accessory,
        image_data: true,
        image_edges: true = selection::native_property(plan, &[PropId::SafeAreaExtend]),
        symbol_paint: true = has_style(plan, StyleId::SymbolRendering),
        field: true = selection::native(plan, "Field"),
        field_submit: true [hint],
        recipient_fields: true = node_has(plan, NodeType::TextInput, PropId::Multiple),
        markdown_editor: true [hint] = selection::markdown_editor(plan),
        textarea: true = selection::textarea(plan),
        growing_textarea: true [hint] = selection::growing_textarea(plan),
        form_controls: true = plan_uses_form_controls(plan),
        tab_strips: true = plan_uses_segments(plan, "tablist", "tab", AccessibilitySelected),
        radio_strips: true = plan_uses_segments(plan, "radiogroup", "radio", AccessibilityChecked),
        choice_states: true = selection::native_property(plan, &[
            AccessibilityChecked, AccessibilityPressed, AccessibilitySelected,
        ]),
        vectors: true = selection::native(plan, "Svg"),
        vector_metrics: true,
        transport: true = !plan.fetches.is_empty(),
        clock: true = selection::clock(plan),
        frame_timers: true = plan.timers.iter().any(|t| t.frame),
        heading: true => "macosHasHeading" = plan.bindings.iter().any(|b| {
            b.is_prop(PropId::AccessibilityRole)
                && b.direct_text(plan).is_none_or(|r| r == exact_scene::Role::Heading.name())
        }),
        test_identifiers: true => "macosHasTestIdentifiers" = selection::test_identifiers(plan),
        router: true => "macosHasRouter" = plan.router.is_some(),
        route_sheets: true,
        route_inspectors: false [hint] = !plan.route_inspectors.is_empty(),
        menus: true [hint],
        dock: true,
        status_items: true,
        tooltips: true [hint] = selection::native_property(plan, &[PropId::Title]),
        tab_indices: true [hint] = selection::native_property(plan, &[PropId::TabIndex]),
        return_presses: true [hint] = selection::native_property(plan, &[PropId::ReturnPresses]),
        retain_focus: true [hint] = selection::native_property(plan, &[PropId::RetainFocus]),
        dialogs: true => "macosHasDialogs",
        dialog_commands: true = exact_core_link::dialog_commands_required(plan),
        dialog_sheets: true,
        toggle_events: true => "macosHasToggleEvents" = handles(plan, &[Toggle]),
        shortcuts: true = selection::native_property(plan, &[PropId::AccessibilityKeyShortcuts]),
        opening_keys: false,
        ordered_keys: false,
        prepare_editor: false,
        select_text: true,
        field_selection: true,
        document_selection: true,
        range_frame: true = exact_core_plan::uses_range_frame(plan),
        replace_text: true,
        context_menus: true,
        multi_window: true => "macosHasMultiWindow" = exact_core_link::plan_uses_open_window(plan)
            || !plan.route_windows.is_empty()
            || plan_uses_window_links(plan),
        host_commands: true [hint],
        share: true = exact_core_plan::any_command(plan, |name, _| name == "share"),
        open_url: true = exact_core_plan::open_url_required(plan),
        reveal: true = exact_core_link::plan_uses_element_scroll(plan),
        window_commands: true = exact_core_link::plan_uses_window_commands(plan),
        page_zoom: true = uses_page_zoom(plan),
        nav_chrome: true [hint] => "macosHasNavChrome" = selection::navigation_chrome(plan),
        navigation_scroll: true,
        header_search: true,
        hrefs: true => "macosHasHrefs" = selection::hrefs(plan),
        drag_links: true = selection::drag_links(plan),
        local_drops: true = selection::local_drops(plan),
        spring_links: true = selection::native_property(plan, &[PropId::Springload]),
        material: true [hint] => "macosHasMaterial" = exact_core_link::plan_uses_material(plan)
            || exact_core_link::plan_uses_glass_button(plan),
        button_face: true [hint] = exact_core_link::plan_uses_button_face(plan),
        box_shadow: true [hint] = exact_core_link::plan_uses_box_shadow(plan),
        gradient: true = exact_core_link::plan_uses_gradient(plan),
        text_selection: true = exact_core_plan::uses_text_selection(plan),
        paragraph_links: true,
        inline_paragraphs: true,
        transform: true [hint],
        fades: true [hint] = exact_core_link::plan_uses_animations(plan),
        transitions: true,
        layout_transitions: true,
        hover: true = handles(plan, &[Hover]),
        pointer: true,
        wheel: true = handles(plan, &[Wheel]),
        history_swipe: true = handles(plan, &[Historyswipe]),
        mouse_press: true = plan.takes_mouse_record(),
        field_keys: true,
        editor_keys: true,
        key_capture: true = handles(plan, &[Keycapture]),
        focus_ring_override: true [hint] = config.store || exact_core_plan::uses_focus_ring_override(plan),
        video: true [hint] = exact_core_link::plan_uses_video(plan),
        video_controls: false,
        webview: false [hint] = crate::reader::selected(plan),
        prewarm_reader: false,
        native_views: false,
        worlds: false,
        origin: false => "macosUsesOrigin",
        workspace: true = config.workspace.is_some(),
        styled_measure: true,
        tier2: false = selection::needs_tier2_text(plan),
    }
}

impl SelectedPlan {
    pub(crate) fn core_links(&mut self, plan: &Plan, development: bool) -> Result<String, String> {
        if let Some(links) = self.release_links.take() {
            return links;
        }
        self.archive_plan.emit_links(
            plan,
            self.tier2,
            self.native_hints.then_some(self.scene_admission),
            development,
            &mut Vec::new(),
        )
    }

    pub(crate) fn mac_prefix(&self) -> &'static str {
        if self.worker_engine {
            "exact_worker_"
        } else {
            "exact_mac_"
        }
    }

    pub(crate) fn session_prefix(&self) -> &'static str {
        if self.worker_engine {
            "exact_worker_"
        } else {
            self.captured.map_or("exact_session_", |c| c.prefix())
        }
    }

    pub(crate) fn has_window_registry(&self) -> bool {
        self.nav_chrome || self.material || self.router || self.multi_window || self.workspace
    }

    pub(crate) fn has_menu_host(&self) -> bool {
        self.dialogs || self.menus || self.shortcuts || self.context_menus
    }

    pub(crate) fn collects_menu_rows(&self) -> bool {
        self.native_hints && (self.context_menus || (self.status_items && self.dialogs))
    }

    pub(crate) fn worker_needs_faces(&self) -> bool {
        self.font_families
            || self.worker_font_weights.is_empty()
            || self.worker_font_weights.iter().any(|w| w % 100 != 0)
    }

    pub fn segmented_controls(&self) -> bool {
        self.tab_strips || self.radio_strips
    }
}

/// Target triple for native Apple Silicon / Intel macOS builds.
pub fn macos_target_triple() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64-apple-darwin"
    } else {
        "aarch64-apple-darwin"
    }
}

/// Swift target triple for `xcrun --sdk macosx swiftc`.
pub fn swift_target_triple(minimum_os: &str) -> String {
    let arch = cfg!(target_arch = "x86_64")
        .then_some("x86_64")
        .unwrap_or("arm64");
    format!("{arch}-apple-macos{minimum_os}")
}

/// Select the single staticlib archive, scene catalogue, and Swift feature flags for `plan`.
pub fn select_for_plan(plan: &Plan, config: &MacosAppConfig, release: bool) -> SelectedPlan {
    use exact_apple_tool::build::native_views::local;
    select_with_modules(
        plan,
        config,
        release,
        local::has_views(plan),
        local::has_calls(plan),
    )
}

pub(crate) fn uses_page_zoom(plan: &Plan) -> bool {
    exact_core_plan::any_command(plan, |name, _| name == exact_core_plan::PAGE_ZOOM_COMMAND)
}

fn handles(plan: &Plan, events: &[EventKind]) -> bool {
    plan.handlers.iter().any(|h| events.contains(&h.event))
}

fn has_style(plan: &Plan, id: StyleId) -> bool {
    plan.bindings.iter().any(|b| b.is_style(id))
}

pub(crate) fn select_with_modules(
    plan: &Plan,
    config: &MacosAppConfig,
    release: bool,
    local_views: bool,
    app_modules: bool,
) -> SelectedPlan {
    let mut s = SelectedPlan::for_plan(plan, config);
    let images = selection::native(plan, "Image") || s.vectors;
    s.host_commands =
        exact_core_link::plan_uses_host_commands(plan) || s.reveal || s.share || s.open_url;
    let has_props = |props: &[PropId]| selection::native_property(plan, props);
    let has_prop = |prop| has_props(&[prop]);
    let context_popover = has_prop(PropId::ContextPopover);
    use exact_plan::EventKind::*;
    s.context_menus = context_popover || handles(plan, &[Contextmenu]);
    s.menus =
        s.shortcuts || has_props(&[PropId::MenuPlacement, PropId::MenuRemove, PropId::MenuKeys]);
    s.dialogs = selection::alerts(plan) || s.dialog_commands || s.toggle_events || context_popover;
    s.dialog_sheets = s.dialogs && selection::dialog_sheet(plan);
    (s.layout_transitions, s.transitions, s.transform) = selection::appkit::motion(plan);
    s.native_views = local_views || exact_core_link::plan_uses_native_views(plan);
    s.reader_loads = crate::reader::listeners(plan, exact_plan::EventKind::Load);
    s.video_controls = s.video && exact_core_link::plan_uses_video_controls(plan);
    (s.window_content_insets, s.screen_insets) = selection::appkit_window_insets(plan);
    s.viewport = s.page_zoom
        || s.system_scheme
        || s.window_content_insets
        || s.screen_insets
        || selection::appkit_viewport(plan);
    s.pointer = s.wheel
        || s.history_swipe
        || handles(plan, &[Pan, Pointerdown, Pointermove, Pointerup])
        || has_style(plan, StyleId::Cursor);
    s.field_keys = s.key_capture || handles(plan, &[Key, Focus, Blur, Focusin, Focusout]);
    let markdown_reader = selection::markdown_labels(plan);
    s.image_events = exact_apple_tool::build::ImageEvents::select(plan, images, false);
    let command = |wanted: &str| exact_core_plan::any_command(plan, |name, _| name == wanted);
    let listens = |kind: NodeType| {
        exact_core_plan::native_tables::listeners(plan, Selectionchange)
            .any(|(_, node)| node.node_type == kind as u8)
    };
    // The engine's submit site is part of the native input layer.
    s.field_submit = s.field && selection::field_submit(plan);
    s.replace_text = s.field && command("setRangeText");
    s.field_selection = s.field
        && (s.range_frame
            || command("setSelectionRange")
            || listens(NodeType::TextInput)
            || (s.replace_text && plan.takes_event_record(Input, 1)));
    s.document_selection = s.text_selection
        && (s.range_frame || command("removeAllRanges") || listens(NodeType::Text));
    let selection_input = s.field_selection || s.document_selection;
    let geometry_observers = handles(plan, &[Resize, Intersect]);
    let native_input =
        s.refresh || s.hover || s.pointer || s.mouse_press || s.field_keys || geometry_observers;
    let shown = selection_input
        || s.native_views
        || s.dialogs
        || s.form_controls
        || s.context_menus
        || native_input
        || s.hrefs;
    s.native_events = shown;
    s.native_hints = shown
        || s.needs_native_hints()
        || has_prop(PropId::NavigationHistory)
        || s.image_events.any()
        || selection::shared_native_hints(plan)
        || node_has(plan, NodeType::TextInput, PropId::Type);

    s.captured =
        CapturedInputs::for_plan(plan, s.clock || s.dialog_commands, s.scroll, false, shown);
    let piece = match s.captured {
        Some(c) if c.clock || s.scroll || native_input || s.dialog_commands => "inputs",
        Some(_) => "shown",
        None if s.transport => "transport",
        None => "session",
    };
    let catalogue = scene_catalogue(
        s.vectors,
        s.scene_admission,
        s.native_hints,
        s.typography,
        images,
    );
    let ibex_carrier = (!config.store || !config.store_sources.is_empty())
        && exact_core_plan::has_app_sources(plan);
    let bound_path = s.vectors
        && (0..plan.nodes.len() as u32).any(|i| exact_vector::lower::has_bound_path(plan, i));

    s.archive_plan = CoreArchivePlan {
        target: macos_target_triple().to_owned(),
        deployment_target: Some(config.minimum_os.clone()),
        development: !release,
        catalogue,
        piece: piece.to_owned(),
        images,
        tier2: s.tier2,
        debug_info: release,
        markdown_runs: markdown_reader,
        selection_events: selection_input,
        geometry_observers,
        host_requires_std: selection_input
            || s.webview
            || markdown_reader
            || s.markdown_editor
            || s.custom_fonts
            || s.multi_window
            || s.host_commands
            || s.test_identifiers,
        ibex_carrier,
        app_modules,
        app_module_views: local_views,
        bound_path,
        shared_settings: s.multi_window && plan.root_settings_required(),
        mac_store: config.store.then(|| "store.rs".into()),
        mac_store_sources: if config.store && config.store_sources.is_empty() {
            exact_core_plan::app_sources(plan)
        } else {
            config.store_sources.clone()
        },
        ..s.archive_plan
    };

    // Only a candidate for the minimal archive needs its engine links before
    // Swift selects the session constructor. Keep them for the archive build.
    if s.archive_plan.uses_no_std() {
        s.release_links = Some(s.core_links(plan, false));
    }
    s.no_std = s.archive_plan.uses_no_std();
    // Every selected entry must accept a WorkerSession. Companions with
    // direct engine access stay on the ordinary captured session.
    s.virtual_lists = s.scroll && exact_core_plan::lists::uses_window(plan);
    s.worker_engine = config.worker_engine
        && release
        && s.scroll
        && !s.no_std
        && (s.virtual_lists || config.workspace.is_some());
    let keys = exact_core_plan::native_tables::key_listeners(plan);
    let keyboard = s.key_capture || s.shortcuts || keys.any;
    s.editor_keys = s.field && s.key_capture || keys.editor;
    s.select_text = s.host_commands && command("selectText");
    let can_focus = s.select_text
        || s.replace_text
        || selection::autofocus(plan)
        || (s.host_commands
            && exact_core_plan::any_command(plan, |name, argc| name == "focus" && argc != 0));
    s.prepare_editor = keyboard && can_focus && s.field && uses_shared_editor(plan);
    // A handler can remove its editor or change the first eligible listener
    // without issuing a focus command.
    s.ordered_keys = s.worker_engine
        && keyboard
        && (can_focus
            || s.editor_keys
            || (s.shortcuts && (s.field || keys.any))
            || keys.multiple
            || (s.host_commands
                && exact_core_plan::any_command(plan, |name, _| {
                    matches!(name, "focus" | "blur" | "setRangeText")
                })));
    s.archive_plan.mac_replacements = s.worker_engine && s.replace_text;
    s.workspace_columns = config.workspace_columns(plan).unwrap_or_default();
    s.archive_plan.mac_table = !s.workspace_columns.is_empty();
    s.archive_plan.mac_reader = s.worker_engine && s.webview;

    s.worker_font_weights = worker_font_weights(plan);
    s.font_families = s.custom_fonts || markdown_reader || has_style(plan, StyleId::FontFamily);
    s.caret_color = s.field && has_style(plan, StyleId::CaretColor);
    s.pinned_headers = s.scroll && selection::pinned_headers(plan);
    s.opening_cover = s.worker_engine
        && s.viewport
        && exact_core_plan::native_tables::opening_viewport_cover(plan);
    s.image_data = images && exact_apple_tool::build::uses_image_data(plan);
    s.vector_metrics = s.vectors && exact_core_plan::native_tables::bound_vector_metrics(plan);
    s.route_sheets = s.router && selection::route_sheets(plan);
    if s.route_sheets {
        for (index, route) in plan.routes.iter().enumerate() {
            let first = plan
                .str(route.detents)
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .find(|word| !word.is_empty());
            if let Some(word) = first.filter(|word| exact_schema::detents::detent_word(word)) {
                s.route_heights.push((index as u32 + 1, word.to_owned()));
            }
        }
    }
    s.dock = s.menus && plan_uses_menu_placement(plan, "dock");
    s.status_items = s.menus && plan_uses_menu_placement(plan, "status");
    s.opening_keys = s.worker_engine && (keyboard || can_focus);
    s.navigation_scroll =
        s.nav_chrome && s.scroll && (s.viewport || has_prop(PropId::NavigationScroll));
    s.header_search = s.nav_chrome && s.field && selection::header_search(plan);
    s.paragraph_links = markdown_reader && presentation::uses_paragraph_links(plan);
    s.inline_paragraphs = markdown_reader || selection::inline_paragraphs(plan);
    s.prewarm_reader = s.webview && config.prewarm_reader;
    s.reader_messages = crate::reader::listeners(plan, exact_plan::EventKind::Message);
    s.reader_closes = crate::reader::listeners(plan, exact_plan::EventKind::Close);
    s.launch = config.launch.clone();
    s.world_selector = exact_apple_tool::build::world_surface_selector(plan, "world");
    s.styled_measure = !s.no_std;
    s
}
