//! Trusted browser sources use the same staged inputs for TypeScript and esbuild.
use crate::{
    bundle_error, check, snapshot, BuildError, BuildMode, BuildRequest, Tools,
    TARGET_ECMASCRIPT_EDITION,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(super) fn check_snapshot(
    tools: &Tools,
    req: &BuildRequest<'_>,
    snapshot: &mut snapshot::Snapshot,
    roots: Option<&snapshot::PackageRoots>,
) -> Result<PathBuf, BuildError> {
    snapshot.work.allow_ts_extensions = true;
    let stage = snapshot.path().canonicalize()?;
    let source = fs::read_to_string(snapshot::input(&stage, req.entry_file)?)?;
    fs::write(stage.join("app.contract.d.ts"), req.contract_dts)?;
    check::types(
        tools.checker(),
        &stage,
        req,
        &source,
        &|c| c.output(),
        roots,
        &snapshot.work,
    )?;
    Ok(stage)
}

type Files = BTreeMap<String, Vec<u8>>;

/// One checked bundle per development session. One-off builds pass no cache.
#[derive(Default)]
pub struct AppBundleCache {
    last: Option<Box<(BundleKey, Files)>>,
    builds: usize,
}

impl AppBundleCache {
    pub fn builds(&self) -> usize {
        self.builds
    }
}

#[derive(PartialEq)]
struct BundleKey {
    app: PathBuf,
    app_id: String,
    tools: Tools,
    sources: BTreeMap<PathBuf, [u8; 32]>,
    settings: BTreeMap<String, Option<String>>,
    contract_reads: BTreeMap<String, String>,
    types: String,
    exports: Vec<String>,
    pick_files: bool,
    save_file: bool,
    account: bool,
}

// A save can race staging. Hash the private copies that both tools will read.
fn staged_sources(root: &Path) -> std::io::Result<BTreeMap<PathBuf, [u8; 32]>> {
    let mut sources = BTreeMap::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(root.join(&dir))? {
            let entry = entry?;
            let path = dir.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                pending.push(path);
            } else {
                let mut digest = Sha256::new();
                std::io::copy(&mut fs::File::open(entry.path())?, &mut digest)?;
                sources.insert(path, digest.finalize().into());
            }
        }
    }
    Ok(sources)
}

/// Wrap a checked graph in the same per-login factory as named app.ts sources.
pub fn account_esm<'a>(
    entry: &str,
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    maps: Option<&mut Vec<crate::SourceMap>>,
) -> Result<Vec<u8>, BuildError> {
    let tools = Tools::resolve()?;
    let stage = tempfile::tempdir()?;
    for (i, (name, bytes)) in files.into_iter().enumerate() {
        if !Path::new(name)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err(bundle_error("Invalid browser module path"));
        }
        let path = stage.path().join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        if let Some(inputs) = &maps {
            let map = inputs
                .get(i)
                .ok_or_else(|| bundle_error("missing browser input map"))?;
            let js = std::str::from_utf8(bytes).map_err(|e| bundle_error(e.to_string()))?;
            crate::maps::stage(&path, js, map)?;
        } else {
            fs::write(path, bytes)?;
        }
    }
    let mut files = emit(
        Command::new(tools.bundler()),
        stage.path(),
        entry,
        true,
        maps.is_some(),
    )?;
    if let Some(inputs) = maps {
        crate::maps::compose(
            &stage.path().join("__exact_web/index.mjs.map"),
            inputs,
            true,
        )?;
    }
    files
        .remove("index.mjs")
        .ok_or_else(|| bundle_error("Missing account module"))
}

