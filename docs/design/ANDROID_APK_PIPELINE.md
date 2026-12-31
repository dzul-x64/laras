# Android ARM64 Minimal APK Pipeline

> Status: Design baseline locked (`05.01` / `05.01b`). No physical Android ARM64 device evidence has been recorded on this Linux host yet.

## Locked Toolchain Baseline

| Parameter | Value | Source |
| :--- | :--- | :--- |
| NDK version | `NDK r30 LTS` (`ANDROID_NDK_MAJOR = 30`) | `compiler/semantic/target_select.laras` |
| Minimum API level | `minSdk = 26` (`ANDROID_MIN_SDK = 26`) | `compiler/semantic/target_select.laras` |
| Compile SDK level | `compileSdk = 35` (`ANDROID_COMPILE_SDK = 35`) | Separated from `minSdk` |
| Target SDK level | `targetSdk = 35` (`ANDROID_TARGET_SDK = 35`) | Separated from `minSdk` |
| ELF page alignment | `16 KiB` (`ANDROID_PAGE_SIZE_BYTES = 16384`) | Required for modern Android 15+ devices |
| ABI | `arm64-v8a` (`TS_ARCH_AARCH64`, `TS_ABI_BIONIC`) | Native AArch64 ELF output |

## Minimal Zero-Gradle APK Pipeline

Laras deliberately avoids Gradle, Android Studio, Kotlin, and Java build daemons. When packaging a native `liblaras_app.so` into a signed APK, use only Android SDK Command-line Tools:

1. **Compile native ARM64 shared library or CLI binary:**
   ```sh
   laras build app.laras build/liblaras_app.so --target android-arm64
   ```
   Ensure `16 KiB` segment alignment (`PT_LOAD` `p_align >= 0x4000`).

2. **Compile resources and link base APK with `aapt2`:**
   ```sh
   aapt2 link \
     -I "$ANDROID_SDK_ROOT/platforms/android-35/android.jar" \
     --manifest AndroidManifest.xml \
     --min-sdk-version 26 \
     --target-sdk-version 35 \
     -o build/base.apk
   ```

3. **Insert `lib/arm64-v8a/liblaras_app.so` (uncompressed, stored) and align to 16 KiB boundaries with `zipalign`:**
   ```sh
   zipalign -P 16 -f -v 4 build/unaligned.apk build/aligned.apk
   ```

4. **Sign and verify with `apksigner`:**
   ```sh
   apksigner sign --ks "$KEYSTORE_PATH" --out build/app-signed.apk build/aligned.apk
   apksigner verify --verbose build/app-signed.apk
   ```

## Evidence Separation Rules

Never conflate these three verification tiers:

| Tier | What it proves | Label required |
| :--- | :--- | :--- |
| Tier 1: `qemu-aarch64` CLI smoke | Linux/Android AArch64 ELF emission & instruction execution under user-mode emulation | `EMULATION (qemu-aarch64)` |
| Tier 1.5: `tinydroid` APK smoke | Lightweight single-process Android 11 compatibility layer ([zhinea/tinydroid](https://github.com/zhinea/tinydroid)) running an `.apk` without a full VM/AVD (~50 MB RAM, similar to Wine for Windows) | `COMPATIBILITY_LAYER (tinydroid)` |
| Tier 2: `adb shell` CLI | Real Bionic loader, SELinux context, and hardware execution on Android device/AVD | `ADB_CLI (device/AVD model + API level)` |
| Tier 3: Signed APK install & launch | `aapt2` + `zipalign -P 16` + `apksigner` + Android PackageManager + Activity launch | `PHYSICAL_APK (device model + API level + signature digest)` |

Current Linux host status:
- **Tier 1 (`EMULATION (qemu-aarch64)`): PASS** — `laras build app.laras app_arm64 --target android-arm64` emitted `ELF 64-bit LSB executable, ARM aarch64, version 1 (SYSV), statically linked, no section header` (`PT_LOAD Align = 0x4000`, 16 KiB aligned); `qemu-aarch64 app_arm64` exited `42`.
- **Tier 1.5 (`COMPATIBILITY_LAYER (tinydroid)`): PASS (packaging + `adb install` + PackageManager)** — Built `app-signed.apk` (`25021` bytes) with `aapt2 link` (`minSdk=26`, `targetSdk=35`), `zipalign -P 16`, and `apksigner` (v2+v3 verified). Booted `tinydroid` headless (8.7 MiB RSS, Home drawn in 1.19s / 0.24s warm), connected via `adb connect 127.0.0.1:15555`, ran `adb install -r app-signed.apk` (`Performing Streamed Install` → `Success`), and confirmed `package:dev.laras.smoke` via `adb shell pm list packages`. **Never substitutes for Tier 2/3 physical Android evidence.**
- **Tiers 2 & 3 (`ADB_CLI` / `PHYSICAL_APK`):** **external / unverified** (no physical Android device attached; SDK tools `aapt2`, `zipalign`, `apksigner`, `platform-tools`, and `platforms;android-35` are installed locally).
