//! Select and build the plain Android host for a Windows development APK.
use crate::build::{cargo, io};
use crate::hybrid_verify::HYBRID_MIN_SDK;
use crate::sdk::{self, run, Sdk, RUST_TARGET};
use crate::Result;
use exact_core_link as link;
use exact_core_plan::{vocab::PropId, BindingKey};
use exact_plan::Plan;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) const KOTLIN: &str = "android/hybrid/app/src/main/java/exact/android";
const BASE: [&str; 3] = [
    "--cfg=exact_android_canvas",
    "--cfg=exact_native",
    "--cfg=exact_no_scene_colours",
];

fn linker(sdk: &Sdk) -> Result<PathBuf> {
    let clang = sdk
        .clang
        .with_file_name(format!("{RUST_TARGET}{HYBRID_MIN_SDK}-clang"));
    sdk::executable(clang, "install the Android NDK")
}

pub(crate) fn check_source(root: &Path, sdk: &Sdk) -> Result<()> {
    linker(sdk)?;
    crate::kotlin_lib(&root.join(KOTLIN)).map(drop)
}

pub(crate) fn compile_rust(
    root: &Path,
    sdk: &Sdk,
    dir: &Path,
    input: &Path,
    images: bool,
) -> Result<()> {
    let clang = linker(sdk)?;
    let step = "prepare Android source inputs";
    let links = dir.join("core-links.rs");
    let map = dir.join("jni.map");
    io(
        fs::write(&map, "{ global: Java_exact_android_Native_*; local: *; };"),
        step,
    )?;
    let target = dir.join("target");
    let command = |op: &str, package: &str| {
        let mut cmd = cargo(root, sdk);
        cmd.args([op, "--frozen", "--profile", "host-dev", "-p", package])
            .arg("--target-dir")
            .arg(&target)
            .env_remove("RUSTFLAGS")
            .env_remove("EXACT_CORE_LINKS");
        cmd
    };
    let mut flags = BASE.to_vec();
    if images {
        flags.extend(["--cfg=exact_typography", "--cfg=exact_canvas_images"]);
    }
    run(
        command("run", "exact-core-link")
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .arg("--")
            .arg(input)
            .arg(&links)
            .args(images.then_some("--images")),
        "generate Android core links",
    )?;
    let script = format!("-Clink-arg=--version-script={}", map.display());
    flags.extend([
        "--cfg=exact_core_product",
        "-Cforce-unwind-tables=no",
        "-Clink-arg=-Wl,--gc-sections,--icf=all,--no-eh-frame-hdr",
        "-Clink-arg=-Wl,--pack-dyn-relocs=android+relr,--use-android-relr-tags",
        "-Clink-arg=-Wl,--exclude-libs,ALL,-z,max-page-size=16384,--build-id=sha1",
        "-Clink-arg=-Xlinker",
        &script,
    ]);
    run(
        command("build", "exact-android")
            .args(["--target", RUST_TARGET])
            .args(["--features", "turn-diagnostics"])
            .args(["--config", "profile.host-dev.strip=false"])
            .env("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", clang)
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .env("EXACT_CORE_LINKS", links),
        "compile Android Rust host",
    )?;
    let lib = target
        .join(RUST_TARGET)
        .join("host-dev/libexact_android.so");
    io(fs::rename(lib, dir.join("host.so")), step)
}

pub fn compile(app: &Path, pack: Option<&Path>, relink: bool) -> Result<Plan> {
    let source = app.join("app.contract");
    let Ok(contract::PortCompiled::Ordinary(plan, _)) =
        contract::compile_path_ported_for_target(&source, "android")
    else {
        return Err("The Windows Android builder requires a plain Contract app.".into());
    };
    if pack.is_some() && !relink {
        return Ok(plan);
    }
    if pack.is_none() {
        crate::check_plain_app(app)?;
    }
    if link::plan_uses_custom_fonts(&plan)
        || link::plan_uses_vectors(&plan)
        || link::plan_uses_video(&plan)
        || link::plan_uses_native_views(&plan)
        || plan.account_call().is_some()
        || !plan.package_extensions().is_empty()
    {
        return Err(
            "Android resource linking requires a plain Contract app with text or images.".into(),
        );
    }
    let scratch = tempfile::tempdir().map_err(|e| e.to_string())?;
    let providers = scratch.path().join("providers");
    crate::stage_android_native_views(&plan, app, &providers)?;
    if providers.exists() {
        return Err("Android resource linking does not support generated host providers.".into());
    }
    crate::hybrid_verify::check_resource_plan(pack, &plan)?;
    images(app, &plan, None)?;
    Ok(plan)
}

