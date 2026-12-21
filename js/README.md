- Exact 3 runs TypeScript and JavaScript app logic on `ibex3` behind `js/api` (`js/ibex`, `js/ibex-compile`, `js/ts-build`, `js/admit`, `js/value`, `js/intl*`, LLP 1208).
- The standalone `js/test262` harness runs Test262 against `ibex3` (`cargo run --manifest-path js/test262/Cargo.toml --release --bin test262-ibex3 -- run`).
- The earlier LLP 1189 custom VM prototype (`js/vm`, `js/builtins`, `js/syntax`, `js/compile`, `js/bridge`, `js/conformance`, `js/bench`) and the W3 interim QuickJS-NG engine (`js/runtime`) were retired; the pinned SDK matrix fixtures live in `js/ibex/sdk-matrix/`.

## Private TypeScript source maps

From the repository root with matching TypeScript tools, build the
process identity example into a fresh directory.

```sh
symbols=$(mktemp -d)
contract build apps/process-identity/app.contract --target android --map -o "$symbols/app.plan"
```

Either `--map` or `--map-detail` keeps a version 3 `app.bundle.mjs.map`
beside the bundle. Archive it with `app.bundle.json` and the corresponding
source revision outside the app. Use a separate directory for each build
because the TypeScript files have fixed names.

Before looking up a frame offline, match the bundle, bytecode and map to
`bundle_sha256`, `bytecode_sha256` and `source_map_sha256` in the manifest.
The map omits source text and leaves rewritten lines unmapped. A subsequent
TypeScript build without maps removes the previous map from the output directory.
See the [web build reference](../web/REFERENCE.md#private-typescript-source-maps)
for browser frames.
