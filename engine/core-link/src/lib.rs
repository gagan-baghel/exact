//! The build-time and dynamic side of the core: emit a plan's selected links at build
//! time, and admit and boot any plan with every link. The kernel's style parser is a
//! dependency of this crate only, so a generated product, which names only
//! `exact-core-plan` and its own links, compiles neither.
#![forbid(unsafe_code)]
use exact_core::layout_seam::Constraints;
use exact_core_plan::{
    binding_closed_values, grid_column_count, grid_guard_in_scope, grid_template_id,
    grid_templates, native_tables::NativeTables, paint, parse_scalar_open, style_operand,
    theme_fixed_literal, Admission, AdmissionHost, AdmissionSite, Declaration, Direction, GridLink,
    Links, Session, StyleColumn, StyleUnit, StyleValue, COMPONENTS, HIDDEN_TEXT, ROUTES, THEME,
};
use exact_plan::{Plan, Value};
use std::{collections::BTreeSet, fmt::Write};

mod android_url;
#[cfg(test)]
mod android_url_tests;
pub use android_url::android_open_url;
mod development;
mod fonts;
mod grid;
mod layout;
pub(crate) use exact_core_plan::literal_value;
use layout::driver;
pub use layout::layout_link;
mod native;
pub use native::{
    admit_ios, admit_ios_account, admit_ios_with_sites, android_presenter_refusals,
    app_clipboard_writer, check_android_commands, clipboard_writer, emit_appkit,
    emit_appkit_development, emit_apple_with_sites, emit_module_development, emit_native,
    emit_native_with_colours, emit_uikit, emit_uikit_development, enable_plan_updates,
    uikit_filter_repair, uikit_paint_repair, AndroidPresenterRefusal, UIKIT_FILTER_REPAIR,
    UIKIT_PAINT_REPAIR,
};
use native::{emit_for, NativeTarget};
mod post_stream;
pub use post_stream::PostStream;
mod predicates;
pub mod reader;
mod style;
pub use style::app_accent;
pub mod tier2;

pub use development::development;
pub use fonts::{
    plan_uses_android_typography, plan_uses_custom_fonts, plan_uses_font_typography,
    plan_uses_select, serialize_custom_font_stacks,
};
pub use predicates::{
    literal_gesture, plan_paints_accent, plan_uses_accent_color, plan_uses_android_transforms,
    plan_uses_border_patterns, plan_uses_button_face, plan_uses_color_scheme,
    plan_uses_colour_roles, plan_uses_dialogs, plan_uses_element_scroll, plan_uses_field_commands,
    plan_uses_glass_button, plan_uses_growing_textarea, plan_uses_host_commands, plan_uses_hrefs,
    plan_uses_image_events, plan_uses_images, plan_uses_material, plan_uses_native_tab_bar,
    plan_uses_native_views, plan_uses_open_window, plan_uses_paragraphs, plan_uses_refresh,
    plan_uses_scroll_edge, plan_uses_set_scheme, plan_uses_standalone_translate, plan_uses_vectors,
    plan_uses_video, plan_uses_video_controls, plan_uses_window_commands, refresh_sites,
    video_control_sites,
};
pub use style::paint_values::{
    animation_bindings, plan_uses_animations, plan_uses_box_shadow, plan_uses_foreground_blur,
    plan_uses_gradient, plan_uses_press_feedback, plan_uses_translate, press_feedback_bindings,
};

pub use tier2::{
    format_tier2_promotion_diagnostic, plan_needs_tier2_text, plan_tier2_text_promotions,
    Tier2Promotion,
};

const DISPLAY_CHOICES: u32 = exact_core_plan::DISPLAY_TOGGLE | exact_core_plan::OPTIONAL_DISPLAY;
const KEYWORDS: u32 = DISPLAY_CHOICES | exact_core_plan::POSITION_CHOICES;
const STYLE_CHOICES: u32 = exact_core_plan::GUARD_CALLS | KEYWORDS | exact_core_plan::STATEFUL;

/// Emit the native collection entries named by the admitted plan's census, the page loop
/// among them when the plan was read from a paged envelope.
pub fn emit_collection(plan: &exact_plan::collection::CollectionPlan) -> String {
    if exact_plan::collection::notebook_write_stamps(plan) {
        return String::from("exact_engine_origin::CollectionLinks::NOTEBOOK");
    }
    let declaration = plan.declaration();
    let mut links = String::from("exact_engine_origin::CollectionLinks::FLAT");
    if declaration.has_mapped_fields() {
        links.push_str(".with_mapped_fields()");
    }
    if declaration.is_in_served_order() {
        links.push_str(".with_served_order()");
    } else if declaration.has_composite_key() {
        links.push_str(".with_composite_window()");
    }
    if declaration.projected_order().is_some() {
        links.push_str(".with_projected_order()");
    }
    // Only a paged envelope's reader leaves paging in the plan.
    if plan.paging().is_some() {
        links.push_str(".with_paging()");
    }
    links
}
/// Shared Tier-2 promotion predicate re-exported from `exact-core-plan` (`LLP 1236.000` D1/D4).
pub use exact_core_plan::{
    dialog_commands_required, needs_tier2_text, tier2_carried_style, tier2_text_promotions,
};
/// The current engine's rule for a binding written as a literal: a field's value policy.
pub use exact_plan::is_literal;
/// Lower a sequence of interned `StyleValue::Math` IDs into `#![no_std]` `MathTable` buffers.
pub use style::math::build_table as build_math_table;
/// Look up an interned CSS math / environment dimension by its `StyleValue::Math` id.
pub use style::math::dimension as math_dimension;
/// Lower a single `Dimension` into `#![no_std]` `MathOp` instructions (`P11`).
pub use style::math::lower_dimension;
/// Dynamic `StyleValue::Math` evaluator (for parity tests against static `MathTable`).
pub use style::math::resolve as resolve_math;
/// The current engine's style parser for one declaration.
pub use style::parse as parse_style;

const DYNAMIC_STYLES: StyleUnit = StyleUnit {
    borders: Some(exact_core_plan::read_border),
    block: Some(exact_core_plan::unsupported_blocks::<true>),
    display_scope: Some(exact_core_plan::inputs_in_scope::<true>),
    grid: Some(grid::LINK),
    math: Some(style::math::attach),
    font_math: Some(style::math::resolve_font),
    typography: Some(exact_core_layout::with_typography),
    insets: Some(exact_core::layout_seam::enable_insets),
    named: Some(exact_core::style_ir::named::WITH_LENGTHS),
    metric: Some(style::metric),
    baked: Some(exact_core_plan::baked::prepare_with::<STYLE_CHOICES>),
    paint: Some(&BOUND_PAINT),
    parse: style::parse,
    line_height: Some(exact_core_plan::LineHeights::with_theme(style::parse)),
    bind: Some(exact_core_plan::bind_painted_style),
    offsets: Some(&exact_core_plan::OFFSET_BASES),
};

