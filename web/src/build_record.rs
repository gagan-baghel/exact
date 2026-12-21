//! An accepted standalone bake's receipt is beside its served directory.
use exact_diag::{ids, Applicability, Diagnostic, Fix};
use exact_session_host::{BuildInput, BuildRecord, BuildStatus, BuildStep};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    time::Instant,
};

pub struct Recording<'a> {
    pub toolchain: &'a str,
    pub previous: Option<&'a Path>,
    /// include private typescript maps in the build result only, outside the publication.
    pub app_source_maps: bool,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Input {
    Text(String),
    Binary(String),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    toolchain: String,
    app: PathBuf,
    directory: Directory,
    build: BuildRecord,
    inputs: BTreeMap<String, Input>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    app_data_wasm_sha256: Option<String>,
    /// Sorted concrete URLs enumerated by `pages="@static"` routes (`LLP 1235` D2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    enumerated_urls: Vec<String>,
    #[serde(skip)]
    started: Option<Instant>,
}

type Directory = crate::assets::FileKey;

fn sidecar(out: &Path, (device, inode, seconds, nanos): Directory) -> PathBuf {
    out.with_file_name(format!(
        ".exact-build-{device:x}-{inode:x}-{seconds:x}-{nanos:x}.json"
    ))
}

fn directory(path: &Path) -> io::Result<Directory> {
    let stamp = crate::assets::Stamp::read(path, true)?;
    if !stamp.is_dir {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    Ok(stamp.key)
}

pub fn refusal(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(ids::SESSION_WHY_UNANSWERED, message)
        .lost("No build record was read.")
        .fix(Fix::command(
            "Bake the original app to a fresh output directory",
            Applicability::None,
            ["exact", "--static-web", "build", "APP", "--out", "DIR"],
        ))
}

fn read(out: &Path, app: Option<&Path>, toolchain: &str) -> Result<Receipt, String> {
    // The output rename commits a staged receipt and its artifacts together.
    let out = out
        .canonicalize()
        .map_err(|_| "The output has no build record")?;
    let actual = directory(&out).map_err(|_| "The output has no build record")?;
    let bytes = fs::read(sidecar(&out, actual)).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "The output has no build record".into(),
        _ => format!("Cannot read the build record: {error}"),
    })?;
    let receipt: Receipt =
        serde_json::from_slice(&bytes).map_err(|_| "The build record is truncated or invalid")?;
    if receipt.toolchain != toolchain {
        return Err("The build record belongs to a different toolchain revision".into());
    }
    if let Some(app) = app {
        if receipt.app
            != app
                .canonicalize()
                .map_err(|_| "Cannot resolve the app directory")?
        {
            return Err("The build record belongs to a different app".into());
        }
    }
    if receipt.directory != actual || Path::new(&receipt.build.target) != out {
        return Err("The build record belongs to a different output directory".into());
    }
    match receipt.build.steps.as_slice() {
        [step] if step.name == "publication" && step.status == BuildStatus::Rebuilt => {}
        _ => {
            return Err("The build record must mark the standalone publication step rebuilt".into())
        }
    }
    Ok(receipt)
}

pub fn why(out: &Path, app: Option<&Path>, toolchain: &str) -> Result<BuildRecord, String> {
    Ok(read(out, app, toolchain)?.build)
}

