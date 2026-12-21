//! Native builds compile the hardware tally's HLSL once (LLP 1197 D4).
#[cfg(all(windows, feature = "quads"))]
#[path = "src/win32/compiler.rs"]
mod compiler;

mod manifest;

fn main() {
    manifest::main();
    #[cfg(feature = "sheet")]
    script("sheet", ["tableText"], ["calculate", "sortRows"]);
    #[cfg(feature = "local-chat")]
    script("local-chat", [], ["transcript"]);
    #[cfg(feature = "chat")]
    script("chat", ["conversationText", "embeddedPicture"], ["history"]);
    #[cfg(feature = "files")]
    plain("files");
    #[cfg(feature = "player")]
    plain("player");
    println!("cargo:rustc-check-cfg=cfg(exact_baked_quads)");
    println!("cargo:rerun-if-changed=src/win32/quads.hlsl");
    #[cfg(all(windows, feature = "quads"))]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let (vertex, pixel) = compiler::programs().expect("compile the Win32 tally shaders");
        std::fs::write(out.join("vertex.dxbc"), vertex).expect("write the vertex shader");
        std::fs::write(out.join("pixel.dxbc"), pixel).expect("write the pixel shader");
        println!("cargo:rustc-cfg=exact_baked_quads");
    }
}

#[cfg(any(feature = "files", feature = "player"))]
fn plain(name: &str) {
    let path = format!("../../apps/{name}/app.contract");
    println!("cargo:rerun-if-changed={path}");
    let source = std::fs::read_to_string(path).expect("read Contract");
    let plan = contract::compile(&source).expect("compile Contract");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join(format!("{name}.plan")), plan.encode()).expect("write plan");
}

#[cfg(feature = "script-file")]
fn script<const N: usize, const E: usize>(name: &str, native: [&str; N], exports: [&str; E]) {
    let dir = format!("../../apps/{name}");
    use exact_js_ts_build::{app_bytecode, BuildMode};
    use std::{fs, path::Path};
    println!("cargo:rerun-if-changed={dir}");
    println!("cargo:rerun-if-env-changed=EXACT_TS_TOOLS_DIR");
    let input = Path::new(&dir);
    let text = fs::read_to_string(input.join("app.contract")).expect("read Contract");
    let plan = std::sync::Arc::new(contract::compile(&text).expect("compile Contract"));
    #[cfg(feature = "local-chat")]
    if name == "local-chat" {
        let manifest = fs::read_to_string(input.join("app.json")).expect("read app.json");
        exact_core_link::PostStream::from_manifest(&plan, &manifest)
            .expect("check app.json")
            .expect("declare the Local Chat POST stream");
    }
    let types = contract::typescript_exporting(&plan, None, &native.map(String::from))
        .expect("generate declarations");
    let exports = exports.map(String::from);
    let code = app_bytecode(input, &types, &exports, BuildMode::Release).expect("build app.ts");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(out.join(format!("{name}.plan")), plan.encode()).expect("write plan");
    fs::write(out.join(format!("{name}.ibc")), code).expect("write bytecode");
}
