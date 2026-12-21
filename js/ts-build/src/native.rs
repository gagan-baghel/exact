//! Cache only complete, admitted development products from an isolated snapshot.
use super::*;
use exact_native_cache::Cache;
use std::io;

type Product = (String, String, Vec<u8>);

pub fn native_product(
    req: &BuildRequest<'_>,
    env: &PublicEnv,
    actor: bool,
) -> Result<Product, BuildError> {
    product(req, env, actor, None)
}

/// retain the private map for the exact output of this invocation.
pub fn native_product_with_map(
    req: &BuildRequest<'_>,
    env: &PublicEnv,
) -> Result<(Product, String), BuildError> {
    let mut map = String::new();
    let product = product(req, env, false, Some(&mut map))?;
    Ok((product, map))
}

fn product(
    req: &BuildRequest<'_>,
    env: &PublicEnv,
    actor: bool,
    map: Option<&mut String>,
) -> Result<Product, BuildError> {
    let tools = Tools::resolve()?;
    let mut roots = req.dep_root.is_none().then(snapshot::PackageRoots::default);
    let snapshot = match &mut roots {
        Some(roots) => snapshot::copy_hoisted(req, roots)?,
        None => snapshot::copy(req)?,
    };
    let build = |map: Option<&mut String>| {
        let b = build_staged(
            &tools,
            req,
            env,
            &|cmd| cmd.output(),
            roots.as_ref(),
            &snapshot,
        )?;
        if actor {
            if b.fetch.is_some() {
                return Err(BuildError::new(
                    "contract-ts-admission",
                    "dataActor cannot load `exact:http`. Await a declared native operation instead.",
                ));
            }
            exact_js_admit::check_actor_globals(&b.bundle_mjs)
                .map_err(|why| BuildError::new("contract-ts-admission", why))?;
        }
        let bytes = compile_to_ibc(&b)?;
        let manifest = if let Some(map) = map {
            let stage = snapshot.path();
            let raw = fs::read_to_string(stage.join(BUNDLE_FILENAME))?;
            let original = fs::read_to_string(stage.join(MAP))?;
            *map = admit::private_map(&raw, &b.bundle_mjs, &original)?;
            symbol_manifest(&b.manifest, &bytes, map)?
        } else {
            b.manifest_json
        };
        Ok((b.bundle_mjs.to_string(), manifest, bytes))
    };
    // the development cache holds only the ordinary three-file product.
    if req.mode == BuildMode::Release || map.is_some() {
        return build(map);
    }
    let build = || build(None);
    let Some(cache) = Cache::local() else {
        return build();
    };
    let Ok(key) = key(&tools, req, &snapshot, env, actor) else {
        return build();
    };
    let data = cache.product(key, || {
        let product = build()?;
        serde_json::to_vec(&product).map_err(|e| bundle_error(e.to_string()))
    })?;
    serde_json::from_slice(&data).or_else(|_| build())
}

fn symbol_manifest(
    bundle: &BundleManifest,
    bytecode: &[u8],
    map: &str,
) -> Result<String, BuildError> {
    #[derive(Serialize)]
    struct Symbols<'a> {
        #[serde(flatten)]
        bundle: &'a BundleManifest,
        bytecode_sha256: String,
        source_map_sha256: String,
    }
    let symbols = Symbols {
        bundle,
        bytecode_sha256: sha256_hex(bytecode),
        source_map_sha256: sha256_hex(map.as_bytes()),
    };
    serde_json::to_string_pretty(&symbols)
        .map(|json| format!("{json}\n"))
        .map_err(|e| bundle_error(e.to_string()))
}

fn key(
    tools: &Tools,
    req: &BuildRequest<'_>,
    snapshot: &snapshot::Snapshot,
    env: &PublicEnv,
    actor: bool,
) -> io::Result<[u8; 32]> {
    let mut h = Sha256::new();
    h.update(b"native-typescript-v2");
    h.update(serde_json::to_vec(&(
        env,
        actor,
        req.entry_file,
        req.contract_dts,
        req.expected_sources,
        req.mode
            == BuildMode::Development {
                skip_typecheck: true,
            },
        snapshot.work.allow_ts_extensions,
        req.grants.clock,
        req.grants.timers,
        req.grants.crypto_random,
    ))?);
    for path in [
        env::current_exe()?,
        tools.bundler.clone(),
        tools.checker.clone(),
    ] {
        file(&mut h, &path)?;
    }
    let dir = tools.checker.parent().ok_or(io::ErrorKind::NotFound)?;
    for path in children(dir)? {
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("lib.") && n.ends_with(".d.ts"))
        {
            field(&mut h, path.file_name().unwrap().as_encoded_bytes());
            file(&mut h, &path)?;
        }
    }
    tree(&mut h, snapshot.path(), snapshot.path())?;
    Ok(h.finalize().into())
}

fn field(h: &mut Sha256, b: &[u8]) {
    h.update((b.len() as u64).to_le_bytes());
    h.update(b);
}

fn file(h: &mut Sha256, path: &Path) -> io::Result<()> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    h.update(hash.finalize());
    Ok(())
}

fn children(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    files.sort();
    Ok(files)
}

fn tree(h: &mut Sha256, root: &Path, dir: &Path) -> io::Result<()> {
    for path in children(dir)? {
        let kind = fs::symlink_metadata(&path)?.file_type();
        if kind.is_dir() {
            tree(h, root, &path)?
        } else if kind.is_file() {
            field(
                h,
                path.strip_prefix(root)
                    .unwrap()
                    .as_os_str()
                    .as_encoded_bytes(),
            );
            file(h, &path)?;
        } else {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
