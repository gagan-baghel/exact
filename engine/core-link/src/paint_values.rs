//! The binding bridge decides validity and the meaning of a paint literal. A paint
//! requiring an environment or a colour role has no fixed operand.
use super::super::paint::{press_opacity_active, press_scale_active, PaintField, PaintOp};
use super::{literal_pair, resolve_role_pair};
use exact_core_plan::{binding_closed_values_with, BindingKey, GUARD_CALLS};
use exact_kernel_style::svg::filter::{FilterFn, FilterList};
use exact_kernel_style::{ColorValue, Dimension, RowValue, StyleId, StyleProps};
use exact_plan::{BindingsId, BindingsRow, Opcode, Plan, Value};

const _: () = {
    assert!(exact_motion::MAX_ANIMATIONS == exact_scene::motion::MAX_ANIMS);
    assert!(exact_motion::MAX_KEYFRAMES == exact_scene::motion::MAX_STOPS);
};

fn foreground_blur_radius(filters: &FilterList) -> Option<f32> {
    match filters.0.as_slice() {
        [] => Some(0.),
        [FilterFn::Blur(radius)] if (0. ..=64.).contains(radius) => Some(*radius),
        _ => None,
    }
}

/// Bake both appearances once. The host only resolves the current appearance
/// and Core Animation interpolates the kernel's premultiplied ramp.
pub(super) fn gradient(
    image: &exact_kernel_style::gradient::BackgroundImage,
) -> Option<Option<super::super::paint::Gradient>> {
    use exact_kernel_style::gradient::{premultiplied_ramp, GradientKind, StopUnit};
    let g = match image.layers() {
        [] => return Some(None),
        [g] => g,
        _ => return None,
    };
    let GradientKind::Linear(direction) = g.kind else {
        return None;
    };
    let (axis, corner) = direction.axis();
    if g.repeating
        || !axis.iter().all(|v| v.is_finite())
        || g.stops.iter().any(|s| {
            s.unit != StopUnit::Percent
                || !(0.0..=100.).contains(&s.at)
                || !matches!(s.color, ColorValue::Fixed(_) | ColorValue::LightDark(..))
        })
    {
        return None;
    }
    let ramps = [false, true].map(|dark| {
        premultiplied_ramp(&g.resolved(dark))
            .into_iter()
            .map(|(pos, c)| [pos.to_bits(), c.0])
            .collect::<Box<[_]>>()
    });
    if ramps
        .iter()
        .any(|r| !(2..=exact_scene::GradientRamp::default().stops.len()).contains(&r.len()))
    {
        return None;
    }
    Some(Some(
        super::super::paint::LinearFill {
            axis: axis.map(f32::to_bits),
            corner,
            ramps,
        }
        .into(),
    ))
}

pub fn plan_uses_foreground_blur(plan: &Plan) -> bool {
    let clear = |value: Value| {
        let filters = FilterList::parse(value.as_str()?)?;
        (foreground_blur_radius(&filters) == Some(0.)).then_some(())
    };
    plan.bindings.iter().any(|b| {
        b.is_style(StyleId::Filter)
            && binding_closed_values_with::<GUARD_CALLS>(plan, &b, true, clear).is_none()
    })
}

pub(crate) fn literal_none(p: &Plan, b: &BindingsRow) -> bool {
    p.code_at(b.expr) == [Opcode::None as u8, Opcode::Return as u8]
}

pub(crate) fn active_text(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && !t.eq_ignore_ascii_case("none")
        && !t.eq_ignore_ascii_case("unset")
        && !t.eq_ignore_ascii_case("initial")
}

pub(crate) const TRANSLATIONS: &[StyleId] = &[
    StyleId::Translate,
    StyleId::TranslatePercent,
    StyleId::TranslateZ,
];

pub(crate) fn has_style_value(p: &Plan, b: &BindingsRow, styles: &[StyleId]) -> bool {
    styles.iter().any(|&id| b.is_style(id)) && !literal_none(p, b)
}

// A dynamic expression can start producing a nonempty value after launch.
fn active_bindings<'a>(
    p: &'a Plan,
    styles: &'a [StyleId],
) -> impl Iterator<Item = BindingsId> + 'a {
    p.bindings.iter().enumerate().filter_map(move |(index, b)| {
        let active = has_style_value(p, &b, styles)
            && crate::literal_value(p, &b).is_none_or(|v| v.as_str().is_some_and(active_text));
        active.then_some(BindingsId(index as u32))
    })
}

