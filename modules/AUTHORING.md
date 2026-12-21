<!-- Published on exact.expo.dev. Keep contributor notes, LLPs, and checklists in README.md or issues/. -->

# Build an app-owned module

Check the [standard packages](PACKAGES.md) and the [built-in
features](BUILTINS.md) first. Build an app-owned module for a platform
feature that they do not cover.

Start in an app directory with an `app.json` and an `app.contract`. Run
`exact module new meter`. This adds `local/meter` to `packages` and writes
a small provider for each of web, iOS, Android and macOS. Run the command
once. Edit the files it created directly.

```text
modules/meter/
  module.contract
  web/index.mjs
  ios/Meter.swift
  android/Meter.kt
  macos/Meter.swift
```

The generated declaration exports `async read() -> string`. The starter
returns `"ready"`. To see it on screen, use this component in a test app.

```text
use read from "local/meter"

component App:
  state status = "Waiting"
  mutation answer as shape string then display
  action start:
    send answer = read()
  action display:
    match answer:
      some(value):
        status = value
      none:
        status = "Read failed"
  view:
    column:
      button "Read" press=start
      text (failed(answer) ? "Read failed" : status)
```

From the app directory, run `exact check app.contract`, then
`exact module inspect ios`. Use `android`, `macos` or `web` to inspect
the corresponding target. Press Read to see the result. A missing implementation on a selected host
is a build error. Check `failed(answer)` to display a refused request.
The mutation's `then` action runs on a successful reply.

Use lowercase words separated by hyphens for the slug.
Keep the directory under the app root. Provider files must be regular files.

## Install a device module

Run `exact module install camera` from the app directory. Replace `camera`
with another name from the table for each feature you need. The command
writes the provider under `modules/` and adds its `local/` import to
`packages`. Commit the files with your app. Installation leaves permission
decisions to you. Put each grant in `grants` and give each Apple purpose
key a sentence in `apple.permissions` explaining how the app uses the data.

| Name | Hosts | Grants | Apple purpose keys |
| --- | --- | --- | --- |
| `camera` | iOS, macOS, web | `media.camera` | `NSCameraUsageDescription` |
| `contacts` | iOS, macOS | `contacts.read` | `NSContactsUsageDescription` |
| `reminders` | iOS 17+, macOS 14+ | `reminders.write` | `NSRemindersFullAccessUsageDescription` |
| `scanner` | iOS, macOS | None for image bytes | None |
| `speech` | iOS, macOS | `speech.recognize`, `media.microphone` | `NSSpeechRecognitionUsageDescription`, `NSMicrophoneUsageDescription` |

Import the members you use, for example
`use { requestCamera, camera-preview } from "local/camera"`.
Start permission requests from a button press. Show a fallback when the
call fails or the user declines.

- Mount `camera-preview(width="100%", height=160, unavailable=onError)`
  after `requestCamera()` returns true. The error action takes a string.
  Removing the view stops the live feed. On the web use HTTPS or localhost.
- `findContacts(query="Lin")` returns up to 50 matching `AddressEntry`
  values with an identifier, name, first phone number and first email.
  An absent phone number or address is an empty string.
- `addReminder(title="Read", timeZone="America/Los_Angeles", year=2028, month=2, day=29, hour=16, minute=30)`
  saves an alarm on the default list and returns its identifier. Use a
  named time zone. A local time skipped by a clock change fails.
- `startListening(locale="en-US")` needs on-device recognition for that
  locale. If it returns true, use `stopListening()` to release the microphone
  and read the latest transcript. The last phrase can still be partial.

Run `exact check ios` or the corresponding host check, then rebuild the
app. Exercise the prompt and denial paths on a device with the hardware
you plan to use.

## Port a label scanner

Run `exact module install scanner`. If your old app passed a label photo
to a server, keep the existing image picker and pass its encoded JPEG
or PNG bytes to the new source instead. The scanner uses Apple Vision
on the device. It never asks for camera access. Capture needs its own
permission.

```ts
import { readBarcodes, recognizeText } from "local/scanner";

export async function label(image: Uint8Array): Promise<string> {
  const values = await readBarcodes({ image });
  if (values.length > 0) return values[0];
  return (await recognizeText({ image })).join(" ");
}
```

Each call processes the first image with its orientation applied and
limits the longer side to 4,096 pixels. No matches produce an empty
array. An unreadable image fails the call. Display the result for review
before saving it. To customize recognition, edit
`modules/scanner/apple/Provider.swift` and rebuild the app. For example,
turn on `usesLanguageCorrection` for prose. Keep it off for serial numbers.

## Keep files between launches

For named TypeScript sources on iOS, macOS and Android, run
`exact module install storage` and add `"storage.files"` to the
`grants` array in `app.json`. Use the generated imports from `app.ts`.

```ts
import { listFiles, readFile, writeFile, removeFile } from "local/storage";

export async function enqueue(chunk: Uint8Array): Promise<number> {
  await writeFile({ name: "outbox", cache: false, data: chunk, append: true });
  const pending = await readFile({ name: "outbox", cache: false });
  return pending.length;
}
```