/// Every link, each answering at run time: the dynamic loader's. Its style parser is given
/// no metric column and refuses a value one decides; [`dynamic`] is these links for a
/// session in a column.
pub const DYNAMIC: Links = Links {
    decoder: exact_core_plan::Decoder::with_timer_delays(
        u32::MAX,
        exact_plan::code_pool::PAGING_AVAILABLE,
        true,
    )
    .with_refusals(),
    product: None,
    clipboard: Some(exact_core_plan::admit_clipboard::<true>),
    opcodes: exact_core_eval::supports,
    property_mask: exact_core_plan::PROPERTY_WORDS
        | exact_core_plan::LISTS
        | exact_core_plan::WINDOWS
        | exact_core_plan::SCROLL_ACTIONS
        | exact_core_plan::DELIVERED
        | exact_core_plan::UNREAD_ROWS
        | exact_core_plan::GUARD_CALLS
        | DISPLAY_CHOICES
        | exact_core_plan::NATIVE_BAR
        | exact_core_plan::TABS
        | exact_core_plan::PAINT_ORDER
        | exact_core_plan::VIEWPORT_MINIMA
        | HIDDEN_TEXT
        | exact_core_plan::TIMERS
        | exact_core_plan::CENTERED_CAPTION
        | exact_core_plan::IMAGES
        | exact_core_plan::DECODE_COMPONENTS
        | exact_core_plan::PAGINATED
        | COMPONENTS
        | exact_core_plan::ROOT_FONT
        | exact_core_plan::HOST_COMMANDS,
    style_column: None,
    uikit_row_inset: None,
    layout: Some(exact_core_layout::driver_all_without_inline),
    body: exact_core_plan::Bodies {
        admits: None,
        lower: exact_core_eval::lower,
    },
    run: Some(exact_core_eval::run),
    styles: Some(&DYNAMIC_STYLES),
    routes: Some(ROUTES),
    regions: Some(exact_core_plan::delivering(
        exact_core_plan::tab_regions_with::<{ IMAGE_ROWS | COMPONENTS | HIDDEN_TEXT }>()
            .with_descriptions(),
        |program, p, region, scope, kept| {
            exact_core_plan::delivered_tabs(program, p, region, scope, kept, |p, region| {
                Some(delivered(p).find(|fed| fed.0 == region)?.1)
            })
        },
    )),
    clips: Some(exact_core_plan::bound_clips::<true>()),
    data: Some(&development::DATA),
    fetches: Some(exact_core_fetch::listing(
        exact_core_fetch::with_pages(exact_core_fetch::REFUSAL_FIELDS),
        |p, row, ty, body, held| {
            exact_core_fetch::listed(p, row, ty, body, held, |p, resource| {
                delivered(p).any(|fed| fed.1 == resource)
            })
        },
    )),
    theme: Some(development::dynamic_theme(exact_core_plan::THEME)),
    columns: Some(&exact_core_plan::TAB_COLUMNS),
    native: Some(&NativeTables::DYNAMIC),
};

// A dynamic session can evaluate the full condition. Product admission must
// also prove that the selected filter reader can evaluate it.
const PRODUCT_STYLES: StyleUnit = StyleUnit {
    display_scope: Some(exact_core_plan::style_in_scope::<true, true>),
    ..DYNAMIC_STYLES
};

/// Dynamic links rejecting platform colour roles for literal-colour product admission
/// (`LLP 1252` D2.2).
const DYNAMIC_LITERAL_COLOURS: Links = Links {
    property_mask: DYNAMIC.property_mask | exact_core_plan::LITERAL_COLOURS,
    styles: Some(&StyleUnit {
        metric: Some(style::metric_literal_colours),
        parse: style::ios_literal,
        ..PRODUCT_STYLES
    }),
    ..DYNAMIC
};

const APPKIT_LITERAL_COLOURS: Links = Links {
    styles: Some(&StyleUnit {
        metric: Some(style::appkit_metric),
        parse: style::parse_literal_colours,
        ..DYNAMIC_STYLES
    }),
    ..DYNAMIC_LITERAL_COLOURS
};

/// The regions of a delivered list and their resources, found in the plan as it runs: the
/// links of a product name its plan's own.
fn delivered(p: &Plan) -> impl Iterator<Item = (u32, u32)> {
    exact_core_plan::delivered_regions(p).into_iter()
}

/// The paint unit of a session that can load any plan: its walk passes by every row of
/// the admission table with no unit.
const BOUND_PAINT: paint::PaintUnit = loader_paint::<BOUND_ROWS>();
const BOUND_ROWS: u32 =
    exact_core_plan::UNREAD_ROWS | exact_core_plan::GUARD_CALLS | exact_core_plan::ROOT_FONT;
const IMAGE_ROWS: u32 = BOUND_ROWS | exact_core_plan::IMAGES;

const fn loader_paint<const ROWS: u32>() -> paint::PaintUnit {
    paint::dynamic_bound_with::<ROWS>()
        .rotation_checks::<{ exact_core_plan::presentation::ROTATION_GUARDS }, true>()
        .with_scale_origin()
}

/// The columns a session may be given.
const METRIC_COLUMNS: [StyleColumn; 6] = [
    StyleColumn::Web,
    StyleColumn::Ios,
    StyleColumn::Mac,
    StyleColumn::Neutral,
    StyleColumn::Material,
    StyleColumn::Terminal,
];

/// The style parser of a session in the column `METRIC_COLUMNS[COLUMN]`: what that column
/// decides is read there, and the rest as the parser with no column reads it.
fn parse_in<const COLUMN: usize>(
    plan: &Plan,
    binding: &exact_plan::BindingsRow,
    value: &Value,
) -> Option<Declaration> {
    style::parse_in_column(plan, binding, value, METRIC_COLUMNS[COLUMN])
}

/// The dynamic loader's links for a session in `column`: every value a metric column
/// decides is read in that one, at boot and at each later mount, and nothing reads the
/// process's switch (`exact_kernel_style::style::metrics::set_column`).
pub const fn dynamic(column: StyleColumn) -> Links {
    dynamic_for::<BOUND_ROWS>(column)
}

/// Dynamic links for hosts whose scene catalogue admits image nodes even without
/// `--cfg exact_canvas_images` (such as Apple companion image archives).
pub const fn dynamic_images(column: StyleColumn) -> Links {
    dynamic_for::<IMAGE_ROWS>(column)
}

/// Android can answer account calls in an Auth Tab without opening a partition.
pub fn android_accounts(mut links: Links, plan: &Plan) -> Links {
    if plan.account_call().is_some() {
        links.data = Some(&const { development::DATA.with_public_account() });
    }
    links
}

const fn dynamic_for<const ROWS: u32>(column: StyleColumn) -> Links {
    const fn unit<const COLUMN: usize, const ROWS: u32>() -> StyleUnit {
        StyleUnit {
            parse: parse_in::<COLUMN>,
            line_height: Some(exact_core_plan::LineHeights::with_theme(parse_in::<COLUMN>)),
            paint: Some(&const { loader_paint::<ROWS>() }),
            ..DYNAMIC_STYLES
        }
    }
    let styles: &'static StyleUnit = match column {
        StyleColumn::Web => &const { unit::<0, ROWS>() },
        StyleColumn::Ios => &const { unit::<1, ROWS>() },
        StyleColumn::Mac => &const { unit::<2, ROWS>() },
        StyleColumn::Neutral => &const { unit::<3, ROWS>() },
        StyleColumn::Material => &const { unit::<4, ROWS>() },
        StyleColumn::Terminal => &const { unit::<5, ROWS>() },
    };
    Links {
        style_column: Some(column),
        styles: Some(styles),
        ..DYNAMIC
    }
}

const TERMINAL_STYLES: StyleUnit = StyleUnit {
    grid: Some(grid::TERMINAL_LINK),
    typography: Some(exact_core_layout::terminal::with_typography),
    parse: parse_in::<5>,
    line_height: Some(exact_core_plan::LineHeights::with_theme(parse_in::<5>)),
    ..DYNAMIC_STYLES
};

const TERMINAL_DATA: exact_core_plan::SourceLinks = exact_core_plan::DYNAMIC_SOURCES
    .with_viewport()
    .with_terminal_surface();

/// Dynamic links for a terminal session (LLP 1211 D2, D6): selects `StyleColumn::Terminal`,
/// the cell-quantized `driver_terminal` layout driver, and synchronous `exactSurface("terminal")`
/// projection. Kept separate from [`dynamic`] so mobile and web hosts link zero bytes of
/// terminal code (P9).
pub const fn terminal() -> Links {
    Links {
        layout: Some(exact_core_layout::driver_terminal),
        styles: Some(&TERMINAL_STYLES),
        data: Some(&TERMINAL_DATA),
        ..dynamic(StyleColumn::Terminal)
    }
}

/// The column a call that builds no session is in: the one the process shows, read once
/// as the call's input.
fn hostless() -> Links {
    dynamic(exact_kernel_style::style::metrics::column())
}

/// Inspect table rows and referenced bodies, without issuing work or booting.
pub fn admit(plan: &Plan) -> Result<Admission, String> {
    hostless().admit(plan)
}

/// Compile a complete admitted stateless plan to the core wire format. Root
/// constraints are supplied by the host in 1/64 px.
pub fn translate(plan: &Plan, space: Constraints) -> Result<Vec<u8>, String> {
    exact_core_plan::translate(plan, space, hostless())
}

/// Boot under a fresh host-issued session identity, in the column its caller states.
pub fn boot(
    plan: impl exact_core_plan::IntoPlan,
    session_id: u64,
    space: Constraints,
    column: StyleColumn,
) -> Result<Session, String> {
    boot_at(plan, session_id, space, "/", 0.0, column)
}

