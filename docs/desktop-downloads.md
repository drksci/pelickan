# Desktop app downloads

The desktop app is a normal download: a `.dmg` for Mac and an installer for Windows. No terminal needed.

| System | File (always the newest release) |
|---|---|
| Mac, Apple silicon and Intel | [Pelickan-mac.dmg](https://github.com/drksci/pelickan/releases/latest/download/Pelickan-mac.dmg) |
| Windows 64-bit, installer | [Pelickan-windows-setup.exe](https://github.com/drksci/pelickan/releases/latest/download/Pelickan-windows-setup.exe) |
| Windows 64-bit, MSI (for managed PCs) | [Pelickan-windows.msi](https://github.com/drksci/pelickan/releases/latest/download/Pelickan-windows.msi) |

Terminal users can still use the one-line installers in [Getting started](getting-started.md).

## Updating, and big downloads

The app checks GitHub for a new release when it starts and every six hours, and shows a notice with a **Download it** button once the installer for your system is up. Install a new version over the old one from that button or the same links. Pelickan keeps its download list outside the app, so an update picks up where the last one stopped: files already downloaded are kept, and only the rest are fetched.

On a long download the portal may ask Pelickan to slow down, or the connection may drop. Pelickan then waits and carries on by itself; **Activity** says when it will try next, and **Try now** tries straight away. Leave Pelickan open while it waits.

Before a big get, the plan card says how much it needs and how much is free on the drive you picked. If the drive gets nearly full, Pelickan pauses rather than fill it, says how much is free, and carries on by itself once there is room.

### Libraries: moving a download to another drive

Each folder you download into shows under **Libraries** in **Activity**, with how many files are done and how much room its drive has. To move one, say to a bigger drive, choose **Move…**, pick the drive or folder, and confirm. Pelickan finishes the files it is in the middle of, moves everything, and carries on in the new place. Nothing you already have is downloaded again. Don't move the folder yourself in Finder or File Explorer while Pelickan is running; if you already did, choose **Find it…** on the library and show Pelickan where it is now.

**Stop getting the rest** drops the files not downloaded yet; **Remove from Pelickan** forgets the library. Neither deletes anything on your drive.

![A library paused on a nearly full drive](images/desktop-library-paused.png)
![Moving it to another drive](images/desktop-library-moving.png)

## Sending a log with a bug report

Press **open the log folder** at the bottom of the window. Attach `requests.log` and `queue.db` from that folder, with a screenshot of **Activity**. Neither holds passwords or cookies. The folder is:

| System | Folder |
|---|---|
| Mac | `~/Library/Application Support/au.id.drksci.Pelickan` |
| Windows | `%APPDATA%\drksci\Pelickan\data` |
| Linux | `~/.local/share/pelickan` |

## First open: what your computer will say

These builds are **not code-signed yet**, so each system shows a one-time warning. Pelickan is open source and the files are built by GitHub Actions from this repository; the warning is about the missing paid signature, not a problem found in the file.

**Mac.** Open the `.dmg` and drag Pelickan to Applications. The first time, macOS may say it "can't be opened because Apple cannot check it for malicious software".
1. Try to open Pelickan once and close the message.
2. Open **System Settings → Privacy & Security**, scroll down, and press **Open Anyway** next to Pelickan. Enter your password.
3. Press **Open** on the next message. It will open normally from then on.

(On older macOS, right-click the app, choose **Open**, then **Open** again.)

**Windows.** Run the installer. If a blue "Windows protected your PC" box appears, press **More info**, then **Run anyway**. After that the app installs like any other.

## What signing would take (for Blake, nothing bought yet)

Signing removes those warnings. It needs paid identities, so it waits for a decision.

- **Mac:** an Apple Developer Program membership (US$99 a year) gives a *Developer ID Application* certificate; the app is then notarized by Apple. In GitHub, add repository secrets `APPLE_CERTIFICATE` (the .p12, base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password) and `APPLE_TEAM_ID`. The workflow already passes them to the build; with them set, Tauri signs and notarizes with no other change.
- **Windows:** a code-signing certificate (an OV certificate from a certificate authority, or Azure Trusted Signing, which is cheaper) is needed. SmartScreen trusts a new publisher only after it builds reputation, even with an OV certificate, unless the certificate is EV. Wiring it in means adding the certificate secrets and a signing command to `tauri.conf.json` under `bundle.windows`; that step is not done yet.

Until then the downloads work, with the one-time confirmation above.

## For maintainers

`.github/workflows/desktop-release.yml` runs on every `v*` tag. It builds the `.dmg` (a universal binary) on a Mac runner and the `.exe` and `.msi` on a Windows runner, takes the app version from the tag, and attaches the files to the release that the cargo-dist workflow creates. It also runs on a pull request that changes the workflow, so a broken installer build shows up before a tag. File names carry no version so the links above never change.
