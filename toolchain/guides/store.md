<!-- Published on exact.expo.dev. Keep contributor notes, LLPs, and checklists in README.md or issues/. -->

# Export a mobile package

Use a trusted worker to compile the app. Use `exact release` in the app
directory to inspect signing prerequisites and export approved files. No Expo account is needed.
Nothing here uploads a package, changes store records or provisions a key.

## Prepare on a trusted checkout

Run with Python 3.9 or newer. In each shell, set `out` to the absolute
path of a directory outside the app. Use a fresh path under it for each
export so you keep earlier inputs and receipts. Build from a known revision.

In `app.json`, set `host.ios.bundleId` to match the provisioning profile
and `host.android.applicationId` to match the Play listing. Both are optional.
The default is `app.id`, with hyphens replaced by underscores on Android.
The worker and publisher check the same identifier for each store.

The Android hybrid builder requires a JDK, an installed stable platform
and `ANDROID_HOME`. It builds an arm64 core app. Supply a launcher PNG for your app.
For an embedded game such as Plant Life, set up the hybrid builder's Vulkan
shader tools. The worker packages the declared world, its renderer and
its baked files. UI-only apps omit the renderer.

Android `image` decodes raster files only. The build fails with
`android-svg-image` when a reachable `image` names a literal `.svg`
path under `assets/`. Use an inline `svg` or a PNG asset instead.
An iOS build draws each such `.svg` asset to a PNG and keeps the
original file. It draws static shapes and gradients but no text, and
loads no external resources or embedded images. The build fails when it
cannot draw the file or the drawing's longest edge exceeds 4096 pixels.

```sh
out="$HOME/exact-release"
mkdir -p "$out"
python3 -B toolchain/mobile_worker.py android apps/shop \
  --version 1.0.1 --build-number 1 --rehearsal --out "$out/shop-module"
```

Shop uses an example ID. For a real app choose a registered ID in app.json,
replace `--rehearsal` with `--icon /path/to/icon.png` and review the app's
network endpoints and requested permissions. A rehearsal cannot enter the
Submit recipe. Keep source files unchanged until export. The worker
prints JSON with `expect`, the SHA-256 of its input manifest. Save this
value with the approved job. Verify the requested app, source, compiler
revision, plan, version, build and symbol identity before approving.

Pass the directory separately from that approval. For operator-controlled
CI, sign the exact `input.json` with `openssl dgst -sha256 -sign` and
deliver a detached signature. Set `EXACT_WORKER_PUBLIC_KEY` to a previously
trusted PEM public key and `EXACT_WORKER_SIGNATURE` to the signature file.
The publisher verifies both when either is configured. A local approval
alone is recorded as `local-unattested`. Never approve an untrusted transfer
using a digest supplied alongside it.

## Run in CI

In [the CI example](ci-release.yml), bind `IOS_STORE_INPUT` and
`ANDROID_STORE_INPUT` to the prepared directories. For each prefix set
`APPROVAL` from the independent approval record, `OUT` to a fresh path and
`CERT_SHA256` to the approved certificate digest. For example,
`IOS_STORE_CERT_SHA256` identifies the distribution certificate.
Run the export steps only in protected jobs with the matching tools and
signing environment described below. The plan step checks both inputs
before either export. It needs no signing keys. For a worker that signs
its inputs, set `EXACT_WORKER_PUBLIC_KEY` to the trusted key and supply
`IOS_WORKER_SIGNATURE` and `ANDROID_WORKER_SIGNATURE` separately.
Each platform uses the same signature in planning and export.

## Check an approved input

Start in the matching app directory. Omit `--out` to inspect. Without an
input, the command lists the tools and environment settings you need.
With the approved input, it can also check your signing identity.
On Android a temporary JDK source file outside the app tests key access.
Passwords stay in the publisher environment. Inspection leaves the app
and keystore unchanged and produces no signature or release files.

```sh
exact release android
exact release android --store-input "${out:?}/shop-module" --expect "$approval" --json
```

Use `ios` for an Apple archive. Read `result.store.ready` and
`result.store.blockers` even if inspection succeeds. Readiness concerns
local export. A rehearsal never establishes store acceptance.

For CI without signing access, use `exact build` with `--plan`. It reads the input,
checks its approval and matches the app, source and plan digest. With
`--out` it also rejects an occupied path or one inside the app or worker
directory. It creates no output. A plan without `--store-input` only
describes the build route.

