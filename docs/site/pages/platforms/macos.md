# Develop and build for macOS

Exact builds a native AppKit app for Macs with Apple silicon. `exact dev macos` runs it while you edit, and `exact build macos` writes an app bundle.

## Install the tools

On a Mac with Apple silicon, follow [Install Exact](../start.md#install-exact) and install Xcode. An app with an `app.ts` also needs the [TypeScript tools](../start.md#typescript-tools).

`exact setup` and `exact build macos` look for Xcode's macOS SDK in the selected developer directory. Run `xcode-select -p` to see which directory is active. If it prints `/Library/Developer/CommandLineTools`, setup reports `macos unavailable` and names that directory, even if Xcode is installed.

To select Xcode for one command, prefix it with `DEVELOPER_DIR`. Use the same prefix when you run `exact build macos`.

```sh
DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer exact setup
```

To make Xcode the system default, run the following command. A nonempty `DEVELOPER_DIR` overrides this default.

```sh
sudo xcode-select -s /Applications/Xcode.app
```

`exact setup` reports `macos ready` when it finds Xcode's macOS SDK in the selected directory.

## Run the app

```sh
exact dev macos
```

The first run can take a few minutes to compile a development host. Exact reuses a compatible host across apps. Run `exact why macos/publication` in the app directory to see what the last build reused.

The app opens in its own window and relaunches after each saved change. The keys from [Run the app](../start.md#run-the-app) work here too. Press `w` to serve the web build or `i` to add the iOS Simulator.

The development copy keeps its data where the built app does, in `$HOME/Library/Application Support/<app.id>`.

## Window and system version

In `app.json`, set `width` and `height` under `host.macos.window` to choose the main window's opening content size in points. The main window and windows opened by name share `minWidth` and `minHeight`. In this example, each window leaves at least 320 by 420 points for content below the title bar.

Set the oldest macOS the app supports in `host.macos.minimumOS`. The default is macOS 14.0.

```json
{
  "host": {
    "macos": {
      "minimumOS": "14.0",
      "window": { "width": 402, "height": 700, "minWidth": 320, "minHeight": 420 }
    }
  }
}
```

## Build the app

```sh
exact build macos
```

The build writes an ad hoc signed app bundle, `.exact/build/macos/<name>.app`, which runs on the Mac that built it.

To share the app, build a release signed with a Developer ID and notarize it:

```sh
exact build macos --release --profile direct --dmg \
  --sign-identity "Developer ID Application: Example (TEAMID)" \
  --notary-profile example-notary
```

`--release` adds a zip of the debug symbols. `--dmg` also writes a disk image. `--notary-profile` names a profile that `xcrun notarytool store-credentials` saved in your Keychain: the build submits the app to Apple, waits and staples the ticket. `--dmg`, `--sign-identity` and `--notary-profile` need `--release`.

## Wait for a control in a background probe

If a native view mounts a button after a callback, wait for its `testId` before pressing it. This example gives the `Step` button up to two seconds to appear.

```sh
report=$(mktemp)
.exact/build/macos/Probe.app/Contents/MacOS/Probe \
  --exact-background --exact-probe "$report" --exact-exit-after-probe \
  --exact-script 'press:playtest;wait-for:Step:2000;press:Step'
```

`wait-for:<testId>:<milliseconds>` uses the same lookup as `press` and continues immediately if the target is mounted. Supply a whole number from 1 to 5000. A missing target name or invalid deadline puts the step in `script.missed` without waiting.

On timeout, the probe adds the step to `script.missed` and records the target and elapsed time in `script.timeouts`, for example `[{"test_id":"Step","waited_ms":2000}]`. The remaining steps still run. Check the report for the final state. A plain `press` tries once. If the button is mounted but disabled, the probe lists the refused press in `script.missed`. A fixed `wait:250` always waits for the full 250 milliseconds.

The app can exit successfully after missing a step. For this three-step script, check that all three steps ran, none missed and pressing **Step** changed the label to **Resume**.

```sh
REPORT="$report" bun -e '
  const { script, texts } = await Bun.file(Bun.env.REPORT).json();
  if (script.steps !== 3 || script.missed.length || !texts.includes("Resume")) {
    console.error({ script, texts });
    process.exit(1);
  }
'
```

## Export a prepared file

`exact check macos` refuses both `saveFile` (copy an existing file) and `showSaveFilePicker` (choose a destination). For **Save As**, use the [deck module and Contract button](ios.md#export-a-prepared-file) and implement `exportDeck` in `modules/deck/macos/Deck.swift`.

Use `self.context.present` to [show an `NSSavePanel` as a sheet](https://developer.apple.com/documentation/appkit/nssavepanel/beginsheetmodal%28for%3Acompletionhandler%3A%29) on the active window. Set `nameFieldStringValue` to `args.suggestedName` before presenting the sheet.

A response of `.OK` confirms only the destination. Copy the ZIP to `panel.url` off the main thread and wait for the write to finish before returning `true` and releasing the prepared file.

Return `false` on `.cancel`. If the destination is missing or the write fails, throw an error so Contract sees `failed(copied)`. Keep the prepared ZIP in both cases so the user can retry.

## Known limits

- Only Macs with Apple silicon. There is no Intel build.
- Keyframe animations support `opacity`, `translate` and rotation about the z axis (`rotate`) with fixed timing choices. `exact check macos` refuses other tracks, such as `scale`.
- `exact check macos` refuses tactile press feedback (`-exact-press-opacity` or `:active` scale, opacity or background).
- Unsupported `input` types, AppKit roles outside the presented set and non-planar (x/y) rotations are also refused by `exact check macos`.