/// Boot with the location and monotonic clock supplied for this session. A session's
/// column is its caller's input, as an engine's is its host's: the style links and the
/// layout are given that one, and no session reads the process's switch.
pub fn boot_at(
    plan: impl exact_core_plan::IntoPlan,
    session_id: u64,
    space: Constraints,
    location: &str,
    now: f64,
    column: StyleColumn,
) -> Result<Session, String> {
    let index = exact_kernel_style::style::relative::column_index(column);
    let inputs = exact_core::layout_seam::SessionInputs::with_column(session_id, index)
        .ok_or("the column names no text style column")?;
    exact_core_plan::boot_selected(plan, inputs, space, location, now, dynamic(column))
}

/// Boot with explicit location, monotonic clock, style column, and optional host-owned facts.
pub fn boot_at_with_facts(
    plan: impl exact_core_plan::IntoPlan,
    session_id: u64,
    space: Constraints,
    location: &str,
    now: f64,
    column: StyleColumn,
    host_facts: Option<exact_core_plan::host_facts::HostFacts>,
) -> Result<Session, String> {
    let index = exact_kernel_style::style::relative::column_index(column);
    let inputs = exact_core::layout_seam::SessionInputs::with_column(session_id, index)
        .ok_or("the column names no text style column")?;
    let mut links = dynamic(column);
    links.property_mask |= exact_core_plan::CONTROLS;
    let admitted = exact_core_plan::Admitted::<true, { u32::MAX }>::new(plan, links)?;
    admitted.boot_with_facts(inputs, space, location, now, host_facts)
}

// The Android build uses the general emitters. Its compiled configuration
// selects the canvas tables. An explicit terminal or Apple target takes precedence.
fn emit_current(p: &Plan, images: bool, tier2: bool, development: bool) -> Result<String, String> {
    let canvas = (cfg!(exact_native)
        && AdmissionHost::CURRENT.presenter() == AdmissionHost::AndroidCanvas)
        .then_some(NativeTarget {
            host: AdmissionHost::CURRENT,
            scene_admission: None,
        });
    let images = images || exact_core_plan::IMAGE_NODES;
    emit_for(p, false, images, tier2, canvas, false, development).map(|(src, _)| src)
}

/// A Rust expression for the plan's runtime links. Matching the complete
/// wire body prevents a different plan's operand from selecting stale code.
pub fn emit(p: &Plan) -> Result<String, String> {
    emit_current(p, false, false, false)
}

/// Emit product-scoped runtime links for a host whose scene catalogue carries
/// image nodes and sources (`exact_canvas_images`), even when the build tool
/// itself is compiled without that cfg.
pub fn emit_images(p: &Plan) -> Result<String, String> {
    emit_current(p, true, false, false)
}

/// Emit product-scoped Tier-2 runtime links selecting `driver_*_tier2` for `p`'s exact
/// solver set (`LLP 1236.000` D1, `P9`, `P18`).
pub fn emit_tier2(p: &Plan) -> Result<String, String> {
    emit_current(p, false, true, false)
}

/// Emit product-scoped Tier-2 runtime links with image nodes enabled (`LLP 1236.000` D1).
pub fn emit_images_tier2(p: &Plan) -> Result<String, String> {
    emit_current(p, true, true, false)
}

/// Emit product-scoped terminal [`Links`] for `p` (LLP 1211): selects
/// `StyleColumn::Terminal`, `exact_core_layout::driver_terminal`, and only the
/// evaluators, styles, regions, clips, and sources `p` actually uses so shipped TUI
/// binaries omit `exact-core-link` and the runtime style parser (P9).
pub fn emit_terminal(p: &Plan) -> Result<String, String> {
    emit_for(p, true, false, false, None, false, false).map(|(src, _)| src)
}

/// Emit a self-contained Rust module defining `LINKS`, `DATA`, `EDITS`, `ROUTES`,
/// `SELECT`, `TerminalHost`, and `boot` for a product-linked terminal binary.
pub fn emit_terminal_module(p: &Plan) -> Result<String, String> {
    let (links, uses_data) = emit_for(p, true, false, false, None, false, false)?;
    let mut out = String::new();
    writeln!(
        out,
        "// Generated at build time by exact_core_link::emit_terminal_module.\n\
         #[allow(unused_imports)]\n\
         use exact_terminal::__links::{{\n\
             exact_core, exact_core_engine, exact_core_eval, exact_core_fetch,\n\
             exact_core_layout, exact_core_plan, exact_plan,\n\
         }};\n\n\
         pub const LINKS: exact_core_plan::Links = {links};\n\
         pub const DATA: bool = {uses_data};\n\
         pub const EDITS: bool = exact_core_engine::edits(&LINKS);\n\
         pub const ROUTES: bool = exact_core_engine::routes(&LINKS);\n\
         pub const SELECT: u32 = LINKS.selection();\n\n\
         pub type TerminalHost<C, H = ()> =\n\
             exact_terminal::Host<C, H, DATA, EDITS, ROUTES, SELECT>;\n\n\
         pub fn boot<C: exact_terminal::CallHandler, H: exact_terminal::HttpHandler>(\n\
             plan: exact_plan::Plan,\n\
             url: &str,\n\
             calls: C,\n\
             http: H,\n\
             mode: exact_terminal::Mode,\n\
             cols: usize,\n\
             rows: usize,\n\
         ) -> Result<TerminalHost<C, H>, String> {{\n\
             exact_terminal::Host::boot_product(plan, url, calls, http, mode, cols, rows, LINKS)\n\
         }}"
    )
    .unwrap();
    Ok(out)
}

fn selected(enabled: bool, link: &str) -> &str {
    if enabled {
        link
    } else {
        "None"
    }
}