/// Whether a box shadow can draw a layer, including after a binding changes.
pub fn plan_uses_box_shadow(p: &Plan) -> bool {
    active_bindings(p, &[StyleId::BoxShadow]).next().is_some()
}

pub fn plan_uses_gradient(p: &Plan) -> bool {
    active_bindings(p, &[StyleId::BackgroundImage])
        .next()
        .is_some()
}

/// Check all three translation styles, including translations owned by a gesture.
pub fn plan_uses_translate(p: &Plan) -> bool {
    active_bindings(p, TRANSLATIONS).next().is_some()
}

/// Whether `p` declares any tactile press-feedback style binding (`press_opacity`,
/// `press_opacity_to`, `press_scale`, `press_background_color`) whose value is not statically a no-op.
pub fn plan_uses_press_feedback(p: &Plan) -> bool {
    press_feedback_bindings(p).next().is_some()
}

pub fn press_feedback_bindings(p: &Plan) -> impl Iterator<Item = BindingsId> + '_ {
    use StyleId::{PressBackgroundColor, PressOpacity, PressOpacityTo, PressScale};
    let active = p.bindings.iter().enumerate().filter(|(_, b)| {
        let Some(id @ (PressOpacity | PressOpacityTo | PressScale | PressBackgroundColor)) =
            b.style_id()
        else {
            return false;
        };
        if literal_none(p, b) {
            return false;
        }
        let Some(val) = crate::literal_value(p, b) else {
            return true;
        };
        if id == PressBackgroundColor {
            return val.as_str().is_none_or(active_text);
        }
        let number = match &val {
            Value::Number(n) => Some(*n),
            _ => val.as_str().and_then(|s| s.trim().parse::<f64>().ok()),
        };
        let Some(n) = number else {
            return val.as_str().is_none_or(active_text);
        };
        let v = n as f32;
        v.is_finite()
            && match id {
                PressOpacity => press_opacity_active(v),
                PressScale => press_scale_active(v),
                _ => true,
            }
    });
    active.map(|(index, _)| BindingsId(index as u32))
}

/// Check both entry and exit animations for a potentially active binding.
pub fn plan_uses_animations(p: &Plan) -> bool {
    animation_bindings(p).next().is_some()
}

pub fn animation_bindings(p: &Plan) -> impl Iterator<Item = BindingsId> + '_ {
    active_bindings(p, &[StyleId::Animation, StyleId::ExitAnimation])
}

fn convert_easing(e: &exact_motion::Easing) -> Option<super::super::paint::AnimEasing> {
    use super::super::paint::AnimEasing;
    use exact_motion::Easing;
    match e {
        Easing::Linear => Some(AnimEasing::Linear),
        Easing::Ease => Some(AnimEasing::Ease),
        Easing::EaseIn => Some(AnimEasing::EaseIn),
        Easing::EaseOut => Some(AnimEasing::EaseOut),
        Easing::EaseInOut => Some(AnimEasing::EaseInOut),
        Easing::CubicBezier { x1, y1, x2, y2 } => {
            let pts = [*x1 as f32, *y1 as f32, *x2 as f32, *y2 as f32];
            (pts.iter().all(|v| v.is_finite())
                && (0.0..=1.0).contains(&pts[0])
                && (0.0..=1.0).contains(&pts[2]))
            .then(|| AnimEasing::CubicBezier(pts.map(f32::to_bits)))
        }
        Easing::Steps { .. } | Easing::PiecewiseLinear(_) => None,
    }
}

fn finite(value: f64) -> Option<f32> {
    let value = value as f32;
    value.is_finite().then_some(value)
}

