use super::{error, parent, Options};
use contract::CompileError;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const BUNDLE: &str = "app.bundle.mjs";
const SOURCE_MAP: &str = "app.bundle.mjs.map";
const MANIFEST: &str = "app.bundle.json";
const BYTECODE: &str = "app.ibc";
const IBC_MAGIC: [u8; 4] = *b"IBC0";
const IBC_VERSION: u16 = 2;

fn verify_ibc_header(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 6 || bytes[..4] != IBC_MAGIC {
        return Err("invalid ibex3 bytecode header from TypeScript driver".into());
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != IBC_VERSION {
        return Err(format!(
            "TypeScript driver emitted IBC v{version}, but this build requires IBC v{IBC_VERSION}; rebuild ts-tools or set EXACT_TS_TOOLS_DIR to a directory with a matching bin/exact-ts-build"
        ));
    }
    Ok(())
}

pub(super) struct BuiltTs {
    bundle: String,
    manifest: String,
    bytecode: Option<Vec<u8>>,
    source_map: Option<String>,
}

fn verify_symbols(
    bundle: &str,
    bytecode: &[u8],
    manifest: &str,
    source_map: &str,
) -> Result<(), String> {
    use sha2::{Digest, Sha256};

    let invalid = || "invalid private TypeScript source map from driver".to_owned();
    let map: Value = serde_json::from_str(source_map).map_err(|_| invalid())?;
    if map["version"] != 3
        || !map["sources"].is_array()
        || !map["mappings"].is_string()
        || map.get("sourcesContent").is_some()
    {
        return Err(invalid());
    }
    let manifest: Value = serde_json::from_str(manifest)
        .map_err(|_| "invalid TypeScript bundle manifest from driver")?;
    for (field, bytes) in [
        ("bundle_sha256", bundle.as_bytes()),
        ("bytecode_sha256", bytecode),
        ("source_map_sha256", source_map.as_bytes()),
    ] {
        if manifest[field] != format!("{:x}", Sha256::digest(bytes)) {
            return Err(format!(
                "TypeScript driver output does not match {field} in the bundle manifest"
            ));
        }
    }
    Ok(())
}

fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err("odd-length hex bytecode payload".into());
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().chunks_exact(2) {
        let hi = (pair[0] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex digit in bytecode payload".to_string())?;
        let lo = (pair[1] as char)
            .to_digit(16)
            .ok_or_else(|| "invalid hex digit in bytecode payload".to_string())?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

fn driver() -> Option<PathBuf> {
    let directory = std::env::var_os("EXACT_TS_TOOLS_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let cache = std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME")
                        .or_else(|| std::env::var_os("USERPROFILE"))
                        .map(|home| PathBuf::from(home).join(".cache"))
                })?;
            Some(cache.join("exact/ts-tools"))
        })?;
    directory
        .join("bin/exact-ts-build")
        .with_extension(std::env::consts::EXE_EXTENSION)
        .canonicalize()
        .ok()
        .filter(|path| path.is_file())
}