fn emit_for_with_sites(
    p: &Plan,
    terminal_surface: bool,
    with_images: bool,
    tier2: bool,
    native_target: Option<NativeTarget>,
    literal_colours: bool,
    module_development: bool,
    sites: &mut Vec<AdmissionSite>,
) -> Result<(String, bool, u32), String> {
    let target = native_target.map_or(AdmissionHost::CURRENT, |t| t.host);
    let host = target.presenter();
    // Admission and product emission must ask the same metric reader.
    let (style_links, column) = match (terminal_surface, literal_colours, host) {
        (true, _, _) => (terminal(), StyleColumn::Terminal),
        // Computed choices use the parser directly. Give it the same column as the Android session.
        (_, false, AdmissionHost::AndroidCanvas) => (dynamic(StyleColumn::Web), StyleColumn::Web),
        (_, false, _) => (
            Links {
                styles: Some(&PRODUCT_STYLES),
                ..DYNAMIC
            },
            exact_kernel_style::style::metrics::column(),
        ),
        (_, true, AdmissionHost::AppKit) => (APPKIT_LITERAL_COLOURS, StyleColumn::Web),
        _ => (DYNAMIC_LITERAL_COLOURS, StyleColumn::Web),
    };
    let mut base_links = style_links.in_column(column);
    let public_account = host == AdmissionHost::AndroidCanvas && p.account_call().is_some();
    if public_account {
        base_links = android_accounts(base_links, p);
    }
    let (admission, providers) = native::admit_product(p, target, base_links, with_images, sites)?;
    let used = &admission.used;
    let has = |key: &str| used.contains_key(key);
    let android = host == AdmissionHost::AndroidCanvas;
    if android && has("command.openURL") && !exact_core_plan::ANDROID_URL_BRIDGE {
        return Err("Android openURL requires --cfg exact_android_open_url".into());
    }
    native::require_presenters(p, native_target)?;
    let session = exact_core_plan::needs_session(p, used, base_links.opcodes);
    let mut out = native::body_links(p, session, module_development)?;
    let (flex, grid) = exact_core_plan::solvers::<STYLE_CHOICES>(p);
    let sheet_headers =
        host == AdmissionHost::UIKit && exact_core_plan::native_tables::needs_sheet_headers(p);
    let flex = flex || sheet_headers;
    let buttons = p.nodes.iter().any(|n| exact_core_plan::button_box(p, &n));
    let (layout, layout_mask) = if terminal_surface {
        ("Some(exact_core_layout::driver_terminal)", 0)
    } else {
        driver(p, flex, grid, buttons, tier2)
    };
    let uses_data = exact_core_plan::uses_data(p, used);
    let routes = match (p.router.is_some(), uses_data) {
        (false, _) => "None",
        (true, true) => "Some(exact_core_plan::ROUTES)",
        (true, false) => "Some(exact_core_plan::RouteLinks::selected::<false>())",
    };
    let run = selected(session, "Some(exact_core_eval::run)");
    let (used_overflows, list_port) = exact_core_plan::bound_overflows(p);
    let clips = match (!used_overflows.is_empty(), list_port) {
        (true, true) => "Some(exact_core_plan::bound_clips::<true>())",
        (true, false) => "Some(exact_core_plan::bound_clips::<false>())",
        (false, _) => selected(
            p.nodes.iter().any(|n| exact_core_plan::needs_clips(p, &n)),
            "Some(exact_core_plan::CLIPS)",
        ),
    };
    // Kept rows serve a keyed region; a plan whose regions are all conditional links none.
    // A navigation tab's panel beside a carried property is made by the panel link.
    let columns = exact_core_plan::needs_columns(p);
    let panels = columns && exact_core_plan::tab_panels(p) > 0;
    let windows = exact_core_plan::lists::uses_window(p);
    // The rows of the admission table with no unit that the plan declares: the product
    // selects those, in its table and in each link that walks a node's style bindings.
    let unread = exact_core_plan::unread_rows(p);
    let choices = style_choices(p);
    let has_components = !p.component_defs.is_empty();
    let mut rows = unread | (choices & exact_core_plan::GUARD_CALLS);
    if exact_core_plan::visibility::selected(used) {
        rows |= HIDDEN_TEXT;
    }
    if with_images && has("node.Image") {
        rows |= exact_core_plan::IMAGES;
    }
    if has_components {
        rows |= COMPONENTS;
    }
    // The keyed regions that match at the places of a fetched list, and the resources they
    // read, are named here, in the decoder and the occurrences: a plan that has none selects
    // neither, and no product decides which it has.
    let delivered = exact_core_plan::delivered_regions(p);
    let resources: BTreeSet<_> = delivered.iter().map(|fed| fed.1.to_string()).collect();
    let delivers = !delivered.is_empty();
    let has_non_component_regions = p
        .regions
        .iter()
        .enumerate()
        .any(|(i, _)| !p.is_component_region(exact_plan::RegionsId(i as u32)));
    let regions = if !has_non_component_regions && !has_components {
        None
    } else if panels {
        Some(if windows {
            "tab_regions_with"
        } else {
            "tab_regions_without_windows"
        })
    } else if p.regions.iter().enumerate().any(|(i, r)| {
        !p.is_component_region(exact_plan::RegionsId(i as u32))
            && r.kind == exact_plan::RegionKind::Each
    }) {
        Some("keyed_regions_with")
    } else {
        Some("regions_with")
    };
    // The region links by their public names shape an arm with every such row.
    let descriptions = if regions.is_some() && exact_core_plan::needs_conditional_descriptions(p) {
        ".with_descriptions()"
    } else {
        ""
    };
    let regions = match regions {
        None => "None".to_owned(),
        Some(with) if delivers => {
            let occurrences = if panels { "tabs" } else { "rows" };
            let fed = (delivered.iter())
                .map(|(region, resource)| format!("{region} => Some({resource}), "))
                .collect::<String>();
            let own = (delivered.iter())
                .map(|(region, _)| {
                    let row = &p.regions[*region as usize];
                    let (subject, key) = (p.code_at(row.subject), p.code_at(row.key));
                    format!("({region}, &{subject:?}, &{key:?}), ")
                })
                .collect::<String>();
            format!(
                "Some(exact_core_plan::delivering(exact_core_plan::RegionLinks {{ interval: |p| exact_core_plan::delivered_interval(p, &[{own}]), ..exact_core_plan::{with}::<{rows}>(){descriptions} }}, |program, p, region, scope, kept| exact_core_plan::delivered_{occurrences}(program, p, region, scope, kept, |_, region| match region {{ {fed}_ => None }})))"
            )
        }
        Some(with) => format!("Some(exact_core_plan::{with}::<{rows}>(){descriptions})"),
    };
    let mut edges = BTreeSet::new();
    let (styles, rotation_calls) = style_entries(
        p,
        &used_overflows,
        &mut edges,
        unread,
        choices,
        exact_core_plan::needs_offset_bases(used),
        terminal_surface,
        style_links,
        host,
        sites,
    )
    .unwrap_or_else(|| ("None".into(), false));
    if host == AdmissionHost::UIKit && !sites.is_empty() {
        return Err(native::paint_refusal(p, sites));
    }
    let mut data = "None".to_owned();
    if uses_data {
        let local = p
            .package_extensions()
            .values()
            .any(|pkg| pkg.starts_with("local/"));
        let activity =
            has("send.startActivity") || has("send.updateActivity") || has("send.endActivity");
        let link = if local || public_account {
            "SOURCES"
        } else if !has("opcode.Send") {
            "READS"
        } else {
            let call_sends = has("send.sources") || activity;
            match (call_sends, has("send.scheduled")) {
                (true, true) => "SOURCES",
                (true, false) => "CALL_SENDS",
                (false, true) => "SCHEDULED_HTTP_SENDS",
                (false, false) => "HTTP_SENDS",
            }
        };
        let mut selectors = String::new();
        if public_account {
            selectors.push_str(".with_public_account()");
        }
        if p.resources.iter().any(|r| r.each.len != 0) {
            selectors.push_str(".with_members()");
        }
        if !p.resource_pages.is_empty() {
            selectors.push_str(".with_pages()");
        }
        if !p.mutation_failures.is_empty() {
            selectors.push_str(".with_failures()");
        }
        development::layout_readers(&mut selectors, &admission);
        if terminal_surface && has("resource.exactSurface") {
            selectors.push_str(".with_terminal_surface()");
        }
        if has("resource.exactTime")
            || has("resource.exactDelivery")
            || has("resource.exactActivities")
            || (!terminal_surface && has("resource.exactSurface"))
            || activity
        {
            selectors.push_str(".with_host_facts()");
        }
        if has("resource.exactPage") {
            selectors.push_str(".with_page()");
        }
        data = if !selectors.is_empty() {
            format!("Some(const {{ &exact_core_plan::{link}{selectors} }})")
        } else {
            format!("Some(exact_core_plan::{link})")
        };
    }
    let failures = exact_core_plan::needs_failure_records(used);
    let link = match failures {
        true if !p.refusals.is_empty() => "exact_core_fetch::REFUSAL_FIELDS",
        true => "exact_core_fetch::FAILURE_RECORDS",
        false => "exact_core_fetch::FETCHES",
    };
    let link = if p.resource_pages.iter().any(|page| {
        p.fetch_named(p.str(p.resources[page.resource.0 as usize].source))
            .is_some()
    }) {
        format!("exact_core_fetch::with_pages({link})")
    } else {
        link.into()
    };
    let fetches = match (p.fetches.is_empty(), delivers) {
        (true, _) => "None".to_owned(),
        (_, false) => format!("Some({link})"),
        (_, true) => {
            let asks = Vec::from_iter(resources).join(" | ");
            format!(
                "Some(exact_core_fetch::listing({link}, |p, row, ty, body, held| exact_core_fetch::listed(p, row, ty, body, held, |_, resource| matches!(resource, {asks}))))"
            )
        }
    };
    let theme = selected(!p.theme.is_empty(), "Some(exact_core_plan::THEME)");
    use exact_core_plan as plan;
    let (native_mask, property_words) = match native_target.and_then(|t| t.scene_admission) {
        Some(admission) => (
            plan::native_tables::selection_for_native(p, admission),
            plan::needs_property_words_for(p, true),
        ),
        None => (
            plan::native_tables::selection(p),
            plan::needs_property_words(p),
        ),
    };
    let selection = has("style.user_select");
    let paragraphs = selection && exact_core_plan::uses_selectable_paragraph(p);
    let groups = selection && exact_core_plan::uses_selection_group(p);
    let native = if native_mask == 0 && !paragraphs && !groups && !sheet_headers {
        "None".to_owned()
    } else {
        let mut tables =
            format!("exact_core_plan::native_tables::NativeTables::select::<{native_mask}>()");
        if paragraphs || groups {
            write!(tables, ".with_selection({paragraphs}, {groups})").unwrap();
        }
        if sheet_headers {
            tables.push_str(".with_sheet_headers()");
        }
        format!("Some(const {{ &{tables} }})")
    };
    let columns = match (columns, panels) {
        (_, true) => "Some(&exact_core_plan::TAB_COLUMNS)",
        (true, false) => "Some(&exact_core_plan::COLUMNS)",
        _ => "None",
    };
    let style_column = selected(
        terminal_surface,
        "Some(exact_core_plan::StyleColumn::Terminal)",
    );
    let edges: Vec<_> = edges.into_iter().collect();
    let clipboard = native::clipboard_admission_link(p);
    use exact_plan::EventKind::{Scroll, Scrolldragstart, Scrollend};
    let mut property_mask =
        layout_mask | (choices & KEYWORDS) | providers | rows | plan::native_bar(p) | plan::tabs(p);
    let mut select = |bit, needed| {
        if needed {
            property_mask |= bit;
        }
    };
    select(plan::GUARD_CALLS, rotation_calls);
    select(plan::PROPERTY_WORDS, property_words);
    select(plan::LISTS, has("node.List"));
    select(plan::CENTERED_CAPTION, has("layout.button-text-direction"));
    select(plan::WINDOWS, windows);
    select(
        plan::SCROLL_ACTIONS,
        p.handlers
            .iter()
            .any(|h| matches!(h.event, Scroll | Scrollend | Scrolldragstart)),
    );
    select(plan::DELIVERED, delivers);
    select(plan::PAINT_ORDER, plan::needs_paint_order(used));
    select(
        plan::VIEWPORT_MINIMA,
        has(plan::POSITIONED_VIEWPORT_GEOMETRY),
    );
    select(plan::TIMERS, !p.timers.is_empty());
    select(plan::PAGINATED, !p.resource_pages.is_empty());
    select(plan::DECODE_COMPONENTS, p.uses_components_format());
    let apple = matches!(host, AdmissionHost::UIKit | AdmissionHost::AppKit);
    select(
        plan::HOST_COMMANDS,
        plan_uses_host_commands(p)
            || (android || apple) && (plan_uses_element_scroll(p) || has("command.openURL"))
            || apple && has("command.share"),
    );
    select(plan::ROOT_FONT, plan::sets_root_font(used));
    let failures = !p.mutation_failures.is_empty();
    let mut decoder = if !p.has_timer_delays() {
        let name = if failures { "with_failures" } else { "new" };
        format!("{name}({property_mask}, PAGED_CODE)")
    } else {
        format!("with_timer_delays({property_mask}, PAGED_CODE, {failures})")
    };
    if !p.refusals.is_empty() {
        decoder.push_str(".with_refusals()");
    }
    writeln!(
        out,
        "    product: Some(&exact_core_plan::Product {{ flex: {flex}, grid: {grid}, buttons: {buttons}, bound_edges: &{edges:?} }}),\n    clipboard: {clipboard},\n    property_mask: {property_mask},\n    decoder: exact_core_plan::Decoder::{decoder},\n    style_column: {style_column},\n    uikit_row_inset: None,\n    run: {run},\n    layout: {layout},\n    routes: {routes},\n    regions: {regions},\n    clips: {clips},\n    styles: {styles},\n    data: {data},\n    fetches: {fetches},\n    theme: {theme},\n    columns: {columns},\n    native: {native},\n}}\n}}"
    )
    .unwrap();
    Ok((out, uses_data, property_mask))
}

