//! Run document bindings and packaged TypeScript on one window's worker.
use exact_plan::{Plan, Value};
#[cfg(feature = "embedded-pictures")]
use exact_windows::PicturePreview;
use exact_windows::{Answer, Calls, Script, Sources};
#[cfg(any(windows, test))]
use std::path::PathBuf;

pub trait Snapshot: Send + 'static {
    fn value(&self) -> Value;
}

impl Snapshot for String {
    fn value(&self) -> Value {
        Value::str(self)
    }
}

pub struct Document {
    script: Script,
    #[cfg(feature = "embedded-pictures")]
    pictures: Option<PicturePreview>,
}

impl Document {
    pub fn new(plan: &Plan, input: impl Snapshot) -> Result<Self, String> {
        let native = Self::NAMES
            .iter()
            .filter(|&&s| s == super::INPUT || s == "embeddedPicture")
            .map(|&s| String::from(s))
            .collect();
        #[cfg(feature = "embedded-pictures")]
        let pictures = Self::NAMES
            .contains(&"embeddedPicture")
            .then(PicturePreview::default);
        #[cfg(feature = "embedded-pictures")]
        let slot = pictures.clone();
        let script = Script::with_native(
            plan,
            super::MODULE.to_vec(),
            native,
            move |name, args| match (name, args) {
                (super::INPUT, []) => Ok(input.value()),
                #[cfg(feature = "embedded-pictures")]
                ("embeddedPicture", [data]) => slot
                    .as_ref()
                    .ok_or("No picture preview")?
                    .embedded(data.as_str().ok_or("Expected a base64 string")?),
                _ => Err("Unknown document request.".into()),
            },
        )?;
        Ok(Self {
            script,
            #[cfg(feature = "embedded-pictures")]
            pictures,
        })
    }
}

impl Sources for Document {
    #[cfg(feature = "paired-arrows")]
    const ROOT_GRID: Option<&'static str> = super::ROOT_GRID;
    const TEXT_EXPORT: bool = true;
    const SINGLE_INPUT: bool = true;
    const NAMES: &'static [&'static str] = super::SOURCES;
    const MANIFEST: Option<&'static str> = Some(super::MANIFEST);
    #[cfg(feature = "embedded-pictures")]
    fn preview(&self) -> Option<&PicturePreview> {
        self.pictures.as_ref()
    }
}

impl Calls for Document {
    fn call(&mut self, name: &str, args: &[Value], answer: Answer) {
        self.script.call(name, args, answer);
    }
}

#[cfg(windows)]
pub fn launch_path(title: &str, filter: (&str, &str)) -> Result<Option<PathBuf>, String> {
    one_path(std::env::args_os().skip(1).map(PathBuf::from), || {
        exact_windows::choose_file(title, filter).map_err(|e| e.to_string())
    })
}

#[cfg(any(windows, test))]
pub fn one_path(
    mut args: impl Iterator<Item = PathBuf>,
    choose: impl FnOnce() -> Result<Option<PathBuf>, String>,
) -> Result<Option<PathBuf>, String> {
    let Some(path) = args.next() else {
        return choose();
    };
    if args.next().is_some() {
        return Err("Open one file at a time.".into());
    }
    Ok(Some(path))
}