pub fn stage(app: &Path, dir: &Path, plan: &Plan) -> Result<PathBuf> {
    let payload = dir.join("resources");
    let assets = payload.join("assets");
    fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
    fs::write(assets.join("app.plan"), plan.encode()).map_err(|e| e.to_string())?;
    images(app, plan, Some(&assets.join("app_assets")))?;
    Ok(payload)
}

pub(crate) fn check_source_plan(plan: &Plan) -> Result<()> {
    use exact_core_plan::vocab::{NodeType, StyleId::*};
    let supported = |b: exact_plan::BindingsRow| {
        if b.is_prop(PropId::ImageSource) {
            return b
                .direct_text(plan)
                .is_some_and(|src| src.starts_with("assets/"));
        }
        if b.is_prop(PropId::Text) {
            return b.direct_text(plan).is_some();
        }
        matches!(
            b.style_id(),
            Some(
                Width
                    | Height
                    | PaddingTop
                    | PaddingRight
                    | PaddingBottom
                    | PaddingLeft
                    | Display
                    | FlexDirection
                    | AlignItems
                    | JustifyContent
                    | RowGap
                    | ColumnGap
                    | TextColor
                    | BackgroundColor
            )
        ) && exact_core_plan::literal_value(plan, &b).is_some()
    };
    if !plan.nodes.iter().all(|n| {
        matches!(
            NodeType::from_wire(n.node_type),
            Some(NodeType::View | NodeType::Text | NodeType::Image)
        )
    }) || !plan.bindings.iter().all(supported)
        || !plan.regions.is_empty()
        || !plan.handlers.is_empty()
        || !plan.actions.is_empty()
        || !plan.slots.is_empty()
        || !plan.resources.is_empty()
        || !plan.routes.is_empty()
        || !plan.timers.is_empty()
        || !plan.sources.is_empty()
        || !plan.keyframes.is_empty()
        || plan.root_settings_required()
        || exact_core_plan::wakelock_required(plan)
        || link::plan_uses_colour_roles(plan)
        || link::plan_uses_paragraphs(plan)
        || link::plan_needs_tier2_text(plan)
        || link::plan_uses_gradient(plan)
    {
        return Err("Windows source builds support static views, text and bundled images. Supply --host-pack STAGE for another app.".into());
    }
    Ok(())
}

fn images(app: &Path, plan: &Plan, dest: Option<&Path>) -> Result<()> {
    let mut required = std::collections::BTreeSet::new();
    let mut dynamic = false;
    for binding in plan
        .bindings
        .iter()
        .filter(|b| b.is_prop(PropId::ImageSource))
    {
        if let Some(src) = binding.direct_text(plan) {
            if let Some(path) = src.trim_start_matches("./").strip_prefix("assets/") {
                required.insert(path);
            }
        } else {
            dynamic = true;
        }
    }
    if required.is_empty() && (!dynamic || dest.is_none()) {
        return Ok(());
    }
    let input = app.join("assets");
    if input.try_exists().map_err(|e| e.to_string())? {
        visit_images(&input, &mut |file| {
            let relative = file.strip_prefix(&input).unwrap();
            let path = relative.to_str().unwrap().replace('\\', "/");
            let referenced = required.remove(path.as_str());
            // A prebuilt host can select a bundled path at runtime.
            if let Some(out) = dest.filter(|_| referenced || dynamic) {
                let output = out.join(relative);
                fs::create_dir_all(output.parent().unwrap())?;
                fs::copy(file, output)?;
            }
            Ok(())
        })
        .map_err(|e| format!("Read Android images: {e}"))?;
    }
    if let Some(path) = required.first() {
        return Err(format!(
            "Expected a nonempty bundled image at assets/{path}."
        ));
    }
    Ok(())
}

fn excluded(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Junctions and other reparse points can also lead outside the app.
        const HIDDEN: u32 = 0x2;
        const REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & (HIDDEN | REPARSE_POINT) != 0
    }
    #[cfg(unix)]
    meta.is_symlink()
}

pub(crate) fn visit_images(
    src: &Path,
    visit: &mut impl FnMut(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if excluded(&src.symlink_metadata()?) {
        return Ok(());
    }
    for item in fs::read_dir(src)? {
        let path = item?.path();
        let name = path
            .file_name()
            .unwrap()
            .to_str()
            .ok_or(std::io::ErrorKind::InvalidData)?;
        let meta = path.symlink_metadata()?;
        if name.starts_with('.') || excluded(&meta) {
            continue;
        }
        if meta.is_dir() {
            visit_images(&path, visit)?;
        } else if meta.is_file() && meta.len() > 0 && crate::hybrid_verify::bundled_image(name) {
            visit(&path)?;
        }
    }
    Ok(())
}