Use `cache: false` for a durable queue or a picture the user saved.
With `cache: true`, the system may reclaim space. A write replaces the
file atomically. Setting `append: true` preserves existing bytes under
the same lock. Supply your own record separators. For large queues,
write each item under a unique name and list them with
`await listFiles({ cache: false })`. A missing file fails a read.
`await removeFile({ name: "outbox", cache: false })` returns false
when the file was already absent.

A name has 1 to 191 ASCII letters, digits, hyphens, underscores or dots.
Start with a character other than a dot. Ordinary apps share one directory
across logins. Keep credentials in the account host.

### Files for a signed-in account on iOS

In a standalone app with `partition account keep-sealed`, install storage
and declare the same grant. Call the functions above from `app.ts` after
sign-in. The host selects a directory for the current account. Signing out
closes it and rejects pending operations from that login. Files stay on
the device and reopen when the same account signs in again. A signed-out
operation fails. Remove files before sign-out if the app must delete them.

The account worker implements the standard `local/storage` interface.
It uses separate `Files` and `FileCache` directories inside the partition.
It does not run changes to the installed Swift provider or import files
from the app-wide directory. Keep other local modules out of this product.

### Import Exact 2 files on Apple platforms

This example migrates two required files on an in-place upgrade with
the same bundle ID and container. Quit other writers, including
extensions. In the installed `modules/storage/apple/Provider.swift`,
insert the following just before `return try files.locked(use)`.
Set the list to your app's durable keys. Check the old app's configured
data directory if it used a shared app group or a custom root.

```swift
if !cache {
  let previous = base.appendingPathComponent("exact")
    .appendingPathComponent(id).appendingPathComponent("data")
  if FileManager.default.fileExists(atPath: previous.path) {
    _ = try files.importIfAbsent(from: previous, keys: ["queue", "photo.jpg"])
  }
}
```

The example reads the default Exact 2 `storage.fs.directories.data`
under Application Support. It copies flat files into a sibling staging
directory and compares each copy byte for byte. An exclusive rename
makes the whole set visible at once. If any required key is missing,
unreadable or a symbolic link, the operation fails before activation.
Surface that error and retry after repair. Creating the destination
first, even by listing files, would skip the migration.

The helper leaves the original directory intact. Once the new store
exists it never overwrites it. Test upgrading a copy, writing another
queue item and reopening the app. Verify that both items and the saved
photo survive before retiring the old files. A reinstall that removes
the old sandbox needs an export or backup.

## Tell a refresh from a relaunch

If your app saves a marker to detect an interrupted run, save the process
identifier with it. A refresh can start a new runtime in the same process.
Checking the marker alone can make the refresh look like a crash.

The [example screen](../apps/process-identity/app.contract) reads an
identifier on startup and when you press **Read again**. Copy
[the module](../apps/process-identity/modules/diagnostics/) into your
app's `modules/` directory and add `local/diagnostics` to `packages`
in [app.json](../apps/process-identity/app.json). In
[app.ts](../apps/process-identity/app.ts), await the operation each time
you check the marker.

```ts
import { processIdentity } from "local/diagnostics";

export async function readHost(): Promise<string> {
  return await processIdentity();
}
```

Keep one immutable random string in the app's native code. Use a
`static let` in [Swift](../apps/process-identity/modules/diagnostics/apple/Diagnostics.swift)
on iOS and macOS or a top-level `val` in
[Kotlin](../apps/process-identity/modules/diagnostics/android/Diagnostics.kt)
on Android. Storing the value on the module instance gives each session
its own identifier. Creating it in `app.ts` can give you a new value
on the next call.

Compare the strings only for equality. A match means the process survived,
even if the app runtime restarted. Stop the app and launch it again to
see a new value. A different value alone cannot tell you why the previous
process ended. If the read fails, leave the result unknown.

On the [web](../apps/process-identity/modules/diagnostics/web/index.mjs),
the value lasts for one document load. Serve the example over HTTPS or
localhost. Reloading the page changes the value even when the browser
process survives.

## Choose the public interface

Edit `module.contract`. Each package has one public surface. Scope it to
the permissions and dependencies you want to include together. For example,
a decoder that reads bytes and a scanner that uses a camera can share
a record type while shipping independently.

```text
type Reading = {
  value: string,
}

module:
  async describe(label: string) -> Reading
  value ready: boolean
  stream samples: string lossless(8)
  view meter-view:
    prop label: string
    event changed(value: string)
    command focus() once
```

A declaration describes all the members the provider must implement.
Keep helper functions private. Import a shared record with
`use Reading from "local/meter"` in another declaration. Both packages
must be listed. An import used only for its type brings in no provider.

- Use `async` for a single result. A Contract action can send the call
  to a mutation. For a snapshot read on screen entry, declare a published value.
- Use `present` in place of `async` for foreground UI. Initiate the call
  from a user action. Handle busy, denied and cancelled results.