/// Bundle the source methods the web host calls. Account pages instantiate the graph per login.
pub fn bundle_app_sources(
    app: &Path,
    app_id: &str,
    settings: &BTreeMap<String, Option<String>>,
    contract_reads: &BTreeMap<String, String>,
    contract_dts: &str,
    expected_sources: &[String],
    pick_files: bool,
    save_file: bool,
    account: bool,
    cache: Option<&mut AppBundleCache>,
    mut observe: impl FnMut(&Path),
) -> Result<Files, BuildError> {
    let tools = Tools::resolve()?;
    let mut types = contract_dts.to_owned();
    crate::define::declare_settings(&mut types, settings);
    types.push_str(include_str!("web-storage.d.ts"));
    let req = BuildRequest {
        app_dir: app,
        entry_file: "app.ts",
        contract_dts: &types,
        expected_sources,
        dep_root: None,
        grants: Default::default(),
        mode: BuildMode::Release,
    };
    let mut probes = BTreeSet::new();
    let mut roots = snapshot::PackageRoots::default();
    let staged = snapshot::stage(
        app,
        req.entry_file,
        None,
        Some(&mut roots),
        Some(&mut probes),
    );
    for path in probes {
        observe(&path);
    }
    let mut snapshot = staged?;
    let pending = if let Some(cache) = cache {
        let key = BundleKey {
            app: app.to_owned(),
            app_id: app_id.to_owned(),
            tools: tools.clone(),
            sources: staged_sources(snapshot.path())?,
            settings: settings.clone(),
            contract_reads: contract_reads.clone(),
            types: types.clone(),
            exports: expected_sources.to_vec(),
            pick_files,
            save_file,
            account,
        };
        if let Some((previous, files)) = cache.last.as_deref() {
            if *previous == key {
                return Ok(files.clone());
            }
        }
        Some((cache, key))
    } else {
        None
    };
    crate::define::check_settings(settings, &snapshot.work.env_reads, |key| {
        contract_reads.contains_key(key)
    })?;
    let stage = check_snapshot(&tools, &req, &mut snapshot, Some(&roots))?;
    if crate::local::enabled(&stage) {
        return Err(bundle_error(
            "Use the plain app.ts path for local package calls",
        ));
    }
    // An entry point retains all its exports. Re-export just the selected methods.
    let exports = expected_sources
        .iter()
        .map(String::as_str)
        .chain(pick_files.then_some("pickFiles"))
        .chain(save_file.then_some("saveFile"))
        .map(|key| serde_json::json!(key).to_string())
        .collect::<Vec<_>>()
        .join(",");
    fs::write(
        stage.join("__exact_entry.mjs"),
        format!("export {{ {exports} }} from './app.ts'"),
    )?;
    let mut bundler = Command::new(tools.bundler());
    if snapshot.work.storage {
        if app_id.is_empty() {
            return Err(bundle_error("Set app.id before using import.meta.storage"));
        }
        let database = serde_json::json!(format!("exact:app-files:{app_id}")).to_string();
        let source = include_str!("web-storage.mjs")
            .split("/*login*/")
            .enumerate()
            .filter_map(|(i, part)| (account || i % 2 == 0).then_some(part))
            .collect::<String>()
            .replace("__EXACT_DATABASE_NAME__", &database);
        fs::write(stage.join("__exact_storage.mjs"), source)?;
        bundler.arg("--inject:./__exact_storage.mjs");
    }
    bundler.args(crate::define::setting_args(settings));
    let files = emit(bundler, &stage, "__exact_entry.mjs", account, false)?;
    if let Some((cache, key)) = pending {
        cache.last = Some(Box::new((key, files.clone())));
        cache.builds += 1;
    }
    Ok(files)
}

fn emit(
    mut bundler: Command,
    stage: &Path,
    entry: &str,
    account: bool,
    source_map: bool,
) -> Result<Files, BuildError> {
    if source_map {
        bundler.args(["--sourcemap=external", "--sources-content=false"]);
    }
    if account {
        // A fresh entry URL would still share its dependencies through the browser's
        // module map. Cache only the factory. Its body owns every module initializer.
        let path = serde_json::json!(format!("./{entry}"));
        let source = format!("import * as app from {path}; __exactLogin.sources = app;");
        fs::write(stage.join("__exact_login.mjs"), source)?;
        bundler.args([
            "./__exact_login.mjs",
            "--supported:top-level-await=true",
            "--banner:js=export async function create(__exactLogin){",
            "--footer:js=return __exactLogin.sources;}",
        ]);
    } else {
        bundler.arg(format!("./{entry}")).arg("--splitting");
    }
    let out = bundler
        .current_dir(stage)
        .args([
            "--bundle",
            "--format=esm",
            "--minify",
            "--platform=browser",
            "--tsconfig-raw={}",
            "--entry-names=index",
            "--chunk-names=chunk-[hash]",
            "--out-extension:.js=.mjs",
            "--log-level=error",
            "--metafile=meta.json",
            "--outdir=__exact_web",
        ])
        .arg(format!("--target={TARGET_ECMASCRIPT_EDITION}"))
        .env_remove("NODE_PATH")
        .output()?;
    if !out.status.success() {
        return Err(bundle_error(String::from_utf8_lossy(&out.stderr).trim()));
    }
    let meta = crate::checked_metafile(stage)?;
    let mut files = BTreeMap::new();
    for path in meta.outputs.keys() {
        if source_map && path == "__exact_web/index.mjs.map" {
            continue;
        }
        let name = path
            .strip_prefix("__exact_web/")
            .filter(|s| s.ends_with(".mjs"))
            .ok_or_else(|| bundle_error(format!("Unexpected web output {path}")))?;
        let bytes = fs::read(snapshot::input(stage, path)?)?;
        if account {
            let source = std::str::from_utf8(&bytes).map_err(|e| bundle_error(e.to_string()))?;
            let alloc = oxc_allocator::Allocator::default();
            let parsed =
                oxc_parser::Parser::new(&alloc, source, oxc_span::SourceType::mjs()).parse();
            if !parsed.diagnostics.is_empty()
                || !parsed.module_record.requested_modules.is_empty()
                || !parsed.module_record.dynamic_imports.is_empty()
            {
                return Err(bundle_error(
                    "Use static import paths so every account module is instantiated per login",
                ));
            }
        }
        files.insert(name.to_owned(), bytes);
    }
    Ok(files)
}
