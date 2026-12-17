<p align="center">
  <img src="assets/drivebridge.png" width="96" alt="">
</p>

<h1 align="center">DriveBridge</h1>

<p align="center">Backs up your folders to Google Drive. For Linux and Windows.</p>

<p align="center">
  <img src="assets/screenshot.png" width="760" alt="DriveBridge home screen">
</p>

## What it does

- Uploads the folders you choose to `My Drive/DriveBridge/<computer name>/`.
- Uploads only from the computer to Drive. Nothing is downloaded back.
- Shows all of Google Drive as a folder: `~/GoogleDrive` on Linux, a drive letter on Windows.
- Marks files as synced, syncing or failed in Dolphin, Nautilus, Nemo and Windows Explorer.

## Install

Download the file for your system from [Releases](https://github.com/nomodev-xd/DriveBridge/releases).

| System | File | How to install |
| --- | --- | --- |
| Debian 13 or newer, Ubuntu 25.04 or newer | `.deb` | `sudo apt install ./DriveBridge_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./DriveBridge-*.rpm` |
| Any other Linux | `.AppImage` | `chmod +x DriveBridge_*.AppImage`, then run it |
| Windows | `-setup.exe` | Run it |

Everything DriveBridge needs is installed with it.

On Arch Linux, add the DriveBridge repository and install from it:

```sh
curl -fsSL https://nomodev-xd.github.io/DriveBridge/key.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key DC09A046615C04CED4F2C3F7AD0597B23A783FE8
printf '\n[drivebridge]\nServer = https://nomodev-xd.github.io/DriveBridge/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu drive-bridge
```

File status icons need your file manager's plugin support:

| File manager | Package |
| --- | --- |
| Dolphin | `kio` |
| Nautilus | `python3-nautilus` on Debian and Ubuntu, `nautilus-python` on Fedora and Arch |
| Nemo | `nemo-python` |
| Windows Explorer | Nothing. Sign out of Windows and back in once after installing. |

The AppImage does not show file status icons.

## Updates

| Installed from | How it updates |
| --- | --- |
| `.deb` | Installing it adds the DriveBridge repository, so updates come with `sudo apt upgrade` |
| `.rpm` | Installing it adds the DriveBridge repository, so updates come with `sudo dnf upgrade` |
| `.AppImage`, Windows | DriveBridge checks once a day and shows **Update and restart** on the Home tab |
| Arch Linux repository | Updates come with `sudo pacman -Syu` |

## First start

1. Click **Use my own API keys** and paste your keys. See [API keys](#api-keys).
2. Click **Sign in with Google** and allow access in the browser.
3. Open the **Folders** tab. Desktop, Documents, Downloads, Music, Pictures and Videos are on by default. Turn off the ones you don't need, or click **Add folder** to add another one.

You can skip step 1, but then DriveBridge uses rclone's shared keys, and uploads will often be slowed down by Google.

## API keys

1. Open [Google Cloud Console](https://console.cloud.google.com) and create a project.
2. Go to **APIs & Services**, find **Google Drive API** and enable it.
3. Open **OAuth consent screen**, choose **External**, fill in the required fields and click **Publish app**. If you leave it in testing mode, you will have to sign in again every 7 days.
4. Open **Credentials**, click **Create credentials**, choose **OAuth client ID** and the type **Desktop app**.
5. Copy the **Client ID** and **Client secret** into DriveBridge.

To change the keys later, sign out in **Settings** first.

## How syncing works

**Modes.** Each folder has one of two modes, set in the **Folders** tab:

- **Backup**: files deleted on the computer stay on Drive. This is the default.
- **Mirror**: files deleted on the computer are moved to the Drive trash.

**When.** A changed folder uploads 30 seconds after the last change, and no later than 5 minutes after the first one. All folders are also checked when the app starts and every 6 hours. If an upload fails, it is retried after 5 minutes, then less often, at most once an hour.

**Skipping files.** Click **Skip files and folders** in the **Folders** tab. A text file opens. Write one rule per line and save:

```
node_modules
*.iso
Documents/GitHub
!keep.iso
```

| Rule | Skips |
| --- | --- |
| `node_modules` | every folder or file named `node_modules` |
| `*.iso` | every `.iso` file |
| `Documents/GitHub` | the `GitHub` folder inside `Documents` |
| `!keep.iso` | nothing: it brings `keep.iso` back |

The rules are stored on Drive and used by all your computers. Files that were uploaded before you added a rule stay on Drive. Temporary files and symlinks are always skipped.

## Build from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22 and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

Run in development mode:

```sh
npm install
npm run tauri dev
```

Build a `.deb` (for `.rpm` use `--bundles rpm`):

```sh
npm install
npm run dolphin
npm run tauri build -- --bundles deb
```

`npm run dolphin` needs `cmake`, `extra-cmake-modules`, Qt 6 and KF6 KIO development packages.

## Releases

GitHub Actions builds all packages on every push. To publish a release, set the same version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` and `packaging/arch/PKGBUILD`, then push a tag with that version, for example `v0.1.0`.

A release also updates the APT, RPM and pacman repositories on GitHub Pages. It needs these repository secrets:

| Secret | What it is |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Signs Windows and AppImage updates. The public key is `plugins.updater.pubkey` in `src-tauri/tauri.conf.json` |
| `REPO_SIGNING_KEY` | Private GPG key that signs the APT, RPM and pacman repositories. The public key is `packaging/repository/key.asc` |

GitHub Pages must be set to deploy from GitHub Actions.

## License

[MIT](LICENSE). Icons are based on [Material Symbols](https://github.com/google/material-design-icons) by Google, Apache License 2.0.