pub(super) fn parse_keyframe_anim(
    plan: &Plan,
    id: StyleId,
    value: &Value,
) -> Option<super::super::Declaration> {
    use super::super::paint::{AnimEntry, AnimList, AnimStop};
    use super::super::Declaration;
    use exact_motion::{Animations, Keyframes, Property};
    use std::borrow::Cow;

    let is_exit = id == StyleId::ExitAnimation;
    if matches!(value, Value::Option(None)) {
        return Some(Declaration::EmptyAnim(is_exit));
    }
    let text = value.as_str()?.trim();
    if !active_text(text) {
        return Some(Declaration::EmptyAnim(is_exit));
    }
    let parsed = Animations::parse(text).ok()?;
    if parsed.0.is_empty() {
        return Some(Declaration::EmptyAnim(is_exit));
    }
    if parsed.0.len() > exact_motion::MAX_ANIMATIONS {
        return None;
    }
    let mut entries = Vec::with_capacity(parsed.0.len());
    for mut anim in parsed.0 {
        if anim.name.len() > u16::MAX as usize {
            return None;
        }
        let row = plan
            .keyframes
            .iter()
            .rev()
            .find(|row| plan.str(row.name) == anim.name)?;
        let kf = Keyframes::parse(plan.str(row.css)).ok()?;
        if kf.0.len() > exact_motion::MAX_KEYFRAMES {
            return None;
        }
        anim.keyframes = kf;
        if is_exit && (anim.paused || !anim.end_time().is_finite()) {
            return None;
        }
        let direction = anim.direction as u8;
        let fill_mode = anim.fill as u8;
        if direction > 3 || fill_mode > 3 {
            return None;
        }
        let duration_ms = finite(anim.duration * 1000.)?;
        let delay_ms = finite(anim.delay * 1000.)?;
        let infinite = anim.iterations == f64::INFINITY;
        let iterations = if infinite {
            0.
        } else {
            finite(anim.iterations)?
        };
        // Reject negative values even when they round to negative zero.
        if anim.duration < 0. || anim.iterations < 0. {
            return None;
        }
        let easing = convert_easing(&anim.easing)?;
        let mut stops = Vec::with_capacity(anim.keyframes.0.len());
        let mut prev_offset = 0.0f32;
        for frame in anim.keyframes.0.iter() {
            let offset = frame.offset as f32;
            if !(prev_offset..=1.0).contains(&offset) {
                return None;
            }
            prev_offset = offset;
            let stop_easing = match &frame.easing {
                None => None,
                Some(e) => Some(convert_easing(e)?),
            };
            let mut stop = AnimStop {
                offset: offset.to_bits(),
                easing: stop_easing,
                opacity: None,
                translate: None,
                scale: None,
                rotate: None,
                background: None,
            };
            for (prop, val) in &frame.values {
                match prop {
                    Property::Opacity => {
                        stop.opacity = Some(finite(val.x)?.clamp(0., 1.).to_bits())
                    }
                    Property::Translate => {
                        let coords = [
                            finite(val.x)?,
                            finite(val.y)?,
                            finite(val.z)?,
                            finite(val.w)?,
                        ];
                        stop.translate = Some(coords.map(f32::to_bits));
                    }
                    Property::Scale => stop.scale = Some(finite(val.x)?.to_bits()),
                    Property::Rotate => stop.rotate = Some(finite(val.x)?.to_bits()),
                    Property::BackgroundColor => {
                        let light = u32::from_be_bytes(val.to_rgba8());
                        let dark = frame
                            .dark
                            .iter()
                            .find(|(p, _)| *p == Property::BackgroundColor)
                            .map_or(light, |(_, dv)| u32::from_be_bytes(dv.to_rgba8()));
                        stop.background = Some([light, dark]);
                    }
                    _ => return None,
                }
            }
            stops.push(stop);
        }
        entries.push(AnimEntry {
            name: Cow::Owned(anim.name),
            duration_ms: duration_ms.to_bits(),
            delay_ms: delay_ms.to_bits(),
            iterations: iterations.to_bits(),
            infinite,
            paused: anim.paused,
            direction,
            fill_mode,
            easing,
            stops: stops.into_boxed_slice(),
        });
    }
    Some(Declaration::KeyframeAnims(AnimList::new(
        entries.into_boxed_slice(),
        is_exit,
    )))
}

pub(crate) fn render_anim_list(list: &super::super::paint::AnimList) -> String {
    use std::fmt::Write as _;
    let easing = "exact_core_plan::paint::AnimEasing::";
    let mut out = String::from("KeyframeAnims(exact_core_plan::paint::AnimList::new(Box::new([");
    for e in list.entries() {
        let _ = write!(
            out,
            "exact_core_plan::paint::AnimEntry {{ name: alloc::borrow::Cow::Borrowed({:?}), duration_ms: {}, delay_ms: {}, iterations: {}, infinite: {}, paused: {}, direction: {}, fill_mode: {}, easing: {easing}{:?}, stops: Box::new([",
            &*e.name,
            e.duration_ms,
            e.delay_ms,
            e.iterations,
            e.infinite,
            e.paused,
            e.direction,
            e.fill_mode,
            e.easing,
        );
        for s in e.stops.iter() {
            let stop_easing = s.easing.map(|se| format!("Some({easing}{se:?})"));
            let _ = write!(
                out,
                "exact_core_plan::paint::AnimStop {{ offset: {}, easing: {}, opacity: {:?}, translate: {:?}, scale: {:?}, rotate: {:?}, background: {:?} }},",
                s.offset,
                stop_easing.as_deref().unwrap_or("None"),
                s.opacity,
                s.translate,
                s.scale,
                s.rotate,
                s.background,
            );
        }
        out.push_str("]) },");
    }
    let _ = write!(out, "]), {}))", list.is_exit());
    out
}