- Read a published value or a stream as a Contract resource, for example
  `resource last = samples() when shown as shape string else empty()`.
  Closing the gate retires the request. Stop the producer on cancellation.
  An adapter for a push API must bound its own buffering and honor the
  declared delivery policy. Choose `latest-value`, `lossless(n)` or
  `loss-tolerant(n)`. Use a lossless source when every sample matters.
- A view has typed props, events with zero or one payload, and commands.
  Give each command target a stable, unique `id`. Call
  `meter-view.focus(target="first")` from an action after mounting
  `meter-view id="first" label="Meter" height=60`. The view owns cleanup.
  Commands targeting a hidden or retired instance can fail.

TypeScript can await an operation from an async function in `app.ts`.
To use the example declaration, import
`import { describe as describeMeter } from "local/meter"` and call
`await describeMeter({ label: "A" })`. Use `Uint8Array` for bytes.
Keep subscriptions, published values and view bindings in Contract.

In `exact test`, set up a reply before the step that makes `app.ts` call
a local module operation. For the starter's `read`, add
`answer call "read" with "A"`. This answers every call to `read` in the
test until you replace the reply. To fail one call, use
`fail call "read" as unavailable times 1`.

Use the declared operation name even if `app.ts` imports it under an
alias. If two modules export the same name, use the distinct name shown
in each `No double for` message. An unanswered call fails the test, even
when the `app.ts` function catches the rejection, wins a race without it
or does not await it.

