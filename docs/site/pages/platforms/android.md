# Develop and build for Android

Exact builds an Android app as an APK for 64-bit Arm phones and emulators. There is no `exact dev android` yet: develop the views with `exact dev` on the web or iOS, check them with `exact check android`, then rebuild and reinstall the APK to try them on Android.

## Install the tools

On a Mac or Linux computer, follow [Install Exact](../start.md#install-exact), then install:

- JDK 17 or later. Set `JAVA_HOME` if the build cannot find it.
- The `zip` command on your `PATH`.
- The Android SDK with platform 36 or later, platform-tools for `adb`, build-tools 37.0.0 and NDK 27.1.12297006. Set `ANDROID_HOME` to the SDK directory. Without it, the build looks in `$HOME/Library/Android/sdk` on macOS and `$HOME/Android/Sdk` on Linux.
- A Kotlin compiler. On macOS the build uses the one in Android Studio. Otherwise put `kotlinc` on your `PATH` or set `KOTLINC` to it.
- The Rust target for Android, added from the clone so that it matches the pinned Rust version.

```sh
sdkmanager 'platform-tools' 'platforms;android-36' 'build-tools;37.0.0' 'ndk;27.1.12297006'
rustup target add aarch64-linux-android
```

Run `exact setup --check` to check the SDK platform, build tools, NDK, JDK and `zip`. For a build from the clone, it also checks Cargo and the Android target for the pinned Rust version. If a tool is missing, setup tells you how to install or select it. The build checks Kotlin separately.

An app with an `app.ts` also needs the [TypeScript tools](../start.md#typescript-tools), including `exact-ts-build`.

## Build and install the app

Start an emulator or connect a phone with USB debugging enabled. Run the following commands in the app directory.

```sh
exact check android
exact build android --profile app-drop
adb install -r .exact/build/android/app.apk
```

The APK is in `.exact/build/android/` in the app's directory. Pass `--out` to write it elsewhere. A local test key signs it, so it installs on your own phones and emulators but is not for distribution. An emulator needs a 64-bit Arm system image. Open the app from the launcher, or start it with `adb`, replacing `com.example.myapp` with the [package name](#app-settings) from your build.

```sh
adb shell am start -n com.example.myapp/exact.android.ExactActivity
```

The first build compiles the Android host, which takes a few minutes. After an edit, build and install again: a rebuild reuses the host and takes seconds.

If a tap leaves the screen unchanged in a development build, run `adb logcat -s Exact:W`. Each refused turn logs its number, verdict and the engine's reason when available.

## App settings

- Set `host.android.applicationId` to use an existing package name. The default is `app.id` with each hyphen replaced by an underscore. `app.name` is the label under the icon.
- The app needs Android 10 (API level 29) or later, or Android 13 (API level 33) for an app with a game world. It targets API level 36.
- Every app can use the network. Other permissions come from the packages the app uses, and `android.permissions` in `app.json` approves them, as [Ask for access](../../../@main/modules/AUTHORING.md#ask-for-access) describes.
- A local build has no app icon or version name. [Export a mobile package](../../../@main/toolchain/guides/store.md) adds both, from `--icon`, `--version` and `--build-number`.

## What Android shows

Exact draws most of an Android app itself, on one canvas: boxes, text, buttons, lists, images and vector graphics. These use Android's own views and services:

- Text fields
- Alerts and action sheets, and the window that holds a sheet or popover
- Pickers that a package opens, such as the photo picker
- Web views and video
- Haptic feedback for gestures, predictive back, dynamic color and scroll physics

Checkboxes, switches, radio buttons, sliders, selects, date and time inputs and progress bars do not appear on Android yet, and `exact check android` does not report them. Which controls Android draws next is decided by measurement on phones.

## Known limits

`exact check android` refuses these, which other platforms accept:

- `input type="file"`: Android has no document picker for it yet.
- A `rotate` whose angle changes with state, rotates outside the z axis, or sits on an element with children. Use a literal z-axis angle on a painted leaf (`view`, `text`, `image` or `button` with no children).
- `layout-transition` on a container or control: Android only animates layout moves on painted leaves with no children.
- `copyText` unless clipboard write access is granted in `app.json`.
- An SVG `path` whose `d` changes with state. Bind its fill, stroke or color instead.

An `image` decodes raster files only: name a PNG, or draw the picture with an inline `svg`.

To release on Google Play, follow [Export a mobile package](../../../@main/toolchain/guides/store.md#export-for-play).