impl Receipt {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        recording: &Recording<'_>,
        key: &str,
        app: PathBuf,
        inputs: BTreeMap<String, Vec<u8>>,
        assets: &crate::assets::Cache,
        app_data_wasm_sha256: Option<&str>,
        plan: &crate::plan::Plan,
        enumerated_urls: Vec<String>,
    ) -> Result<Self, Box<Diagnostic>> {
        let previous = recording
            .previous
            .map(|out| read(out, Some(&app), recording.toolchain))
            .transpose()
            .map_err(refusal)?;
        if let Some(before) = &previous {
            crate::static_pages::check_url_continuity(
                plan,
                &before.enumerated_urls,
                &enumerated_urls,
            )?;
        }
        let mut inputs: BTreeMap<_, _> = inputs
            .into_iter()
            .map(|(file, bytes)| {
                let input = match String::from_utf8(bytes) {
                    Ok(text) => Input::Text(text),
                    Err(binary) => {
                        Input::Binary(format!("{:x}", Sha256::digest(binary.as_bytes())))
                    }
                };
                (file, input)
            })
            .collect();
        for (name, asset) in assets {
            inputs
                .entry(name.clone())
                .or_insert_with(|| Input::Binary(asset.digest.clone()));
        }
        let mut changed = previous.as_ref().map_or_else(Vec::new, |before| {
            before
                .inputs
                .keys()
                .chain(
                    inputs
                        .keys()
                        .filter(|file| !before.inputs.contains_key(*file)),
                )
                .filter_map(|file| {
                    let old = before.inputs.get(file);
                    let new = inputs.get(file);
                    match (old, new) {
                        (Some(Input::Text(old)), Some(Input::Text(new))) => {
                            BuildInput::changed(file, old, new)
                        }
                        (Some(Input::Text(old)), None) => BuildInput::changed(file, old, ""),
                        _ if old == new => None,
                        _ => Some(BuildInput {
                            file: file.clone(),
                            range: None,
                        }),
                    }
                })
                .collect()
        });
        if previous
            .as_ref()
            .is_some_and(|before| before.app_data_wasm_sha256.as_deref() != app_data_wasm_sha256)
        {
            changed.push(BuildInput {
                file: crate::app_data::WASM_DIGEST.into(),
                range: None,
            });
        }
        Ok(Self {
            toolchain: recording.toolchain.into(),
            app,
            directory: (0, 0, 0, 0),
            build: BuildRecord {
                target: String::new(),
                key: key.into(),
                previous_key: previous.map(|r| r.build.key),
                steps: vec![BuildStep {
                    name: "publication".into(),
                    status: BuildStatus::Rebuilt,
                    inputs: changed,
                    #[cfg(not(target_os = "ios"))]
                    reason: None,
                    #[cfg(not(target_os = "ios"))]
                    elapsed_ms: None,
                }],
                #[cfg(not(target_os = "ios"))]
                publication: None,
            },
            inputs,
            app_data_wasm_sha256: app_data_wasm_sha256.map(str::to_owned),
            enumerated_urls,
            started: Some(Instant::now()),
        })
    }

    pub(crate) fn stage(
        mut self,
        out: &Path,
        stage: &Path,
    ) -> Result<tempfile::TempPath, Box<Diagnostic>> {
        #[cfg(not(target_os = "ios"))]
        if let (Some(started), Some(step)) = (self.started, self.build.steps.first_mut()) {
            step.elapsed_ms = Some(started.elapsed().as_millis() as u64);
        }
        let parent = stage
            .parent()
            .unwrap()
            .canonicalize()
            .map_err(write_refusal)?;
        let out = parent.join(
            out.file_name()
                .ok_or_else(|| write_refusal("missing output name"))?,
        );
        self.build.target = out
            .to_str()
            .ok_or_else(|| write_refusal("use a UTF-8 output path"))?
            .into();
        self.directory = directory(stage).map_err(write_refusal)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(write_refusal)?;
        let mut writer = BufWriter::new(&mut staged);
        serde_json::to_writer(&mut writer, &self).map_err(write_refusal)?;
        writer
            .into_inner()
            .map_err(write_refusal)?
            .flush()
            .map_err(write_refusal)?;
        let sidecar = sidecar(&out, self.directory);
        staged.persist_noclobber(&sidecar).map_err(write_refusal)?;
        tempfile::TempPath::try_from_path(sidecar).map_err(write_refusal)
    }
}

fn write_refusal(error: impl std::fmt::Display) -> Box<Diagnostic> {
    crate::diagnostic::refusal(
        crate::diagnostic::IO,
        format!("Cannot write the build record: {error}"),
        "Choose a fresh output in a writable directory",
    )
    .into()
}
