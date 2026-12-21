#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

use exact_plan::{Plan, Value};
use std::path::Path;

#[cfg(test)]
#[path = "../tests/sheet/app.rs"]
mod tests;

fn plan() -> Result<Plan, String> {
    Plan::decode(include_bytes!(concat!(env!("OUT_DIR"), "/sheet.plan")))
        .map_err(|e| format!("Cannot load Sheet: {e:?}"))
}

#[path = "../script_file.rs"]
mod file;
type Table = file::Document;

const ROOT_GRID: Option<&str> = Some("selection");
const INPUT: &str = "tableText";
const EXPORT: &str = "calculate";
const SOURCES: &[&str] = &[EXPORT, "sortRows", INPUT];
const MANIFEST: &str = include_str!("../../../apps/sheet/app.json");
const MODULE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sheet.ibc"));

struct Source {
    text: String,
    csv: bool,
}

impl file::Snapshot for Source {
    fn value(&self) -> Value {
        Value::record(vec![Value::str(&self.text), Value::Bool(self.csv)])
    }
}

fn read(path: &Path) -> Result<Source, String> {
    let ext = path.extension().unwrap_or_default();
    let csv = ext.eq_ignore_ascii_case("csv");
    if !csv && !ext.eq_ignore_ascii_case("tsv") {
        return Err("Choose a .tsv or .csv file.".into());
    }
    let bytes = exact_windows::snapshot(path, 64 * 1024, "Open a table of at most 64 KiB.")?;
    let text = String::from_utf8(bytes).map_err(|_| "Save the table as UTF-8.")?;
    Ok(Source { text, csv })
}

#[cfg(windows)]
fn launch() -> Result<(), String> {
    let Some(path) = file::launch_path("Open a table", ("Tables", "*.tsv;*.csv"))? else {
        return Ok(());
    };
    let source = read(&path)?;
    let plan = plan()?;
    let calls = Table::new(&plan, source)?;
    exact_windows::run_with_calls(plan, calls)
}

#[cfg(windows)]
fn main() -> Result<(), String> {
    exact_windows::run_desktop("Sheet", launch)
}

#[cfg(not(windows))]
fn main() -> Result<(), String> {
    Err("Run Sheet on Windows.".into())
}