To share state across calls on iOS, see [Keep a client for one iOS session](https://exact.expo.dev/docs/learn/typescript#keep-a-client-for-one-ios-session).

## Cancel a thumbnail read when its key changes

On iOS and macOS, key the row by photo ID and the read by size and URL.
Resizing the window can then request a new thumbnail without replacing
the row.

Declare one operation in `modules/thumbnail/module.contract` and add
`"local/thumbnail"` to `packages` in `app.json`.

```text
module:
  async dimensions(url: string, size: number) -> string
```

A direct Contract call to this `async` operation needs a mutation. To
use it as a read, expose a named source in `app.ts`.

```ts
import { dimensions } from "local/thumbnail";

export async function readSize(url: string, size: number): Promise<string> {
  return await dimensions({ url, size });
}
```

In `app.contract`, declare the resource over `photos` in the root component.
A component inside a `for` row cannot own this request. Changing a `task`
key restarts its timer. It leaves any call the action already sent in flight.

```contract
type Window = {
  width: number,
}

type Photo = {
  id: number,
  url: string,
}

component App:
  state photos: Photo[2] = [Photo(id=1, url="a.jpg"), Photo(id=2, url="b.jpg")]
  resource window = exactViewport() as shape Window
  derive size = window.width < 600 ? 64 : 128
  resource labels = readSize(p.url, size) for p in photos key=`${size}:${p.url}` as shape string
  action remove(id: number):
    photos = photos.filter(p => p.id != id)
  view:
    column:
      for p, i in photos key=p.id:
        row gap=12 align-items="center":
          text p.url
          text (match labels.at(i) { case some(label) => label, case none => "" })
          button "Remove" press=remove(p.id) testId=`remove-${p.id}`
      if failed(labels):
        text "Could not read a thumbnail"
```

`labels` follows the order of `photos`, even when replies arrive out of
order. Rows with the same URL and size share a read. Removing the last
photo with that key retires its request. Scrolling the row out of view
leaves it in `photos`, so the read continues.

In `modules/thumbnail/apple/Thumbnail.swift`, supply your own async
`readThumbnailSize(url:size:)` helper. Have it resolve the relative URL,
decode off the main actor and return a label such as `64 × 48`.

```swift
import ExactAppModules
import struct ExactModules.CallContext

final class ThumbnailModule: ExactModule {
  func dimensions(
    context: CallContext, args: LocalThumbnail_DimensionsArgs
  ) async throws -> String {
    try Task.checkCancellation()
    let label = try await readThumbnailSize(url: args.url, size: args.size)
    try Task.checkCancellation()
    return label
  }
}
```

Shrink the window from 900 to 480 points. When Exact commits the change,
it retires the 128-pixel requests and asks for 64-pixel thumbnails.
The Apple host calls `cancel()` on each old Swift task still running
when it receives the notice. Cancellation is cooperative. The reader
can stop early or finish anyway. If it returns after cancellation,
the second `Task.checkCancellation()` throws.

Return the label to Exact and let Contract display it. The host discards
a cancelled task's result. Even if the reply races ahead of the host's
cancellation notice, the engine rejects replies to retired requests.
A late 128-pixel answer cannot overwrite the 64-pixel label.

## Implement the same member on each host

The [Shop example](../apps/shop/modules/) contains complete providers
for a reusable input and the operation that normalizes its text. The
[screen](../apps/shop/app.contract) imports them as follows.

```text
use normalize as normalizeItemCode from "local/item-code"
use item-entry from "local/item-entry"
```

When the input emits `entered`, the screen sends
`normalizeItemCode(value=value)` to its `itemCode` mutation. Only a
successful reply updates the query. The text field and service can be
replaced separately.

A Contract source in an installed package can import the same
`local/<slug>` providers. Each app that uses the package resolves the
import against its own `packages` list in `app.json` and its own
`modules/<slug>/` directory.

| Host | Provider entry | Libraries and resources |
|---|---|---|
| Web | Export operations from one `web/index.mjs`, `index.js` or `index.ts`. Each receives an options object and a context with an abort signal. Export `implementation(context)` for per-session state. | Use statically resolvable imports within the app. The publisher bundles lazy imports into the same content-addressed module. A second output such as an extracted CSS file requires separate packaging. |
| iOS and macOS | Put shared Swift in `apple/`, and platform-specific files in `ios/` or `macos/`. Give each selected file a distinct name. Import `ExactAppModules`, subclass `ExactModule` and implement the generated method signature. An operation named after a Swift keyword keeps its name, written in backticks, as in `` func `import`(context: CallContext, args: LocalMeter_ImportArgs) async throws -> String ``. The generator also puts backticks around Swift keywords used as argument names, record fields or view properties, as in `` public let `default`: String ``. Wire keys and argument validation errors use the declared names without backticks. | Put a Swift package under `SDK/<Product>/Package.swift` in the platform directory. Use the product name for its directory. Keep the shared lock at `modules/Package.resolved`. Use `Resources/*.bundle` and `Frameworks/<sdk>/*.framework` for native inputs. |
| Android | Put Kotlin sources under `android/` in the generated package. Implement a suspending function with `ExactModuleContext` first, followed by the declared arguments in order. | Place JARs and AARs alongside the Kotlin provider. Give resource libraries distinct namespaces. A byte-identical shared archive is packaged once. |
| Linux | Put the provider in one `linux/lib.rs`. Any other file or directory in `linux/` is refused. Import the generated `super::api` module. For `async` operations, implement `Operations` on a `pub struct Provider` that implements `Default`. For `present` operations, implement `Presentations` on a `pub struct Presenter`. For a view, implement the view's `Implementation` on a `pub struct` named after the view in PascalCase, such as `ItemEntry`. Its `widget` method returns a `gtk::Widget`. | The provider builds against the `exact-linux` crate alone, and any other compiler input is refused. Keep it self-contained in `lib.rs`. Use GTK from `exact_linux::desktop::views::gtk`. Operation arguments and view props must be required `bool`, `number` or `string` values, and view events take no payload or one of those types. A result can also be `unit` or a record of such fields. A Linux module can require at most one capability: `clipboard.write` or `media.camera`. With a capability, it needs at least one operation, and every operation must be `present` and return `bool` (`media.camera` also allows `string` and needs a view). A view command must use `once` and take only required `bool`, `number` or `string` arguments, none named `target`. Streams and published values are refused. An app that uses Linux modules cannot also use an `app.ts` worker, a Rust query worker or custom protocol handlers. |

For a dynamic Apple framework, select the platform directory
`iphoneos`, `iphonesimulator` or `macosx` inside `Frameworks/`. Supply the
matching architecture, deployment target, bundle identifier, executable
and `FMWK` package type. Give the binary an install name such as
`@rpath/Reader.framework/Reader`. A versioned macOS framework can use
`@rpath/Reader.framework/Versions/A/Reader` with the normal relative
aliases. Include each non-system framework dependency separately on
the same platform. Keep nested executable code out of the bundle.
The simulator and macOS builders sign the embedded code before the app.
A device build needs a provisioning profile and a signature before installation.

An Android AAR can supply compiled classes, resources and permissions
you approve in `app.json` under `android.permissions`. The builder compiles
resources with `aapt2`. Check resource names for conflicts across packages.

Choose a library with a minimum SDK of 29 or lower and no manifest
components, `uses-feature` declarations, native shared objects, embedded
assets, consumer shrinker rules or Prefab files. The builder reports
unsupported contributions and missing approvals together. Each entry
names the package, the path inside the archive and how to resolve it.

To use a Gradle library, keep the Kotlin adapter alongside a standalone
`android/SDK/` project. Supply a Java library or an Android library with
a release variant, settings and build files, `gradle.lockfile` and
`gradle/verification-metadata.xml`. Enable
`dependencyLocking { lockAllConfigurations() }`. With the project's
Gradle and JDK installed, generate the lock and checksums from the SDK
directory. For a Java library use the following command.

```sh
gradle --write-locks --write-verification-metadata sha256 assemble dependencies --configuration runtimeClasspath
```

For an Android library use `assembleRelease` and `releaseRuntimeClasspath`.
Review and check in the pins. Exact invokes Gradle offline on a copy of
the selected inputs. Warm the cache or include a local Maven repository
in the SDK. Use the host Kotlin standard library. Resolve conflicting
versions of a shared dependency before building.

### Build for a phone

Start with the toolchain pinned by the app. Use Xcode on a Mac for iOS
modules or the Android SDK, NDK, Kotlin and JDK 17 for Android. The first
build fetches the matching platform part. Later builds reuse verified files.

```sh
exact build ios --profile app-drop --unsigned
exact build android --profile app-drop
```

These commands prepare an unsigned device IPA and a test-signed APK. Upload the file
shown by the command to AppDrop when ready to share it. Omit `--release`
for an iOS preview. Use `--sdk simulator` with the direct profile to test
locally on an iOS simulator. Run `exact build macos` for a development
build. Add `--release` for a Mac release. Choose a toolchain that publishes
the matching host recipe.

The pinned release determines available native features. If the required
host is missing, select a release that includes it. A build plan inspects
the pin without downloading a host. A build checks the actual native links.

With a source toolchain, set `ANDROID_HOME` to the installed Android SDK
and select JDK 17. Run `exact build android --release --out dist`.
The builder compiles the native host and verifies `dist/app.apk`.
This APK uses a local test key. Use it on test devices. The Play profile
and unsigned output are unavailable through this command. Use `--plan`
to inspect the host selection without producing an APK.

For streams, return an async iterator on web or an `AsyncStream` on Apple.
The Kotlin function takes a final suspending `emit` callback and returns
its terminal value. Keep work scoped to the supplied context. Never route
a result to whichever screen happens to be current.

#### Sign a development build for your iPhone

On a Mac with Xcode, use an Apple Development identity already in your
Keychain and a current [development provisioning profile](https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles).
The profile must cover the certificate, phone, app ID and requested
entitlements and allow debugging (`get-task-allow`).

Find the identity with `security find-identity -v -p codesigning`. In the
app directory, supply its 40-digit SHA-1 fingerprint or the certificate’s
64-digit SHA-256 fingerprint and the path to the profile. An exact
certificate name works only if it identifies one valid identity.

```sh
exact build ios --sdk device --sign-identity <fingerprint> \
  --provisioning-profile <path> --device <UDID>
```

Omit `--device` to skip the check for a specific phone. Exact reads the
team and App ID prefix separately from the profile. It signs only for
this build. It never registers devices or creates credentials.

Use the original profile file, up to 2 MiB. Exact accepts the standard
Apple XML plist declaration and binary plists. It refuses symbolic links,
internal DTD subsets and entity declarations. These checks catch mismatches
early. Exact decodes the profile without verifying its CMS signature.
The iPhone verifies the profile at installation and can reject a build
that passed the local checks.

Exact signs the frameworks first and the app last. It verifies the code
signatures and reads back the signing certificate, entitlements and
embedded profile before publishing the app in
`.exact/build/ios/device-signed/` or your chosen `--out` directory.
A failed build leaves the previous output intact. Keep the signed copy
private because it contains the profile.

Use Xcode’s Devices and Simulators window to install the app. This path
is **unverified on a physical iPhone** until a device test installs and
launches the app, upgrades it in place and confirms the saved data survives.
Its tests sign with a self-signed identity and a synthetic profile, so no
Apple-issued development certificate or iOS profile has been through it.

##### Sign externally

For CI or a separate signer, run `exact build ios --sdk device --unsigned`.
AppDrop also requires `--unsigned` and signs its own preview archives.
Use separate output directories for signed and unsigned builds.

`product.json` lists the complete entitlement template under
`signing_inputs.entitlements`. The sibling `entitlements.plist` lists
the app’s requests alone. Replace `$(AppIdentifierPrefix)` with the profile’s
App ID prefix **including a trailing period** and `$(TeamIdentifier)` with
the team ID. These values can differ. Sign a private copy.

```sh
set -eu
profile="$HOME/Downloads/Development.mobileprovision"
identity="REPLACE_WITH_IDENTITY_HASH"
out=.exact/build/ios/device
record="$out/product.json"
work=$(mktemp -d)
security cms -D -i "$profile" -o "$work/profile.plist"
prefix=$(plutil -extract ApplicationIdentifierPrefix.0 raw "$work/profile.plist")
team=$(plutil -extract TeamIdentifier.0 raw "$work/profile.plist")
plutil -extract signing_inputs.entitlements xml1 -o "$work/template.plist" "$record"
sed -e "s/\$(AppIdentifierPrefix)/$prefix./g" -e "s/\$(TeamIdentifier)/$team/g" \
  "$work/template.plist" > "$work/entitlements.plist"
plutil -p "$work/entitlements.plist"
```

Check the expanded values against the profile. See Apple’s
[`codesign` guidance on nested code and DER entitlements](https://developer.apple.com/documentation/xcode/using-the-latest-code-signature-format).
Sign the listed frameworks in order, each without a profile or entitlements.
Sign the app last with the original profile embedded. Start with a trusted
unsigned build. Apple does not support command-line re-signing of iOS apps.

```sh
name=$(basename "$(plutil -extract bundle raw "$record")")
app="$work/$name"
ditto "$out/$name" "$app"
cp "$profile" "$app/embedded.mobileprovision"
count=$(plutil -extract signing_inputs.nested_code raw "$record")
i=0
while [ "$i" -lt "$count" ]; do
  item=$(plutil -extract "signing_inputs.nested_code.$i" raw "$record")
  codesign --force --sign "$identity" --timestamp=none "$app/$item"
  codesign --verify --strict "$app/$item"
  i=$((i + 1))
done
codesign --force --sign "$identity" --timestamp=none --generate-entitlement-der \
  --entitlements "$work/entitlements.plist" "$app"
codesign --verify --strict "$app"
codesign -d --entitlements - --xml "$app"
echo "$app"
```

Compare the displayed entitlements with the expanded template. Install
the printed app path through Xcode’s Devices and Simulators window.
Only the device can confirm that the profile authorizes the installation.

### Build a widget

Use [the input declaration](../apps/shop/modules/item-entry/module.contract)
and its five providers to see the same prop, `prompt`, and event, `entered`,
on each host. The binding names below follow the package `local/item-entry`
and exported view `item-entry`.

- On web, export a `roster` with an entry for each declared view. The view
  must be constructible with `new`. Use a class or ordinary function.
  It receives its mount element, initial props and event sink. A package with
  operations also exports `implementation(context)`. Resolve a presentation
  after the SDK has dismissed its UI, including on cancel.
- On iOS and macOS, import `ExactAppModules`. Register the generated view
  factory in `ItemEntryModule.views`. Subclass `LocalItemEntry_ItemEntry`,
  return the native control from `view`, update it in `update(_ props: Props)`
  and call `try emitEntered(value)` from its action. An operation returning
  `string` uses `async throws -> String`, as in [ItemCode](../apps/shop/modules/item-code/ios/ItemCode.swift).
- On Android, export `fun exactModule(context: ExactModuleContext): ExactModule`.
  Override `views` with a map from the tag to an `ExactNativeFactory`.
  The factory receives the module, props and events. Return an
  `ExactNativeInstance` whose `view` is the Android control.
- On Linux, implement `super::api::item_entry::Implementation` on
  `pub struct ItemEntry`. Build the GTK control in `new(events: Events)`,
  return it from `widget`, update it in `update(&mut self, props: Props)` and
  call `events.emit_entered(value)` from its signal handler.

For a command, implement `command(name, args)` on web,
`override fun command(name: String, arguments: Map<String, Any?>)` on
Android, `override func perform(_ command: Command) throws` on Apple and
`fn command(&mut self, command: Command)` on Linux. Switch on the
generated Swift cases or Rust `Command` variants. A
`command shutter(delay: boolean) once` declaration produces
`case .shutter(let delay)` in Swift and `Command::Shutter { delay }` in
Rust.

For a presented Swift operation, give the awaited result an explicit type.
A Boolean result uses `let accepted: Bool = try await self.context.present(context) { presenter, reply in … }`.
The callback receives an `ExactSDKReply<Bool>`. Call `reply.send(true)`
after dismissal, or `reply.send(false)` on cancel. Return a closure from the
presentation block to dismiss the UI if the request is revoked.

A web widget can mount a native input and remove it when its screen closes.

```js
class ItemEntry {
  constructor({ element, props, events }) {
    this.input = element.ownerDocument.createElement("input")
    this.input.onchange = () => events.emit("entered", this.input.value)
    this.setProps(props)
    element.append(this.input)
  }
  setProps({ prompt }) {
    this.input.setAttribute("aria-label", prompt)
  }
  destroy() {
    this.input.remove()
  }
}

export const roster = { "item-entry": { view: ItemEntry } }
```

`exact check` checks the declaration and its callers. Build each target to
compile its provider. Exercise the widget in the built app to check mounting,
event payloads, commands and cleanup. If a hostless walk reaches a call it cannot
answer, `exact verify` reports `verify.incomplete`. Test that call on its target.

For widgets, follow [the web roster](../apps/shop/modules/item-entry/web/index.mjs),
[the UIKit provider](../apps/shop/modules/item-entry/ios/ItemEntry.swift),
[the Kotlin factory](../apps/shop/modules/item-entry/android/ItemEntry.kt),
[the AppKit provider](../apps/shop/modules/item-entry/macos/ItemEntry.swift)
or [the GTK provider](../apps/shop/modules/item-entry/linux/lib.rs).
Explicit width and height work across hosts. On Android, a widget can
call `events.intrinsicSize(width, height)` with positive dimensions in dp
when its preferred size changes. The host ignores stale mount updates.
Test navigation away and back, two widgets
at once, focus, button overlays and denied permission on every target.

#### Show a hosted page on iOS

For a hosted checkout, use an app-owned widget in place of `iframe`.
Run `exact module new hosted-page` and replace the contents of
`modules/hosted-page/module.contract` with this declaration.

```text
module:
  view hosted-page:
    prop url: string
    event navigated(url: string)
    event navigationFailed(reason: string)
```

Add `use hosted-page from "local/hosted-page"` to `app.contract`. In
`ios/HostedPage.swift`, replace the starter `read` method with a view factory
as in [Shop’s UIKit provider](../apps/shop/modules/item-entry/ios/ItemEntry.swift).
Return a `WKWebView` from `view`. Load `props.url` on the first update and
when it changes.

Choose which HTTPS origins to allow. Check the initial URL, links and
redirects against that list. Use the
[navigation delegate](https://developer.apple.com/documentation/webkit/wknavigationdelegate)
to report when the main page loads or fails. Decide whether to allow new
windows in the [UI delegate](https://developer.apple.com/documentation/webkit/wkuidelegate).
In `destroy()`, stop loading and set both delegates to `nil`.

## Ask for access

Add a line such as `requires media.camera` inside the module section.
Authorize the same capability in the app's `grants`. A declaration and a
platform prompt serve different purposes. The person using the device
can still deny access.

On iOS, macOS and Android, check, module inspection and build preflight
refuse `requires notifications.push` in a selected app-owned module.
Registration events for these modules are deferred to 1.0. For one iOS
registration result, remove the requirement, keep the app grant and call
`subscribePush()` from [`@exact/notifications`](PACKAGES.md#exactnotifications).

Local reminders need no push grant. On iOS and macOS, use `scheduleLocal`
with `notifications.deliver` or request authorization directly from
`UNUserNotificationCenter` in your provider. On Android, declare
`android.permission.POST_NOTIFICATIONS` in the module's
`android/AndroidManifest.xml`, approve it in the app's `android.permissions`
and request it from a foreground `present` operation.

For camera capture, supply a localized, nonblank purpose in
`apple.permissions.NSCameraUsageDescription`. On Android, declare
`android.permission.CAMERA` as a literal `uses-permission` in the package's
`android/AndroidManifest.xml` and approve it in `android.permissions`.
Ask for access from the foreground request. For example, call
`try await self.context.request(.camera, for: call)` in Swift or
`context.requestPermission("android.permission.CAMERA")` in Kotlin.

On Apple, `media.microphone` needs a nonblank purpose in
`apple.permissions.NSMicrophoneUsageDescription`, and `photos.library`
needs one in `apple.permissions.NSPhotoLibraryUsageDescription`.

For Sign in with Apple on iOS and macOS, declare `requires signin.apple`
in the provider's `module.contract` and add `"signin.apple"` to `grants`
in `app.json`. When the app links that provider, Exact requests the
[Sign in with Apple entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.applesignin)
with the value `["Default"]`. On iOS, enable the capability for the app ID
and use a provisioning profile that includes it when signing for a device.

On macOS, Exact cannot embed the provisioning profile this provider
needs. It refuses ad hoc signing, any `--sign-identity` and `exact dev macos`.
Run `exact build macos --unsigned`, adding `--release` for a release.
The builder writes the entitlements plist beside the app and prints its
path (`result.entitlements_path` with `--json`).

Embed a Mac development or Mac App Store provisioning profile that sets
`com.apple.developer.applesignin` to `["Default"]`, then sign the app
externally with the generated entitlements. A
[Developer ID profile cannot authorize Sign in with Apple](https://developer.apple.com/help/account/reference/supported-capabilities-macos/).

For these local iOS providers, use the bare grant in both `module.contract`
and `app.json`. Put the purpose text in `apple.permissions`.

| Grant | Purpose key |
|---|---|
| `device.photos-add` | `NSPhotoLibraryAddUsageDescription` |
| `device.health-read` | `NSHealthShareUsageDescription` |
| `device.health-write` | `NSHealthUpdateUsageDescription` |

Use `device.photos-add` alone to save photos without requesting library
read access. For HealthKit, the builder writes the selected descriptions
to `Info.plist`. The app also needs the
[HealthKit entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.healthkit),
which the builder does not generate.

Changing a selected purpose requires a new native release.

Run `exact check ios` to see which keys in `apple.permissions` the selected
providers leave out of `Info.plist`. Use `--strict` to fail the check on a
warning.

On Apple, use `self.context.present(call)` to receive the presenter and
a single-use reply. Use `withSDKResult` for a dedicated callback channel.
Return cleanup code that unregisters the callback or dismisses the view.
For browser authentication, declare `requires auth.redirect` and register
a dedicated callback scheme in `host.ios.urlSchemes` or
`host.macos.urlSchemes`. Use
`self.context.authenticate(call, start: url, callback: redirect)`.
The selected provider reserves those schemes for outstanding requests.
If a Mac app uses this grant and omits `host.macos.urlSchemes`, its
custom protocol handlers serve as callbacks for compatibility.

To find out why `authenticate` rejected a response, catch
`ModuleCallError.declaredRefusal(let reason)` in your Swift provider.
If the host gets no URL it can read, the reason is
`Missing authorization response`. For a URL that fails validation,
the host returns a fixed code without the URL or any parameter values.

- `CallbackFragment` means the URL contains a fragment, even if the
  service put `state` there. Exact expects `state` in the query.
- `StateMismatch` means the query has a missing or incorrect `state`.
  `DuplicateState` means it has more than one `state` parameter.
- After removing the query, the host requires the exact callback URL.
  A difference of one trailing slash gives `CallbackTrailingSlashMismatch`.
  Other address differences give `CallbackMismatch`.

On Android, `context.present(intent)` returns an `ExactActivityResult`
with a result code and optional data. Use `context.onStop` to release
observers. For a widget with a separate drawing surface, declare
`separateSurface = true` on the factory. See the
[scanner trial](../android/hybrid/tests/fixtures/scanner/DEVICE.md)
for the tested placements and the retry behavior.

A web `present` operation receives the calling document and an abort signal
in its second argument. Use the document's window for UI. Each live root
owns its pending presentation. A second presentation while the first is
outstanding returns a busy error.

On Linux, a `present` operation in `Presentations` returns `Editor` for a
modal GTK dialog, `WriteText` for `clipboard.write` or `RequestCamera` for
`media.camera` (re-exported from `super::api`). After camera access is
granted, the module's view calls `events.camera(mode, receive)` to stream
frames or scan barcodes. A second presentation while one is pending returns
a busy error.

### Record a route on iOS

For foreground location, declare `requires geolocation` in `module.contract`,
approve `geolocation` in the app's `grants` and supply a nonblank
`apple.permissions.NSLocationWhenInUseUsageDescription`. Call
`requestWhenInUseAuthorization()` and handle denial in the provider.

**Recording while locked is unverified on a physical iPhone.** To test a
recording that the user starts in the foreground, follow the
[TrackProbe example](../apple/tool/tests/fixtures/track-probe/). Declare both
requirements in the recording provider.

```text
module:
  requires geolocation
  requires geolocation.background-updates
  present start() -> string
  present stop() -> string
  stream samples: string loss-tolerant(32)
```

Approve both names in `app.json` and explain what happens after lock.

```json
{
  "grants": ["geolocation", "geolocation.background-updates"],
  "apple": {
    "permissions": {
      "NSLocationWhenInUseUsageDescription": "Record your route while the screen is locked, until you press Stop."
    }
  }
}
```

The builder adds `location` to `UIBackgroundModes` when it links the
recorder. Leave it out of `host.ios.backgroundModes`. Remove the extra
grant when removing the last recorder. A map can keep using `geolocation`.
Adding recording or changing the purpose requires a new binary.

Use a `present` operation for Start. Check the live foreground session with
`self.context.present(call)` and recheck authorization before starting
updates. Never start on a scheduled wake or resume after termination.
Always authorization is refused. Stop updates on Stop, permission
revocation and `destroy()`.

The mode applies to the whole app. Only the approved recorder should
enable it. Guard the assignment even when reusing the same Swift source
in a foreground build. [Core Location terminates the app](https://developer.apple.com/documentation/corelocation/cllocationmanager/allowsbackgroundlocationupdates)
if the flag is true without the mode. `exact check ios` checks declarations
and cannot detect every Swift assignment.

```swift
let modes = Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String]
manager.allowsBackgroundLocationUpdates = modes?.contains("location") == true
```

Use a bounded `lossless(n)` stream or buffer in the provider when every
sample matters. Use `loss-tolerant(n)` if dropping samples is acceptable.
A `latest-value` stream flushes on `CADisplayLink`, which pauses while the
screen is locked.

## Open a link in the app

Declare an app route in `app.json` for a custom link that can start the
app or open a screen in an existing session.

```json
{
  "protocol_handlers": [
    { "protocol": "orders-demo", "url": "/open?source=%s" }
  ]
}
```

Declare the `/open` route in Contract. Read the original link with
`searchParam(top(nav), "source")` when that route is active. A query
parameter preserves slashes, the inner query and the fragment. A path
parameter refuses decoded slashes. Treat the link as external input.
Validate its contents before starting a new operation.

Keep authentication callbacks on distinct schemes. A link cannot resume
an operation from a previous process. The receiving activity, scene or
window owns the navigation.

## Rebuild after a native edit

Use the same development build command and output directory. The builder
can reuse the host for a Swift or Kotlin edit or a change to the provider
list when the app still needs the same host features. A new service, SDK,
compiler or target can require a fresh build. The build still links and
packages the current app. Launch the new artifact to exercise the change.

This applies to eligible standalone Apple development builds and the
Android host classes. Apple release builds and some host combinations
retain the full build.

The [Stocktake example](../apps/stocktake/README.md) uses one shared Swift
provider per module and two Android modules with the same external library.
Change a file in `apple/` to rebuild both Apple targets. Put resources,
frameworks and package dependencies under the appropriate platform directory.

## Check an update

Listing a package makes it available. An import used at runtime selects
it. To include a package for a later update, list its full ID in
`app.json` under `link` as well. Every public member of a selected package
enters its target's linked surface. Every grant must already be approved.

On iOS, you can remove the last runtime import and keep the local packages
in your project. The development build can use the prebuilt template again
if nothing else requires a native link. Remove any unused `link` entries
and native settings. Keep only declared package directories and the optional
`Package.resolved` file in `modules/`.

For a native update, obtain `ExactModules.json` from the original signed
artifact. Keep that file as the release baseline. From the updated app
directory, run these commands, substituting the target of that artifact.

```sh
exact module inspect ios --receipt candidate.json
exact push --check --recovery ExactModules.json --candidate candidate.json
```

The first command creates a new file. The second checks compatibility
locally. It does not upload the app or authenticate the source of either
file. A different app, target, public contract, implementation or new
grant requires a new native release. So does adding a protocol handler
or changing its destination. An update can drop a package or
start using a public sibling that was already linked.

For web, publish the complete site together and keep earlier hashed assets
available to open pages. Roll back the whole publication together.