pub(super) fn parse(
    p: &Plan,
    b: &BindingsRow,
    k: StyleId,
    f: PaintField,
    v: &Value,
    allow_roles: bool,
) -> Option<PaintOp> {
    if matches!(f, PaintField::VectorMetric(_)) {
        return match super::super::parse_scalar_open(p, b, v)? {
            super::super::Declaration::Paint(op) => Some(op),
            _ => None,
        };
    }
    let mut patch = StyleProps::default();
    let resolved = v
        .as_str()
        .and_then(|s| super::super::theme_fixed_literal(p, s))
        .map(Value::str);
    let v = resolved.as_ref().unwrap_or(v);
    if v.as_str().is_some_and(|s| {
        let s = s.trim().to_ascii_lowercase();
        (s.contains("-exact-")
            || s.contains("color(--")
            || exact_kernel_style::style::theme::names(&s))
            && exact_kernel_style::style::roles::role(&s).is_none()
    }) {
        return None;
    }
    super::set_binding_style(&mut patch, b, v, p).ok()?;
    if let Some((unit, n)) = patch.relative.get(k) {
        use exact_kernel_style::style::relative::Unit;
        let PaintField::Corner(i) = f else {
            return None;
        };
        if !n.is_finite() || n < 0. {
            return None;
        }
        return match unit {
            Unit::Em => Some(PaintOp::em(i, n.to_bits())),
            Unit::Rem => PaintOp::rem(i, n),
            _ => None,
        };
    }
    if !patch.mask.has(k) {
        return None;
    }
    use super::super::paint::{ScopeColor, Tint, VectorColor};
    use exact_kernel_style::{style::roles, svg::Paint as SvgPaint};
    use PaintField as F;
    let point = |x: f32, y: f32| [x, y].map(f32::to_bits);
    let opacity = |n: f32| n.is_finite().then(|| n.clamp(0., 1.).to_bits());
    let pair = |colour| match colour {
        ColorValue::Role(id) => resolve_role_pair(p, id),
        c => literal_pair(c),
    };
    Some(match f {
        F::Tint => PaintOp::tint(match patch.tint_color {
            None => Tint::Current,
            Some(ColorValue::Role(id)) if allow_roles => Tint::Role(id + 1),
            Some(ColorValue::Platform(pid)) if !allow_roles => {
                Tint::Pair(literal_pair(roles::platform(pid)?.fallback)?)
            }
            Some(c) => Tint::Pair(pair(c)?),
        }),
        F::Fill | F::Stroke => {
            let RowValue::Paint(svg) = patch.get(k) else {
                return None;
            };
            let colour = match svg {
                SvgPaint::None => VectorColor::None,
                SvgPaint::CurrentColor => VectorColor::Current,
                SvgPaint::Color(ColorValue::Role(id)) if allow_roles => VectorColor::Role(*id + 1),
                SvgPaint::Color(c) => VectorColor::Pair(pair(*c)?),
                _ => return None,
            };
            if f == F::Fill {
                PaintOp::fill(colour)
            } else {
                PaintOp::stroke(colour)
            }
        }
        F::ColorScheme => PaintOp::color_scheme(patch.color_scheme as u32),
        F::AccentColor => PaintOp::accent_color(match patch.accent_color {
            None => ScopeColor::Auto,
            Some(ColorValue::Role(id)) if roles::is_tint_role(id) => ScopeColor::Inherit,
            Some(c) => ScopeColor::Pair(literal_pair(c.fallback())?),
        }),
        F::CaretColor => PaintOp::caret_color(match patch.caret_color {
            None => None,
            Some(ColorValue::Role(id)) => Some(resolve_role_pair(p, id)?),
            Some(c) => Some(literal_pair(c.fallback())?),
        }),
        F::GlassTint => PaintOp::glass_tint(literal_pair(patch.rare.glass_tint.fallback())?),
        F::ScrollEdgeEffect => PaintOp::scroll_edge_effect(patch.scroll_edge_effect.into()),
        F::ScrollEdgeHidden => PaintOp::scroll_edge_hidden(patch.scroll_edge_effect_hidden.into()),
        F::Translate => PaintOp::translate(point(patch.translate.x, patch.translate.y)),
        F::TranslatePercent => {
            let t = patch.translate_percent;
            PaintOp::translate_percent(point(t.x, t.y))
        }
        F::TranslateZ => PaintOp::translate_z(patch.translate_z.to_bits()),
        F::TransformOrigin => {
            let mut percent = 0;
            let mut axis = |value: &Dimension, bit| match value {
                Dimension::Points(n) => Some(n.to_bits()),
                Dimension::Percent(n) => {
                    percent |= bit;
                    Some(n.to_bits())
                }
                _ => None,
            };
            let origin = &patch.transform_origin;
            let bits = [axis(&origin.x, 1)?, axis(&origin.y, 2)?];
            PaintOp::transform_origin(bits, percent)
        }
        F::Scale => PaintOp::scale(patch.scale.to_bits()),
        F::PressOpacity => PaintOp::press_opacity(opacity(patch.press_opacity)?),
        F::PressOpacityTo => PaintOp::press_opacity_to(opacity(patch.press_opacity_to)?),
        F::PressScale if patch.press_scale.is_finite() => {
            PaintOp::press_scale(patch.press_scale.to_bits())
        }
        F::PressScale => return None,
        _ => return parse_row(p, f, k, &patch, allow_roles),
    })
}

