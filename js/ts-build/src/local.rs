//! TypeScript bindings in the private build snapshot. A type-only import
//! needs the declarations without linking an adapter or a runtime hook.

use crate::{bundle_error, BuildError};
use exact_module_schema::{local, FieldDecl, TypeRef};
use std::fmt::Write;
use std::fs;
use std::path::Path;

mod bytes;

const BRIDGE: &str = "node_modules/local/_bridge.ts";
pub(super) const REEXPORT: &str = "\nexport { __exactLocalPump } from 'local/_bridge';\n";

pub(super) fn binding(path: &str) -> bool {
    path != BRIDGE && path.starts_with("node_modules/local/")
}

pub(super) fn enabled(stage: &Path) -> bool {
    stage.join(BRIDGE).is_file()
}

pub(super) fn stage(app: &Path, stage: &Path, id: &str, runtime: bool) -> Result<(), BuildError> {
    let schema = local::interface(app, id).map_err(bundle_error)?;
    let dir = stage.join("node_modules/local");
    fs::create_dir_all(&dir)?;
    let mut text = String::new();
    if runtime {
        fs::write(stage.join(BRIDGE), BRIDGE_TS)?;
        text.push_str("import {invoke as $invoke} from './_bridge';\n");
    }
    for shape in &schema.shapes {
        writeln!(
            text,
            "export interface {} {{ {} }}",
            shape.name,
            fields(&shape.fields)
        )
        .unwrap();
    }
    for e in &schema.enums {
        let members = e
            .members
            .iter()
            .map(|m| format!("{m:?}"))
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(text, "export type {} = {members};", e.name).unwrap();
    }
    if runtime {
        let mut codec = bytes::Conversions::new(&schema);
        for op in &schema.operations {
            let args = if op.args.is_empty() {
                String::new()
            } else {
                format!("options: {{ {} }}", fields(&op.args))
            };
            let name = &op.name;
            let reply = ty(&op.result);
            let options = codec.args(&op.args);
            let body = codec.reply(&op.result, format!("$invoke('{id}#{name}',{options})"));
            writeln!(
                text,
                "export function {name}({args}): Promise<{reply}> {{ return {body}; }}"
            )
            .unwrap();
        }
        codec.emit(&schema, &mut text);
    }
    fs::write(stage.join(format!("node_modules/{id}.ts")), text)?;
    Ok(())
}

fn fields(args: &[FieldDecl]) -> String {
    args.iter()
        .map(|f| {
            format!(
                "{}{}: {}",
                f.name,
                if f.optional { "?" } else { "" },
                ty(&f.ty)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn ty(t: &TypeRef) -> String {
    match t {
        TypeRef::Unit => "void".into(),
        TypeRef::Bool => "boolean".into(),
        TypeRef::Int { .. } | TypeRef::Float { .. } | TypeRef::Handle { .. } => "number".into(),
        TypeRef::String { .. } => "string".into(),
        TypeRef::Bytes { .. } => "Uint8Array".into(),
        TypeRef::Option { inner } => format!("{} | null", ty(inner)),
        TypeRef::List { item, .. } => format!("Array<{}>", ty(item)),
        TypeRef::Named { name } => name.clone(),
    }
}

// This module lives in the call's realm. The carrier pumps only when the
// exported promise is pending and parks that realm between completions.
const BRIDGE_TS: &str = r#"
declare function __exact_turn_host(op:string, text:string): string;
const pending = new Map<string, [(v:any)=>void, (error:Error)=>void]>();
export function invoke(op:string, args:unknown):Promise<any> {
    return new Promise((resolve,reject) => {
        const id=__exact_turn_host(op,JSON.stringify(args));
        pending.set(id,[resolve,reject]);
    });
}
export function __exactLocalPump():boolean {
    const result=__exact_turn_host("poll","");
    if (!result) return false;
    const split=result.indexOf(":");
    const id=result.slice(0,split);
    const pair=pending.get(id)!;
    pending.delete(id);
    const payload=result.slice(split+2);
    if(result.charAt(split+1)=="+") pair[0](JSON.parse(payload));
    else pair[1](new Error(payload));
    return true;
}
"#;

/// Bind a graph of admitted browser modules to a particular app root.
/// The generated module factory closes over its host when the root loads the
/// app. Multiple roots may import the same hashed asset concurrently.
pub fn bundle_local_esm(
    req: &crate::BuildRequest<'_>,
    modules: &[&str],
    maps: Option<&mut Vec<crate::SourceMap>>,
) -> Result<String, BuildError> {
    let tools = crate::Tools::resolve()?;
    let mut snapshot = crate::snapshot::copy(req)?;
    let stage = crate::web::check_snapshot(&tools, req, &mut snapshot, None)?;
    // Only bundle the modules the browser compiler has admitted and linked.
    let linked = tempfile::tempdir_in(&stage)?;
    for (i, js) in modules.iter().enumerate() {
        let path = linked.path().join(format!("m{i}.mjs"));
        if let Some(inputs) = &maps {
            let map = inputs
                .get(i)
                .ok_or_else(|| bundle_error("missing browser input map"))?;
            crate::maps::stage(&path, js, map)?;
        } else {
            fs::write(path, js)?;
        }
    }
    fs::write(
        stage.join(BRIDGE),
        r##"
export function invoke(op:string,args:unknown) {
    const i=op.indexOf("#");
    return __exactNativeCall(op.slice(0,i),op.slice(i+1),args);
}
"##,
    )?;
    let mut command = std::process::Command::new(tools.bundler());
    if maps.is_some() {
        command.args([
            "--sourcemap=external",
            "--sources-content=false",
            "--outfile=app.mjs",
        ]);
    }
    let out = command
        .current_dir(linked.path())
        .args([
            "./m0.mjs",
            "--bundle",
            "--global-name=__exactApp",
            "--format=iife",
            "--minify",
            "--platform=browser",
            "--target=es2020",
            "--tsconfig-raw={}",
        ])
        .env_remove("NODE_PATH")
        .output()?;
    if !out.status.success() {
        return Err(bundle_error(String::from_utf8_lossy(&out.stderr).trim()));
    }
    let bundle = if let Some(inputs) = maps {
        crate::maps::compose(&linked.path().join("app.mjs.map"), inputs, false)?;
        fs::read_to_string(linked.path().join("app.mjs"))?
    } else {
        String::from_utf8(out.stdout).map_err(|e| bundle_error(e.to_string()))?
    };
    Ok(format!(
        "export function bind(__exactNativeCall){{\n{bundle}\nreturn __exactApp;\n}}\n"
    ))
}
