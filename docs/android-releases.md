# Android test releases

Every push to `main` that touches the app, core, templates or the workflow builds an arm64 debug APK
(`.github/workflows/android.yml`) and sends it to testers via **Firebase App Distribution**. Tags `v*` also attach
the APK to the tag's GitHub release once the release workflow has created it. The APK is always available as a workflow artifact too (14 days).

## Why Firebase App Distribution

| Option | Verdict |
|---|---|
| Firebase App Distribution | **Chosen.** Free, no review, no store listing; testers get an email and the Firebase tester app; one service-account secret. |
| Play Console internal testing | Needs a $25 developer account, an app listing, an AAB and Play signing. Better later for beta/production. |
| GitHub-release APKs only | Zero accounts, kept as a fallback on tags, but no tester notifications and testers sideload by hand. |

## One-time setup (Blake)

1. Create a Firebase project at <https://console.firebase.google.com> (Analytics not needed).
2. Project settings, Add app, Android. Package name `io.github.drksci.pelickan`. Copy the **App ID** (looks like `1:1234567890:android:abc123`).
3. Build, then App Distribution, Get started. Create a tester group named `testers` (alias must match) and add tester emails.
4. Google Cloud console (same project), IAM, Service accounts: create one, role **Firebase App Distribution Admin**, Keys, Add key, JSON. Download it.
5. Make a stable debug keystore so updates install over each other:
   `keytool -genkey -v -keystore debug.keystore -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"`
   then `base64 -w0 debug.keystore` (macOS: `base64 -i debug.keystore`).
6. GitHub repo, Settings, Secrets and variables, Actions, add:
   - `FIREBASE_APP_ID` = the App ID from step 2
   - `FIREBASE_SERVICE_ACCOUNT` = the full contents of the JSON from step 4
   - `ANDROID_DEBUG_KEYSTORE_BASE64` = the base64 text from step 5
7. Run the workflow once (Actions, Android test build, Run workflow). Testers get an invite email, then each later push arrives automatically.

Never commit the keystore or JSON. Without the Firebase secrets the workflow still builds and uploads the artifact;
without the keystore secret it warns and signs with a throwaway key (testers would need to uninstall between builds).

## Notes

- `gen/android` is made fresh by `tauri android init` on every build, so it isn't kept in git. The workflow then copies `apps/desktop/src-tauri/android/MainActivity.kt` over the generated activity: it keeps the page clear of the status bar, navigation bar, camera cutout and keyboard (from 0.3.5; before that the clock and icons sat over the header). Pull requests that touch the app build the APK too, so Android-only code is checked before it merges; only pushes to `main` and tags send it to testers.

- `apps/desktop` is a Tauri 2 shell (portal picker and search over `pelickan-core`). It is excluded from the root
  Cargo workspace so `cargo test --workspace` needs no GTK/WebKit. Desktop: `cd apps/desktop/src-tauri && cargo run`
  (Linux needs `libwebkit2gtk-4.1-dev`).
- `src-tauri/gen/android` is generated in CI by `tauri android init`; versionCode is `1000 + run number`.
- Release (signed, AAB, Play) builds are a later step.