fn style_choices(p: &Plan) -> u32 {
    exact_core_plan::guard_calls(p)
        | exact_core_plan::display_toggles(p)
        | exact_core_plan::optional_displays(p)
        | exact_core_plan::position_choices(p)
}

/// The styles reached by the plan's computed bindings, lowered before product link.
pub fn linked_styles(p: &Plan) -> Option<String> {
    style_entries(
        p,
        &exact_core_plan::bound_overflows(p).0,
        &mut BTreeSet::new(),
        exact_core_plan::unread_rows(p),
        style_choices(p),
        exact_core_plan::needs_offset_bases(&DYNAMIC.admit(p).ok()?.used),
        false,
        DYNAMIC,
        AdmissionHost::CURRENT,
        &mut Vec::new(),
    )
    .map(|(styles, _)| styles)
}

fn style_entries(
    p: &Plan,
    used_overflows: &[bool],
    painted_edges: &mut BTreeSet<u16>,
    unread: u32,
    choices: u32,
    offsets: bool,
    terminal_surface: bool,
    base_links: Links,
    host: AdmissionHost,
    paint_gaps: &mut Vec<AdmissionSite>,
) -> Option<(String, bool)> {
    use exact_kernel_style::StyleId;
    use paint::PaintField as F;
    let styles = base_links.styles?;
    let parse_fn = styles.parse;
    let metric = styles.metric?;
    let metric_cols: &[StyleColumn] = if terminal_surface {
        &[StyleColumn::Terminal]
    } else {
        &METRIC_COLUMNS
    };
    let mut arms = BTreeSet::new();
    let mut theme_inputs = false;
    let mut metric_inputs = false;
    let mut open_values = BTreeSet::new();
    let mut templates = BTreeSet::new();
    let mut insets = false;
    let mut font_math = false;
    let mut box_math = false;
    let mut math_sources = Vec::new();
    let mut math_roots: Vec<u16> = Vec::new();
    let mut math_ops: Vec<exact_core_layout::math::MathOp> = Vec::new();
    let mut metrics = BTreeSet::new();
    let mut styled = false;
    let mut borders = false;
    let (grid_choices, mut baked) = exact_core_plan::grid_style_links(p);
    let mut bound_block = false;
    let mut bound_display = false;
    let mut filter_calls = false;
    let mut table_choices = BTreeSet::new();
    let mut computed = grid_choices;
    let mut open_scalar = false;
    let mut open_srgb = false;
    let mut line_height = None;
    let mut open_edge = false;
    let mut paints = false;
    let mut bound_paint = false;
    let mut open_paint = false;
    let mut rotation = None;
    let mut photo = false;
    let mut scale_origin = false;
    let mut root_paint = false;
    // A declaration that can name a text style: the product links the styles' reader.
    let mut named = false;
    let mut lengths = false;
    let mut body = false;
    // A product whose plan has a guard that calls reads each binding's alternatives, and
    // bakes them, by the links that admit the call.
    let guarded = choices & exact_core_plan::GUARD_CALLS != 0;
    for (index, b) in p.bindings.iter().enumerate() {
        if exact_core_plan::bound_overflow(p, &b)
            && !used_overflows.get(index).copied().unwrap_or(false)
        {
            continue;
        }
        named |= exact_core_plan::names_text_style(p, &b, base_links);
        if b.kind != exact_plan::BindingKind::Style {
            photo |= b.id == exact_kernel_style::PropId::TransformDragFor as u16;
            styled |= b.id == exact_kernel_style::PropId::FontShorthand as u16;
            continue;
        }
        if b.id == StyleId::GridTemplateColumns as u16 {
            for (_, word) in exact_core_plan::grid_templates::<true>(p, &b) {
                let template = exact_kernel_style::style::GridTracks::parse(word)?;
                body |= template.reads_rem();
                let tracks = grid::recipe(&template)?;
                templates.insert(format!("{word:?} => Some(&{tracks:?}),"));
                arms.insert((false, format!("{} if b.written == {} && v.as_str() == Some({word:?}) => exact_core_plan::grid_template_id::<{grid_choices}>(p, b, {word:?}).map(|id| Set(GridColumns(id))),", b.id, b.written)));
            }
            styled = true;
            continue;
        }
        let id = StyleId::from_bit(u32::from(b.id))?;
        let operand = style_operand(id);
        let literal = exact_core_plan::literal_value(p, &b);
        if matches!(id, StyleId::LineHeight | StyleId::LetterSpacing) {
            body |= matches!(
                literal.as_ref().and_then(|v| parse_fn(p, &b, v)),
                Some(Declaration::Set(StyleValue::Rem(_)))
            );
        }
        let mut link_math = |source: style::math::Source, insets: &mut bool| {
            if operand.is_some_and(|prop| prop.font_math()) {
                font_math = true;
                *insets = true;
            } else {
                box_math = true;
            }
            if let Some(pos) = math_sources.iter().position(|s| *s == source) {
                return Some((pos + 1) as u32);
            }
            let start = math_ops.len();
            math_roots.push(source.lower(&mut math_ops)?);
            *insets |= style::math::reads_env(&math_ops[start..]);
            math_sources.push(source);
            Some(math_sources.len() as u32)
        };
        let mut render_decl = |d: Declaration| -> Option<String> {
            body |= matches!(d, Declaration::Set(StyleValue::Rem(_)));
            let expr = match d {
                Declaration::Set(StyleValue::Direction(d)) => format!("Set(Direction(Dir::{d:?}))"),
                Declaration::Set(StyleValue::FlexDirection(d)) => {
                    format!("Set(FlexDirection(exact_core::style_ir::FlexDirection::{d:?}))")
                }
                Declaration::Set(StyleValue::Align(a)) => {
                    format!("Set(Align(exact_core::style_ir::Align::{a:?}))")
                }
                Declaration::Set(StyleValue::Display(d)) => {
                    format!("Set(Display(exact_core::style_ir::Display::{d:?}))")
                }
                Declaration::Set(StyleValue::Calc(c)) => {
                    format!("Set(Calc(exact_core::style_ir::{c:?}))")
                }
                Declaration::Set(StyleValue::Inset(v)) => {
                    insets = true;
                    format!("Set(Inset(exact_core::style_ir::{v:?}))")
                }
                Declaration::Set(StyleValue::Math(orig_id)) => {
                    let local_id = link_math(style::math::Source::Dimension(orig_id, None), &mut insets)?;
                    format!("Set(Math({local_id}))")
                }
                Declaration::Set(v) => format!("Set({v:?})"),
                Declaration::Paint(op) => {
                    use paint::PaintValue as V;
                    let constructor = match (op.field, op.value) {
                        (field @ (F::Background | F::Border(_)), V::Role(role)) => {
                            format!("role(exact_core_plan::paint::PaintField::{field:?}, {role})")
                        }
                        (F::Background, V::Accent(c)) if host == AdmissionHost::UIKit => format!("accent_background({c:?})"),
                        (F::Border(i), V::Accent(c)) if host == AdmissionHost::UIKit => format!("accent_border({i}, {c:?})"),
                        (F::Background, V::Pair(c) | V::Accent(c)) => format!("background({c:?})"),
                        (F::Border(i), V::Pair(c) | V::Accent(c)) => format!("border({i}, {c:?})"),
                        (F::Border(i), V::Current) => format!("border_current({i})"),
                        (F::Fill, c @ (V::None | V::Current | V::Pair(_) | V::Role(_))) => {
                            format!("fill(exact_core_plan::paint::VectorColor::{c:?})")
                        }
                        (F::Stroke, c @ (V::None | V::Current | V::Pair(_) | V::Role(_))) => {
                            format!("stroke(exact_core_plan::paint::VectorColor::{c:?})")
                        }
                        (F::Tint, c @ (V::Current | V::Pair(_) | V::Role(_))) => {
                            format!("tint(exact_core_plan::paint::Tint::{c:?})")
                        }
                        (F::ZIndex, V::Index(z)) => format!("z_index({z:?})"),
                        (F::VectorMetric(i), V::Points(n)) => format!("vector_metric({i},{n})"),
                        (F::Opacity, V::Opacity(bits)) => format!("opacity({bits})"),
                        (F::SymbolRendering, V::Fit(i)) => format!("symbol_rendering({i})"),
                        (F::ObjectFit, V::Fit(i)) => format!("fit({i})"),
                        (F::Corner(i), V::Em(n)) => format!("em({i}, {n})"),
                        (F::Corner(i), V::Rem(n)) => {
                            root_paint = true;
                            format!("rem({i}, f32::from_bits({n}))?")
                        }
                        (F::Corner(i), V::Points(n)) => format!("points({i}, {n})"),
                        (F::Corner(i), V::Percent(n)) => format!("percent({i}, {n})"),
                        (F::Translate, V::Pair(p)) => format!("translate({p:?})"),
                        (F::TranslatePercent, V::Pair(p)) => format!("translate_percent({p:?})"),
                        (F::TranslateZ, V::Points(n)) => format!("translate_z({n})"),
                        (F::ForegroundBlur, V::Points(bits)) => format!("foreground_blur({bits})"),
                        (F::PressHaptic, V::Fit(n)) => format!("press_haptic({n})"),
                        (F::Scale, V::Points(n)) => format!("scale({n})"),
                        (F::Rotate, V::None) => "clear_rotation()".into(),
                        (F::Rotate, V::Rotation(axis, degrees)) => {
                            format!("rotation({axis:?}, {degrees})")
                        }
                        (F::Transition, V::Fit(i)) => format!("skip_transition({})", i != 0),
                        (F::Transition, V::Points(n)) => format!("layout_duration({n})"),
                        (F::TransformOrigin, V::Origin(pair, axes)) => {
                            format!("transform_origin({pair:?}, {axes})")
                        }
                        (F::ColorScheme, V::Fit(c)) => format!("color_scheme({c})"),
                        (F::AccentColor, V::None) => {
                            "accent_color(exact_core_plan::paint::ScopeColor::Auto)".into()
                        }
                        (F::AccentColor, V::Current) => {
                            "accent_color(exact_core_plan::paint::ScopeColor::Inherit)".into()
                        }
                        (F::AccentColor, V::Pair(p)) => {
                            format!("accent_color(exact_core_plan::paint::ScopeColor::Pair({p:?}))")
                        }
                        (F::CaretColor, V::None) => "caret_color(None)".into(),
                        (F::CaretColor, V::Pair(p)) => format!("caret_color(Some({p:?}))"),
                        (F::GlassTint, V::Pair(p)) => format!("glass_tint({p:?})"),
                        (F::ScrollEdgeEffect, V::Fit(c)) => format!("scroll_edge_effect({c})"),
                        (F::PressOpacity, V::Opacity(bits)) => format!("press_opacity({bits})"),
                        (F::PressOpacityTo, V::Opacity(bits)) => {
                            format!("press_opacity_to({bits})")
                        }
                        (F::PressScale, V::Points(n)) => format!("press_scale({n})"),
                        (F::PressBackgroundColor, V::Pair(p)) => {
                            format!("press_background_color({p:?})")
                        }
                        (F::ScrollEdgeHidden, V::Fit(c)) => format!("scroll_edge_hidden({c})"),
                        _ => unreachable!("a paint operand has its field's type"),
                    };
                    format!("Paint(exact_core_plan::paint::PaintOp::{constructor})")
                }
                Declaration::Clear => "Clear".into(),
                Declaration::Gradient(None) => "Gradient(None)".into(),
                Declaration::Gradient(Some(g)) => format!(
                    "Gradient(Some(exact_core_plan::paint::LinearFill {{axis: {:?}, corner: {}, ramps: [Box::new({:?}),Box::new({:?})]}}.into()))",
                    g.axis, g.corner, g.ramps[0],g.ramps[1]
                ),
                Declaration::Shadows(s) => format!(
                    "Shadows(exact_core_plan::paint::ShadowList::new(Box::new({:?})))",
                    s.layers()
                ),
                Declaration::Palette(p) => format!("Palette(vec!{p:?}.into())"),
                Declaration::Transition(list) => format!(
                    "{{ use exact_core_plan::presentation::{{CssList, TransitionTiming}}; Transition(CssList(std::borrow::Cow::Borrowed(&{:?}))) }}", list.0
                ),
                Declaration::EmptyShadow => "EmptyShadow".into(),
                Declaration::KeyframeAnims(a) if host == AdmissionHost::AndroidCanvas => {
                    format!("EmptyAnim({})", a.is_exit())
                }
                Declaration::KeyframeAnims(a) => style::paint_values::render_anim_list(&a),
                Declaration::EmptyAnim(is_exit) => format!("EmptyAnim({is_exit})"),
                Declaration::PlaceholderColour(pair) => format!("PlaceholderColour({pair:?})"),
                Declaration::Invalid(s) => format!("Invalid({s:?}.into())"),
            };
            Some(expr)
        };
        if exact_core_plan::unread_style(id)
            || exact_core_plan::implicit_control_size(&b)
            || exact_core_plan::visibility::declaration(&b)
        {
            continue;
        }
        styled = true;
        if id == StyleId::Rotate {
            *rotation.get_or_insert(false) |= literal.is_none();
        }
        scale_origin |= id == StyleId::TransformOrigin;
        let border_style = operand.is_some_and(|p| p.border_style_side().is_some());
        borders |= border_style;
        let field = paint::field(id.name());
        let paint = field.is_some() || id == StyleId::PlaceholderColor;
        // A literal a metric column decides has an answer for each column that gives it
        // one, and none from the column this process shows.
        if let Some(v) = literal.as_ref() {
            let mut decided = false;
            for &col in metric_cols {
                if let Some(decl) = metric(p, &b, v, col) {
                    named |= matches!(decl, Declaration::Set(v) if v.named_font().is_some());
                    lengths |= matches!(decl, Declaration::Set(StyleValue::LengthRamp(_)));
                    paints |= paint && matches!(decl, Declaration::Paint(_));
                    let expr = render_decl(decl)?;
                    let not = if b.written { "" } else { "!" };
                    for (alias, guard) in style::guards(p, &b, v, &mut metric_inputs)? {
                        metrics.insert((
                            alias,
                            format!(
                                "({}, {col:?}) if {not}b.written && {guard} => Some({expr}),",
                                b.id
                            ),
                        ));
                    }
                    decided = true;
                }
            }
            if decided {
                baked = true;
                continue;
            }
        }
        let mut arm = |v: &Value, d: Declaration| -> Option<()> {
            let expr = render_decl(d)?;
            for (alias, guard) in style::guards(p, &b, v, &mut theme_inputs)? {
                arms.insert((
                    alias,
                    format!(
                        "{} if b.written == {} && {guard} => Some({expr}),",
                        b.id, b.written
                    ),
                ));
            }
            Some(())
        };
        if let Some(declaration) = exact_core_plan::linked_declaration(p, &b, base_links) {
            let v = literal.as_ref()?;
            baked |= !matches!(declaration, Declaration::Clear)
                || !exact_core_plan::baked::scalar_clear(p, v.as_str());
            arm(v, declaration)?;
            continue;
        }
        if paint
            || matches!(
                id,
                StyleId::BoxShadow | StyleId::Animation | StyleId::ExitAnimation
            )
        {
            if let Some(v) = literal.as_ref() {
                let declaration = parse_fn(p, &b, v)?;
                paints |= paint
                    && !matches!(
                        declaration,
                        Declaration::EmptyShadow | Declaration::EmptyAnim(_)
                    );
                arm(v, declaration)?;
                continue;
            }
            if !paint {
                continue;
            }
        }
        if exact_core_plan::native_tables::rectangle_dimension(p, &b) {
            painted_edges.insert(b.id);
            open_edge = true;
        }
        let edge = border_style || operand.is_some_and(|p| p.border_width_side().is_some());
        let forms = exact_core_plan::guarded_forms::<STYLE_CHOICES>;
        let Some(forms) = forms(p, &b, parse_fn) else {
            if literal.is_none() {
                if native::supports_open_paint(host, id, field) {
                    paints = true;
                    bound_paint = true;
                    open_paint = true;
                    root_paint |= matches!(field, Some(F::Corner(_)));
                    open_srgb |= matches!(
                        field,
                        Some(F::Background | F::PressBackgroundColor | F::Border(_))
                    );
                    open_scalar = true;
                } else if paint {
                    paint_gaps.push(AdmissionSite::Binding(exact_plan::BindingsId(index as u32)));
                } else if operand.is_some_and(exact_core_plan::open_style_supported) {
                    computed = true;
                    open_scalar = true;
                    open_srgb |= id == StyleId::TextColor;
                    // Regional rows need the mounted table even without baked constants.
                    let binding = exact_plan::BindingsId(index as u32);
                    if id.codec() == exact_kernel_style::StyleCodec::Dimension
                        && !id.refuses_percent()
                        && exact_core_plan::may_return_unit(p, &b, "%")
                    {
                        table_choices.insert(binding);
                    }
                    if id == StyleId::LineHeight {
                        table_choices.insert(binding);
                        if let Some(v) = exact_core_plan::fixed_template(p, &b) {
                            arm(&v, parse_fn(p, &b, &v)?)?;
                            line_height.get_or_insert("Some(exact_core_plan::LineHeights::FIXED)");
                        } else {
                            body |= exact_core_plan::may_return_unit(p, &b, "rem");
                            line_height = Some(style::line_height_reader(p));
                        }
                        continue;
                    }
                    if let Some(v) = exact_core_plan::fixed_template(p, &b) {
                        if let Some(
                            d @ Declaration::Set(StyleValue::Math(_) | StyleValue::Inset(_)),
                        ) = parse_fn(p, &b, &v)
                        {
                            arm(&v, d)?;
                            continue;
                        }
                    }
                    style::open_padding(p, &b, parse_fn, &mut arm)?;
                    for term in style::open_lengths(p, &b, parse_fn)? {
                        let (prefix, suffix, subtract) = (term.prefix, term.suffix, term.subtract);
                        table_choices.insert(binding);
                        let root = u16::try_from(link_math(term.source, &mut insets)?).ok()?;
                        open_values.insert(format!(
                            "if b.id == {} && b.written == {} {{ if let Some(px) = exact_core_plan::math_px(v, {prefix:?}, {suffix:?}, {subtract}) {{ return Some(Set(MathPx({root}, px))); }} }}",
                            b.id, b.written
                        ));
                    }
                    if id == StyleId::LetterSpacing {
                        body |= exact_core_plan::may_return_unit(p, &b, "rem");
                    }
                    if edge {
                        painted_edges.insert(b.id);
                        open_edge = true;
                    }
                }
            }
            continue;
        };
        if id == StyleId::Display {
            let block = forms.iter().any(|(v, _)| v.as_str() == Some("block"));
            bound_block |= block;
            bound_display |= !block;
        }
        filter_calls |=
            id == StyleId::Filter && guarded && exact_core_plan::needs_guard_calls(p, &b);
        computed |= !paint;
        paints |= paint;
        bound_paint |= paint;
        if edge {
            painted_edges.insert(b.id);
        }
        for (v, d) in forms {
            if !baked
                && !p.regions.is_empty()
                && operand.is_some_and(|prop| exact_core_plan::baked::needs_table(prop, &v, &d))
            {
                table_choices.insert(exact_plan::BindingsId(index as u32));
            }
            arm(&v, d)?;
        }
    }
    if !styled {
        return None;
    }
    let borders = selected(borders, "Some(exact_core_plan::read_border)");
    let scalar = arms.is_empty() && metrics.is_empty() && !open_scalar;
    let named = match (named, lengths, body) {
        (true, true, _) => "named: Some(exact_core::style_ir::named::WITH_LENGTHS), ",
        (false, true, _) => "named: Some(exact_core::style_ir::named::LENGTHS_ONLY), ",
        (true, false, _) => "named: Some(exact_core_plan::NAMED_STYLES), ",
        (false, false, true) => "named: Some(exact_core::style_ir::named::BODY_READERS), ",
        _ if scalar => "",
        _ => "named: None, ",
    };
    let typography_fn = exact_core_plan::measures_typography(p).then_some(if terminal_surface {
        "exact_core_layout::terminal::with_typography"
    } else {
        "exact_core_layout::with_typography"
    });
    if scalar {
        let typo = typography_fn.map_or_else(String::new, |f| format!("typography: Some({f}), "));
        let entry = format!(
            "Some(&exact_core_plan::StyleUnit {{ borders: {borders}, {named}{typo}..exact_core_plan::SCALAR_STYLES }})"
        );
        return Some((entry, false));
    }
    let reader = |enabled, name: &str, flag: bool| {
        if enabled {
            format!("Some(exact_core_plan::{name}::<{flag}>)")
        } else {
            "None".into()
        }
    };
    let components = !p.component_defs.is_empty();
    let optional = choices & exact_core_plan::OPTIONAL_DISPLAY != 0;
    let display_scope = if filter_calls {
        format!("Some(exact_core_plan::style_in_scope::<{components}, {bound_display}>)")
    } else {
        reader(bound_display, "display_in_scope", components)
    };
    let block = reader(bound_block, "unsupported_blocks", optional);
    let line_height = line_height.unwrap_or("None");
    let mut out =
        format!("Some(&exact_core_plan::StyleUnit {{ block: {block}, display_scope: {display_scope}, borders: {borders}, line_height: {line_height}, {named}");
    // A unit whose every literal is a column's has no arm to read the value.
    let argument = |used, name| if used { name } else { "_" };
    let value = argument(open_scalar || !arms.is_empty(), "v");
    let plan = argument(open_scalar || theme_inputs || !templates.is_empty(), "p");
    write!(out, "parse: |{plan}, b, {value}| {{ #[allow(unused_imports)] use exact_core_plan::{{Declaration::*, StyleValue::*, Direction as Dir, paint::{{ShadowLayer, ShadowColour::*}}}}; match b.id {{\n").unwrap();
    for (_, arm) in arms {
        writeln!(out, "        {arm}").unwrap();
    }
    if open_scalar {
        let parse = format!("exact_core_plan::parse_scalar_open_with::<{open_srgb}>(p, b, v)");
        if open_values.is_empty() {
            write!(out, "        _ => {parse}, }} }}, bind: ").unwrap();
        } else {
            out.push_str("        _ => {\n");
            for arm in open_values {
                writeln!(out, "            {arm}").unwrap();
            }
            write!(out, "            {parse} }} }} }}, bind: ").unwrap();
        }
    } else {
        out.push_str("        _ => None, } }, bind: ");
    }
    let bind = match (open_scalar, guarded) {
        (true, _) => "bind_scalar_style",
        (_, true) => "bind_guarded_style",
        _ => "bind_style",
    };
    let selected_keywords = choices & KEYWORDS != 0;
    if painted_edges.is_empty() && !selected_keywords {
        if computed {
            write!(out, "Some(exact_core_plan::{bind})").unwrap();
        } else {
            out.push_str("None");
        }
    } else {
        let fields: Vec<_> = painted_edges.iter().map(u16::to_string).collect();
        let fields = fields.join(" | ");
        let edge = match (open_edge, guarded) {
            (true, _) => "bind_painted_style",
            (_, true) => "bind_guarded_border",
            _ => "bind_border",
        };
        out.push_str("Some(|p,b,parse| match b.id { ");
        if !fields.is_empty() {
            write!(out, "{fields} => exact_core_plan::{edge}(p,b,parse), ").unwrap();
        }
        for (mask, id) in [
            (DISPLAY_CHOICES, StyleId::Display),
            (exact_core_plan::POSITION_CHOICES, StyleId::PositionType),
        ] {
            if choices & mask != 0 {
                write!(
                    out,
                    "{} => exact_core_plan::bind_selected_style::<{choices}>(p,b,parse), ",
                    id as u16
                )
                .unwrap();
            }
        }
        write!(out, "_ => exact_core_plan::{bind}(p,b,parse) }})").unwrap();
    }
    if metrics.is_empty() {
        out.push_str(", metric: None");
    } else {
        write!(out, ", metric: Some(|{}", argument(metric_inputs, "p")).unwrap();
        out.push_str(", b, v, column| { #[allow(unused_imports)] use exact_core_plan::{Declaration::*, StyleColumn::*, StyleValue::*, Direction as Dir}; match (b.id, column) {\n");
        for (_, arm) in metrics {
            writeln!(out, "        {arm}").unwrap();
        }
        out.push_str("        _ => None, } })");
    }
    if !baked && !exact_core_plan::baked::mounts_any(p, &table_choices) {
        out.push_str(", baked: None");
    } else if selected_keywords {
        write!(
            out,
            ", baked: Some(exact_core_plan::baked::prepare_with::<{choices}>)"
        )
        .unwrap();
    } else if guarded {
        out.push_str(", baked: Some(exact_core_plan::baked::prepare_guarded)");
    } else {
        out.push_str(", baked: Some(exact_core_plan::baked::prepare)");
    }
    let mut selection = unread;
    if root_paint {
        selection |= exact_core_plan::ROOT_FONT;
    }
    if guarded && bound_paint {
        selection |= exact_core_plan::GUARD_CALLS;
    }
    let guards = match rotation {
        Some(true) => exact_core_plan::presentation::rotation_guards(p, host),
        _ => 0,
    };
    let paint = if paints {
        let mut unit = match (open_paint, bound_paint, selection) {
            (true, ..) => format!("dynamic_bound_with::<{selection}>()"),
            (_, true, 0) => "BOUND".into(),
            (_, false, 0) => "FIXED".into(),
            (_, true, _) => format!("bound_with::<{selection}>()"),
            (_, false, _) => format!("fixed_with::<{selection}>()"),
        };
        if let Some(choices) = rotation {
            if guards & !exact_core_plan::BOUND_STYLE != 0 {
                write!(unit, ".rotation_checks::<{guards}, {photo}>()").unwrap();
            } else {
                write!(unit, ".with_rotation::<{choices}, {photo}>()").unwrap();
            }
        }
        if scale_origin {
            unit.push_str(".with_scale_origin()");
        }
        if unit == "FIXED" || unit == "BOUND" {
            format!("Some(&exact_core_plan::paint::{unit})")
        } else {
            format!("Some(const {{ &exact_core_plan::paint::{unit} }})")
        }
    } else {
        "None".to_owned()
    };
    let offsets = selected(offsets, "Some(&exact_core_plan::OFFSET_BASES)");
    write!(out, ", paint: {paint}, offsets: {offsets}, grid: ").unwrap();
    if templates.is_empty() {
        out.push_str("None");
    } else {
        let guard = reader(grid_choices, "grid_guard_in_scope", components);
        let install = if terminal_surface {
            "exact_core_layout::terminal::install_grid_templates"
        } else {
            "exact_core_layout::templates::install"
        };
        out.push_str("Some({ const TRACKS: fn(&str) -> Option<&'static [exact_core_layout::templates::Track]> = |word| { #[allow(unused_imports)] use exact_core_layout::templates::{Breadth::*, Length::*, Track::*}; match word {");
        for template in templates {
            out.push_str(&template);
        }
        write!(
            out,
            "_ => None, }} }}; exact_core_plan::GridLink {{ guard_in_scope: {guard}, columns: |p, b| exact_core_plan::grid_column_count::<{grid_choices}>(p, b, |word| TRACKS(word).map(|t| t.len())), configure: |p, driver| {{ let rows = p.bindings.iter().flat_map(|b| exact_core_plan::grid_templates::<{grid_choices}>(p, &b)).map(|(id, word)| Ok((id, TRACKS(word).ok_or(\"unlinked grid-template-columns value\")?.to_vec()))).collect::<Result<_, String>>()?; {install}(driver, rows) }} }} }})"
        )
        .unwrap();
    }
    if !math_roots.is_empty() {
        let ops = math_ops
            .into_iter()
            .map(style::math::format_op)
            .collect::<Vec<_>>()
            .join(", ");
        out.insert_str(0, &format!("{{ const MATH_TABLE: &exact_core_layout::math::MathTable = &{{ #[allow(unused_imports)] use exact_core_layout::math::{{MathOp as Op, ViewportAxis as Axis}}; exact_core_layout::math::MathTable {{ roots: &{math_roots:?}, ops: &[{ops}] }} }}; "));
    }
    let math = selected(
        box_math,
        "Some(|d| exact_core_layout::with_math(d, |id, env, signed, intern| exact_core_layout::math::eval_table(MATH_TABLE, id, env, signed, intern)))",
    );
    let font_math = selected(
        font_math,
        "Some(|id, px, vp, body, parent| MATH_TABLE.font(id, px, vp, body, parent))",
    );
    let insets = selected(insets, "Some(exact_core::layout_seam::enable_insets)");
    let typography = typography_fn.map_or_else(|| "None".into(), |f| format!("Some({f})"));
    write!(
        out,
        ", math: {math}, font_math: {font_math}, insets: {insets}, typography: {typography} }})"
    )
    .unwrap();
    if !math_roots.is_empty() {
        out.push('}');
    }
    Some((out, guards & exact_core_plan::GUARD_CALLS != 0))
}