pub(super) fn build(
    options: &Options<'_>,
    plan: &exact_plan::Plan,
    map: &contract::SourceMap,
    module: &Path,
    types: &str,
) -> Result<BuiltTs, CompileError> {
    let driver = driver().ok_or_else(|| {
        error(
            "contract-ts-tools-missing",
            "TypeScript native driver unavailable; set `EXACT_TS_TOOLS_DIR` to the directory containing bin/exact-ts-build".into(),
            module.to_str(),
        )
    })?;
    let request = json!({
        "app_dir": parent(module),
        "contract_dts": types,
        "settings": map.app_settings().map_err(|message| error("contract-ts-public-env", message, module.to_str()))?,
        "contract_reads": map.api_bases().keys().collect::<Vec<_>>(),
        "sources": plan.sources.iter().map(|row| plan.str(row.name)).filter(|name|
            !exact_plan::host_owned_source(name)
            && plan.module_named(name).is_none() && plan.fetch_named(name).is_none()
        ).collect::<Vec<_>>(),
        "dep_root": options.dep_root,
        "dev": options.dev,
        "skip_typecheck": options.skip_typecheck,
        "source_map": options.map.is_some(),
    });
    let io_error = |message| error("contract-ts-driver", message, module.to_str());
    let request = serde_json::to_vec(&request).map_err(|e| io_error(e.to_string()))?;
    let mut child = Command::new(driver)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| io_error(e.to_string()))?;
    let written = child.stdin.take().unwrap().write_all(&request);
    let response = child
        .wait_with_output()
        .map_err(|e| io_error(e.to_string()))?;
    if !response.status.success() {
        return Err(io_error(String::from_utf8_lossy(&response.stderr).into()));
    }
    written.map_err(|e| io_error(e.to_string()))?;
    let response: Result<Vec<String>, Value> = serde_json::from_slice(&response.stdout)
        .map_err(|e| io_error(format!("invalid TypeScript driver result: {e}")))?;
    let parts = response.map_err(|refusal| {
        let mut diagnostic = error(
            refusal["code"].as_str().unwrap_or("contract-ts-driver"),
            refusal["message"]
                .as_str()
                .unwrap_or("invalid TypeScript driver refusal")
                .into(),
            module.to_str(),
        );
        let location = &refusal["location"];
        if let (Some(file), Some(line), Some(col)) = (
            location["file"].as_str(),
            location["line"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok()),
            location["col"].as_u64().and_then(|n| u32::try_from(n).ok()),
        ) {
            diagnostic.file = Some(Path::new(file).into());
            diagnostic.span = contract_syntax::Span::point(line, col);
        }
        diagnostic
    })?;
    let mut parts = parts.into_iter();
    let (Some(bundle), Some(manifest)) = (parts.next(), parts.next()) else {
        return Err(io_error(
            "invalid TypeScript driver result: expected bundle and manifest".into(),
        ));
    };
    let bytecode = match parts.next() {
        None => None,
        Some(hex) => {
            let bytes = decode_hex(&hex).map_err(io_error)?;
            verify_ibc_header(&bytes).map_err(io_error)?;
            Some(bytes)
        }
    };
    let source_map = if options.map.is_some() {
        let (Some(bytes), Some(map)) = (bytecode.as_deref(), parts.next()) else {
            return Err(io_error("missing TypeScript source map; rebuild ts-tools or set EXACT_TS_TOOLS_DIR to a directory with a matching bin/exact-ts-build".into()));
        };
        verify_symbols(&bundle, bytes, &manifest, &map).map_err(io_error)?;
        Some(map)
    } else {
        None
    };
    if parts.next().is_some() {
        return Err(io_error(
            "invalid TypeScript driver result: unexpected extra payload".into(),
        ));
    }
    Ok(BuiltTs {
        bundle,
        manifest,
        bytecode,
        source_map,
    })
}

pub(super) fn publish_ts(
    output: &Path,
    plan: &[u8],
    sidecars: &[(&Path, &[u8])],
    built: &BuiltTs,
    declaration: Option<(&Path, &[u8])>,
) -> Result<(), CompileError> {
    let dir = parent(output);
    let bytecode = dir.join(BYTECODE);
    contract::publish_plan(
        output,
        plan,
        [
            (dir.join(BUNDLE).as_path(), Some(built.bundle.as_bytes())),
            (
                dir.join(MANIFEST).as_path(),
                Some(built.manifest.as_bytes()),
            ),
            (
                dir.join(SOURCE_MAP).as_path(),
                built.source_map.as_deref().map(str::as_bytes),
            ),
        ]
        .into_iter()
        .chain(
            built
                .bytecode
                .as_deref()
                .map(|bytes| (bytecode.as_path(), Some(bytes))),
        )
        .chain(
            sidecars
                .iter()
                .copied()
                .map(|(path, bytes)| (path, Some(bytes))),
        )
        .chain(declaration.map(|(path, bytes)| (path, Some(bytes)))),
    )
}
