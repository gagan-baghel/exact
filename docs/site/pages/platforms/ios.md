# Develop and build for iOS

Exact builds a native UIKit app for iPhone and iPad. `exact dev ios` runs it in the iOS Simulator while you edit, and `exact build ios` writes an app bundle.

## Install the tools

On a Mac with Apple silicon, follow [Install Exact](../start.md#install-exact), then install Xcode with an iOS Simulator runtime. Add the Rust target for the Simulator from the clone so it matches the pinned Rust version.

```sh
rustup target add aarch64-apple-ios-sim
```

`exact setup` reports `ios ready` when it finds `/Applications/Xcode.app`. It does not check the Simulator runtime. Run `xcrun simctl list devices available` to see which simulators you can use.

## Run the app in the Simulator

```sh
exact dev ios
```

The first run compiles the Simulator host, which can take several minutes. Later runs reuse it. `exact dev ios` then boots a Simulator, installs the app and opens it, and relaunches it after each saved change. It also serves the web build at a local address, as `exact dev` does.

While it runs, press `I` to pick another Simulator, `l` to show the app's logs, `w` to open the web build and `q` to quit. The Simulator you pick is saved in `.exact/simulator` in the app's directory.

The development host cannot do everything a built app can. `exact dev ios` stops with `dev.refused` for features the interactive Simulator host does not link, such as:

- An HTTP data source: `The interactive iOS simulator host cannot send requests for HTTP source`.
- An `app.ts`: the message says that the app's sources `need a data carrier`, or that interactive iOS mode does not yet host app-source carriers.
- App-owned Swift files: `prebuilt iOS development host cannot load app-owned Swift`.
- Gestures, `wakelock`, `scroll-start="end"`, collections or declared game worlds.

For an HTTP data source or an `app.ts`, build a standalone Simulator app from the clone. Install the [TypeScript tools](../start.md#typescript-tools) first if the app uses `app.ts`.

From the root of a fresh clone, prebuild the Simulator catalogue of Rust libraries. The first run can take several minutes.

```sh
cargo run --locked -p exact-apple-tool -- prebuild simulator
```

Then build your app from the same directory. You can reuse the catalogue across apps and edits as long as the Exact libraries and your build environment stay the same.

```sh
cargo run --locked -p exact-apple-tool -- build simulator --app ../my-app/app.contract development
```

If `apple.environment` reports a missing catalogue or a stale stamp, rerun the prebuild before building again. If the prebuild itself reports the same error, move `target/skelios/published/simulator/<hash>` aside and retry both commands. Use the hash after `inputs` in the message.

## App settings

`app.json` sets the app's identity and its iOS settings.

| Key | Sets | Default |
| --- | --- | --- |
| `app.id` | The identity in the compiled plan | Required |
| `host.ios.bundleId` | The bundle identifier for builds and signing | `app.id` |
| `short_name`, then `name` | The name under the icon | The app's name |
| `app.version` | The version | `1.0.0` |
| `host.ios.buildNumber`, then `app.buildNumber` | The build number | `1` |
| `host.ios.minimumOS` | The oldest iOS the app supports | `17.0` |
| `host.ios.deviceFamily` | Array of `iphone`, `ipad` or both (for example `["iphone"]`) | `["iphone", "ipad"]` |

The build derives the app's privacy manifest (`PrivacyInfo.xcprivacy`) from the compiled Contract plan and host APIs. It refuses raw `host.ios.infoPlist` and `host.ios.entitlements` dictionaries: an app asks for access through grants and [packages](../../../@main/modules/AUTHORING.md#ask-for-access) instead.

## Build the app

`exact build ios` stamps the app onto a prebuilt iOS host. When you install Exact from a clone, build that host from the clone and pass it with `--host-pack`. The host matches the clone's commit, so build it again after you update the clone. Run this command in the clone to put the Simulator host beside your app's directory.

```sh
cargo run --locked --release -p exact-apple-tool -- pack-dev-sim ../ios-host-simulator
```

Once the host is ready, switch to the app's directory. Stamp the app onto the host and install it in a running Simulator.

```sh
exact build ios --sdk simulator --host-pack ../ios-host-simulator
xcrun simctl install booted .exact/build/ios/simulator/MyApp.app
xcrun simctl launch booted com.example.myapp
```

Replace `MyApp.app` with the bundle name the build prints and `com.example.myapp` with the bundle identifier (`host.ios.bundleId` or, by default, `app.id`). The prebuilt Simulator host cannot send HTTP requests. For an HTTP data source, [build a standalone Simulator app](#run-the-app-in-the-simulator).

For a device preview archive (`.ipa`), start in the clone on a Mac with Xcode. Pack the device host, then switch to the app directory you [created from Hello](../start.md#create-an-app).

```sh
rustup target add aarch64-apple-ios
cargo run --locked --release -p exact-apple-tool -- pack-dev-device ../ios-host-device
cd ../my-app
exact build ios --profile app-drop --unsigned --host-pack ../ios-host-device
```

This writes the stamped device bundle and `<AppName>.ipa` to `.exact/build/ios/device/`. `--profile app-drop` targets devices (`--sdk device`, the default) and is refused with `--sdk simulator`. Run `exact build ios --profile app-drop --plan --json` to check preview support and inspect blockers without building.

To [sign a development build for your iPhone](../../../@main/modules/AUTHORING.md#sign-a-development-build-for-your-iphone), replace `--profile app-drop --unsigned` with `--sign-identity <fingerprint> --provisioning-profile <path>`. The signed copy goes to `.exact/build/ios/device-signed/`. Physical iPhone verification is pending. Keep `--unsigned` for an external signer.

The prebuilt host cannot take every app: features such as an `app.ts`, custom Swift files, collections, canvas worlds, gestures, `wakelock`, `copyText` or `delivery.json` require a native build. When stamping is refused, `exact build ios` stops with `build.stamp-refused` and names the blockers; run `exact build ios --plan --json` to inspect them in advance.

A stamped app keeps one scene on iPad. When a button calls `openWindow`, the route opens in the current window. To try a second scene in the iPad Simulator, build a standalone `core` app from the root of the clone.

```sh
cargo run --locked -p exact-apple-tool -- build simulator --app ../my-app/app.contract core
```

To package the app for phones, the App Store or EAS Submit, follow [Export a mobile package](../../../@main/toolchain/guides/store.md#prepare-on-a-mac).

## Export a prepared file

`exact check ios` and `exact check macos` both refuse `saveFile` and `showSaveFilePicker`. Contract recognizes `saveFile("export", "app:/data/prepared.zip", "Vocabulary.zip")` as a request to copy an existing file. `showSaveFilePicker` asks only for a destination. Neither command opens a panel or sends a completion event on these hosts. The iOS [file input](../controls.md#which-control-each-host-draws) imports files.

For **Save As**, let an [app-owned module](../../../@main/modules/AUTHORING.md#choose-the-public-interface) keep the prepared ZIP and present the picker. Run `exact module new deck` in the app directory and replace `modules/deck/module.contract` with this declaration.

```contract modules/deck/module.contract
module:
  present exportDeck(suggestedName: string) -> bool
```

Implement `exportDeck` in `modules/deck/ios/Deck.swift` and [build a standalone app](#build-the-app) to include your Swift code. To suggest `Vocabulary.zip`, prepare the file under that name or stage a copy with that name. Pass its local URL to `UIDocumentPickerViewController(forExporting: [url], asCopy: true)`.

Present the picker with [`self.context.present`](../../../@main/modules/AUTHORING.md#build-a-widget) and return its `Bool` result. Keep the delegate alive until the picker replies.

- When [the delegate receives the exported copy’s URL](https://developer.apple.com/documentation/uikit/uidocumentpickerdelegate/documentpicker%28_%3Adidpickdocumentsat%3A%29), call `reply.send(true)`. Only then can you release the prepared file.
- In `documentPickerWasCancelled`, call `reply.send(false)` and keep the ZIP for another try.
- If the provider catches a write error, throw it or call `reply.fail(error)`. Keep the ZIP. UIKit has no separate delegate callback for write errors it handles in the picker.

Use the same `app.contract` on iOS and [macOS](macos.md#export-a-prepared-file). Before the first press, `copied` is `none`. A reply of `false` means the user cancelled. A thrown error sets `failed(copied)`. Both leave the button available for another try.

```contract app.contract
use exportDeck from "local/deck"

component App:
  mutation copied as shape bool
  action save:
    send copied = exportDeck(suggestedName="Vocabulary.zip")
  view:
    column padding=24 gap=12:
      button "Export" press=save disabled=(pending(copied) || (copied ?? false)) testId="export"
      if pending(copied):
        text "Saving…"
      elif failed(copied):
        text "Export failed. Try again."
      elif copied ?? false:
        text "Saved"
      elif copied != none:
        text "Cancelled. Try again."
```

## Foldable layouts

For foldable and dual-screen layouts, read `devicePosture`, `horizontalViewportSegments` and `verticalViewportSegments` from `exactViewport()` and size panes with `env(viewport-segment-* x y)` lengths. The [Duo Lab example](https://github.com/expo/exact/tree/main/apps/duo-lab) exercises side-by-side and stacked pane arrangements on iOS, Android and the web.