In JSON, `result.store.checked` names the checks that passed.
`result.store.pending` names work that still requires the publisher or
the store. Android checks the base module, 16 KiB alignment and matching
native symbols. The linked manifest and bundle validation wait for export.
iOS checks the archive path, bundle metadata, plan, launch data, icon,
privacy manifest, executable, expected signing state and dSYM.
Each purpose string in `app.json` under `apple.permissions` must match the
app's `Info.plist` in the archive. If a dependency needs a purpose string
without a local provider, include it in a signed archive and import it
with [`ios-archive`](#prepare-on-a-mac). The string grants no access.
The Mac publisher verifies the device platform, UUIDs, profile and signer.
Both exports check the approved files again before signing. A successful
plan leaves `signed` and `store_qualified` false.

## Export for Play

Use JDK 17 or later with `java`, `jarsigner` and `keytool` on PATH. Set
`EXACT_BUNDLETOOL` to [bundletool-all-1.18.3.jar](https://github.com/google/bundletool/releases/tag/1.18.3).
Its SHA-256 is `a099cfa1543f55593bc2ed16a70a7c67fe54b1747bb7301f37fdfd6d91028e29`.
The publisher checks the pin. Set `EXACT_STORE_KEYSTORE`, `EXACT_STORE_ALIAS`
and `EXACT_STORE_PASSWORD` through your release environment. Set
`EXACT_KEY_PASSWORD` only for a separate key password. Set
`EXACT_STORE_CERT_SHA256` to the approved DER upload certificate's hex
digest without separators. Keep private material outside the checkout.

In the matching app directory set `out` to the parent of the approved
`shop-module` directory and `approval` to the independently recorded
digest. Supply `--version` and `--build-number` to require an exact match.

```sh
exact build android --release --profile play --store-input "${out:?}/shop-module" \
  --expect "$approval" --version 1.0.1 --build-number 1 --out "${out:?}/shop-play" --plan --json
exact release android --store-input "${out:?}/shop-module" \
  --expect "$approval" --version 1.0.1 --build-number 1 --out "${out:?}/shop-play" --json
```

Keep `app.aab`, `symbols.zip`, the R8 mapping when present, and
`receipt.json` together. Save `result.store.receipt_sha256` separately.
For a game, `symbols.zip` contains both the host and renderer libraries.
The receipt identifies their builds in `native` and `surface`, respectively.
Native symbols and mappings can reveal implementation details. Give them
only to the intended diagnostics service. Test the actual splits from
[bundletool](https://developer.android.com/tools/bundletool) on a device.
A local export cannot prove acceptance by Play.

## Prepare on a Mac

Set `out` to a directory outside the app.

```sh
python3 -B toolchain/mobile_worker.py ios-payload apps/shop \
  --version 1.0.1 --build-number 1 --out "${out:?}/shop-payload"
```

Use `ios-payload` to prepare an [AppDrop preview](#choose-a-service), even
if the app embeds frameworks. It produces an unsigned arm64 device IPA
for service signing. This command does not take `--icon` or `--privacy`.
It compiles the first `app.json` `icons` entry whose `sizes` is
`1024x1024` and whose `src` is a PNG. You cannot install the unsigned IPA
or use it for store export. Account Notes needs host support before it
can use this route.

Use `ios` for a single app with basic entitlements and no nested code.
In the trusted checkout, set `app` to the app directory. Supply an opaque
1024 by 1024 PNG and a privacy manifest reviewed for your app and dependencies.

```sh
python3 -B toolchain/mobile_worker.py ios "$app" --icon "$icon" \
  --privacy "$privacy" --version 1.0.1 --build-number 1 --out "${out:?}/device-input"
```

This uses Xcode to package the prelinked arm64 app and compile the icon.
Inspect `App.xcarchive` and the matching dSYM before approving the input.
Use `--rehearsal` for example IDs. Such an archive can be inspected only.

For App Store distribution with embedded frameworks, extensions or
additional capabilities, use `ios-archive` to import a distribution-signed
device `.xcarchive` from your trusted build. Include one signed
application, its Exact `hello.plan`, a compiled app icon, a reviewed
privacy manifest and its matching dSYM. Include `launch.exls` when the
compiler emits it. Check the compiled plan against the known source revision.
The importer records your approval of the archive. It cannot infer the
source of an arbitrary binary.

```sh
python3 -B toolchain/mobile_worker.py ios-archive "$app" \
  --archive "$archive" --compiler "$revision" --plan-sha256 "$plan_sha" \
  --version 1.0.1 --build-number 1 --out "${out:?}/device-input"
```

For the import only, the worker checks the existing signature. Select the
embedded profile on both the importing worker and the publisher. Keep
distribution credentials off the worker that builds unsigned archives.

## Export on the Mac publisher

Install one matching App Store profile and its distribution identity
with the private key. Both `Apple Distribution` and `iPhone Distribution`
are supported. If the identity is missing from
`security find-identity -v -p codesigning`, check that the keychain is
unlocked and the [Apple WWDR G3 intermediate](https://developer.apple.com/help/account/certificates/wwdr-intermediate-certificates/)
is available.

For an `ios` input, check `keychain-access-groups` in `input.json`.
An empty list leaves the entitlement out of the signature. If the app
requests its own group, the profile must allow that group or the team's
wildcard. If the field is missing, rebuild and approve a fresh input.

If you prepare the input with `ios` and the app's `grants` include
`notifications.push`, the profile must set `aps-environment` to
`production`. If an `ios` input links an app-owned provider that
requires `signin.apple`, `app.json` must grant `signin.apple` and the
profile must set `com.apple.developer.applesignin` to `["Default"]`.
With `ios-archive`, the imported app already carries its signed
entitlements.

For either input, if `host.ios.associatedDomains` is a nonempty list,
the profile must allow each entry or allow all entries with `*`. The
publisher checks that the signed archive and the exported app carry
exactly the requested list. `true`, `false` and `[]` request no domains.

Set `out` to the absolute path of the directory containing the approved
`device-input`. Set `EXACT_APPLE_TEAM`,
`EXACT_APPLE_PROFILE` (prefer its UUID) and `EXACT_STORE_CERT_SHA256`
(DER certificate digest in hex). Use a team-based app ID prefix. Use the
approval for the chosen archive input and run from the matching app
directory.

```sh
cd "$app"
exact release ios --store-input "${out:?}/device-input" --expect "$approval" --json
exact release ios --store-input "${out:?}/device-input" --expect "$approval" \
  --out "${out:?}/ios-store" --json
```

For unsigned inputs the publisher signs a private copy first. Xcode exports
locally with manual signing. Keep the IPA, symbols, receipt and, for a
source archive, `signed.xcarchive.zip`. Use the IPA named in the receipt.
Exporting the archive again can produce a different digest. Check store
processing, installation and an upgrade that preserves a write separately.

## Prepare EAS Submit files

Save a destination outside the app so you can use it across releases.
Check the project UUID and slug in the provider account and the numeric
app ID in App Store Connect. The offline command cannot check ownership.
Use strings for every field. This example shows the iOS format.

```json
{
  "projectId": "11111111-1111-4111-8111-111111111111",
  "slug": "shop",
  "appId": "dev.exact.shop",
  "certificateSHA256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "appleTeamId": "ABCDEFGHIJ",
  "ascAppId": "1234567890",
  "profileUUID": "22222222-2222-4222-8222-222222222222"
}
```

For Android omit the last three fields. Use the package ID and the upload
certificate. Keep passwords and signing material in the publisher environment.
Exact supplies the certificate digest, team and profile from this file to
the local signer and rejects conflicts with your environment. The profile
UUID selects the installed Apple profile only when using worker input.

Run from the app. Omit `--out` for a read-only check. To sign an approved
worker input and prepare one submission in a single operation, run

```sh
exact release ios --eas "$destination" --store-input "${out:?}/device-input" \
  --expect "$approval" --out "${out:?}/release" --json
```

Keep `$out/release/export` private. The separate `$out/release/submit`
contains the package and three configuration files. If either step fails,
neither directory is published. Read the recipe in `result.store.submission`.

To stage a previously signed package, use its independently approved
**receipt** digest. Exact checks the app ID and signed export against
the receipt. The source may have changed since signing. You need no
signing keys. This writes the four files directly to the new directory
and returns the recipe in `result.store`.

```sh
exact release ios --eas "$destination" --from-export "${out:?}/release/export" \
  --expect "$receipt_sha" --out "${out:?}/another-submit" --json
```

Both routes stop before upload. Review the project and files in
`directory`, save the inventory digest in `expect` and verify it as
described below. Check existing TestFlight groups for automatic
distribution before an iOS upload. Run the returned `argv` from that
directory only when ready. It selects the approved package, disables
automatic TestFlight setup on iOS and requests an internal draft on Android.

## Choose a service

Run these optional recipes from the checkout. They print JSON and never
invoke a provider. Check each listed file, project UUID, slug, app ID and
track before running a printed command from the new directory. Save its
`expect` value and recheck the entire directory with
`python3 -B toolchain/expo_handoff.py verify DIR --expect "$recipe_sha"`.
Review
provider access and costs separately. Any change requires a fresh handoff.

```sh
python3 -B toolchain/expo_handoff.py submit "$release" --expect "$receipt_sha" \
  --project-id "$project" --slug "$slug" --app-id "$id" --out "${out:?}/submit"
python3 -B toolchain/expo_handoff.py appdrop "${out:?}/shop-payload" \
  --expect "$payload_approval" --out "${out:?}/drop"
python3 -B toolchain/expo_handoff.py observe "$release" --expect "$receipt_sha"
python3 -B toolchain/expo_handoff.py inventory "$static"
python3 -B toolchain/expo_handoff.py hosting "$static" --expect "$inventory_sha" \
  --project-id "$project" --slug "$slug" --out "${out:?}/hosting"
```

For Submit on iOS add `--asc-id` with the numeric App Store Connect ID.
Keep `--no-auto-testflight-setup` in the printed command so EAS skips
automatic group setup. Check existing TestFlight groups for automatic
distribution before uploading a private build.

Android prepares a draft on the internal track. AppDrop takes the unsigned payload
approval. Observe returns a local correlation record. Hosting uses the
digest from a reviewed static inventory and prepares a preview. Inspect
JSON and text files for content appropriate to publish.

`launch` prints the onboarding URL. `build APP` and `exact-build APP`
report the selected Contract and manifest files and how many files were
excluded. They remain blocked on worker compatibility. No source leaves
the computer.

## Build a test APK on EAS

Choose a test project without private environment variables. Set `module`
to the Android worker's rehearsal directory, `approval` to its approved
digest and `app_id` to the exact package ID. This sends the compiled app
and its assets to the project when you run the printed build command.

```sh
python3 -B toolchain/expo_handoff.py build-apk "$module" \
  --expect "$approval" --app-id "$app_id" --project-id "$project" \
  --slug "$slug" --out "${out:?}/test-job"
```

Review and verify the directory as above. From the isolated directory,
use `EAS_NO_VCS=1` when running the printed command outside a repository.
This consumes hosted build time. Compare the downloaded APK's ID, version,
DEX, native library and embedded assets with the approved module. Check
the APK signature with `apksigner verify`. Each job signs with a fresh
test key. Use the same local rehearsal key for upgrade tests.

## Rehearse an optional source build

Review `python3 -B toolchain/expo_handoff.py build apps/shop`. Approve
the `source` digest only after checking the selected files and exclusions.
The initial archive includes app.json and visible Contract files. Review
assets and imports separately. Use the full worker for apps with additional
inputs. A project login grants no authority to send source.

```sh
python3 -B toolchain/expo_handoff.py exact-build apps/shop \
  --expect "$source" --out "${out:?}/exact-build"
python3 -B toolchain/expo_handoff.py build apps/shop --expect "$source" \
  --platform android --version 1.0.1 --build-number 1 \
  --project-id "$project" --slug "$slug" --out "${out:?}/build-job" \
  --sdk-url "$public_sdk_url" --sdk-sha256 "$sdk_sha"
```

The first command writes app.tar.gz. The second also writes a credentials-free
EAS Build project. Choose `ios` for an unsigned device payload. The SDK tarball
must supply `bin/exact-mobile-worker` implementing the worker interface above
and its dependencies for the chosen build image. Use a public HTTPS location
without credentials and a separately approved SHA-256. There is no default
hosted SDK. In a disposable copy, place the approved file at `sdk.tar.gz`
and run the generated YAML command locally. Compare the output with a direct
build. Both helpers deliberately keep the hosted operation blocked until the
SDK, worker identity and project are qualified. Treat the compressed output
and approval in the same transfer as untrusted.

## Prepare static update files

After [staging a signed generation](app.md), use the artifact revision
for `stage/candidate.json` as `head_sha`. Preserve the independent trust
checks in the Exact client.

```sh
python3 -B toolchain/expo_handoff.py update stage --expect "$head_sha" \
  --out "${out:?}/update-root"
```

Inspect `update.json` and `blobs/` locally. This prepares a directory
without moving a live channel or connecting a store binary to updates.