fn parse_row(
    p: &Plan,
    f: PaintField,
    k: StyleId,
    patch: &StyleProps,
    allow_roles: bool,
) -> Option<PaintOp> {
    use exact_kernel_style::style::roles;
    use PaintField as F;
    match (f, patch.get(k)) {
        (F::ForegroundBlur, RowValue::Filter(filters)) => {
            let radius = foreground_blur_radius(filters)?;
            Some(PaintOp::foreground_blur(radius.to_bits()))
        }
        (F::PressHaptic, RowValue::Enum("none")) => Some(PaintOp::press_haptic(0)),
        (F::PressHaptic, RowValue::Enum(word)) => {
            let cue = exact_plan::HAPTIC_KINDS
                .iter()
                .position(|&name| name == word)?;
            Some(PaintOp::press_haptic(cue as u32 + 1))
        }
        (F::ZIndex, _) => Some(PaintOp::z_index(patch.z_index)),
        (F::Opacity, _) => Some(PaintOp::opacity(patch.opacity.clamp(0., 1.).to_bits())),
        (F::SymbolRendering, RowValue::Enum(_)) => {
            Some(PaintOp::symbol_rendering(patch.symbol_rendering as u32))
        }
        (F::ObjectFit, RowValue::Enum(_)) => Some(PaintOp::fit(patch.object_fit as u32 + 1)),
        (F::Corner(i), RowValue::Dimension(d)) => match d {
            Dimension::Points(n) if n.is_finite() && n >= 0. => {
                Some(PaintOp::points(i, n.to_bits()))
            }
            Dimension::Percent(n) if n.is_finite() && n >= 0. => {
                Some(PaintOp::percent(i, n.to_bits()))
            }
            _ => None,
        },
        (F::Border(i), RowValue::Enum("currentcolor")) => Some(PaintOp::border_current(i)),
        (field, RowValue::ColorValue(colour)) => {
            let supports_roles = matches!(field, F::Background | F::Border(_));
            let colour = match colour {
                ColorValue::Platform(pid) if !allow_roles || !supports_roles => {
                    roles::platform(pid)?.fallback
                }
                ColorValue::Wide(_) => colour.fallback(),
                other => other,
            };
            let pair = match colour {
                ColorValue::Role(role) if allow_roles && supports_roles => {
                    return Some(PaintOp::role(field, role + 1))
                }
                ColorValue::Role(role) => {
                    let pair = resolve_role_pair(p, role)?;
                    if supports_roles && roles::follows_accent(role, false) && presents(p) {
                        return match field {
                            F::Background => Some(PaintOp::accent_background(pair)),
                            F::Border(i) => Some(PaintOp::accent_border(i, pair)),
                            _ => None,
                        };
                    }
                    pair
                }
                colour => literal_pair(colour)?,
            };
            match field {
                F::Background => Some(PaintOp::background(pair)),
                F::PressBackgroundColor => Some(PaintOp::press_background_color(pair)),
                F::Border(i) => Some(PaintOp::border(i, pair)),
                _ => None,
            }
        }
        _ => None,
    }
}

fn presents(p: &Plan) -> bool {
    use exact_plan::RoutePresentation::{ModalOnCompact, Sheet};
    exact_core_plan::dialog_commands_required(p)
        || exact_core_plan::needs_dialogs(p)
        || p.routes
            .iter()
            .any(|r| matches!(r.presentation, Sheet | ModalOnCompact))
}
