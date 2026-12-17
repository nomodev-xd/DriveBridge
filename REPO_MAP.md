# Repository map

## Overview

Vue UI <-> Tauri commands and events <-> Rust core <-> rclone <-> Google Drive.

All state lives in the Rust backend. On every change it sends the full `Status` to the UI as the `status` event. Upload progress is sent separately as the `progress` event, about once a second. The UI only renders and calls commands.

## Backend: `src-tauri/src`

| File | What it does |
| --- | --- |
| `main.rs` | Startup, tray, window (900x620, at least 760x520), command list |
| `commands.rs` | All Tauri commands |
| `core.rs` | Shared `Core` state, the `Status` for the UI, publishing |
| `config.rs` | `Config` (`config.json`) and upload `History` (`history.json`) |
| `sync.rs` | File watcher, scheduler, upload loop. 30 s quiet period, 5 min cap, full check every 6 h, retries with backoff. A few changed files are uploaded as a list, anything else gets a full pass |
| `rclone.rs` | Finding rclone (next to the app or in `PATH`) and its version, sign-in, API client, account info, remote text files |
| `ignore.rs` | `.ignore` rules, rclone filters, default template |
| `skiplist.rs` | Editing `.ignore` in an external editor, uploading it on save, deleting newly skipped items from Drive on request |
| `scan.rs` | Size and file type statistics, skipped paths |
| `mount.rs` | Mounting Drive at `~/GoogleDrive` or a free drive letter |
| `badges.rs` | The status file that file managers read |
| `accent.rs` | System accent color |
| `update.rs` | Update check once a day and install, only on Windows and in the AppImage |
| `web.rs` | HTTPS requests and the contributor list from GitHub |

## Frontend: `src`

| File | What it does |
| --- | --- |
| `App.vue` | Header, tabs, window buttons, view switching, theme, motion, error toast |
| `style.css` | Color tokens, shared classes, animations |
| `theme.js` | Material dynamic color from the accent |
| `ripple.js` | Press ripple |
| `format.js` | Sizes, times, counts, daily upload totals |
| `views/Setup.vue` | Sign-in |
| `views/Home.vue` | Account, storage, sync state, statistics |
| `views/Folders.vue` | Skip list, folders, Backup and Mirror, add and remove |
| `views/Activity.vue` | Errors and recent files |
| `views/Settings.vue` | Account, syncing, app settings |
| `views/About.vue` | Version, links, contributors, licenses. Opened from Settings |
| `components/ApiFields.vue` | Client ID and secret fields |
| `components/SignInProgress.vue` | Waiting for the browser during sign-in |
| `components/StorageRing.vue` | Avatar inside the storage ring |
| `components/BarChart.vue`, `Breakdown.vue` | Upload chart, size bars |
| `components/SettingRow.vue`, `Switch.vue`, `Dialog.vue`, `Collapse.vue`, `Icon.vue` | Small shared pieces |

## Commands

`get_status`, `accent_color`, `connect`, `cancel_connect`, `open_sign_in`, `api_client`, `forget_api_client`, `edit_ignore`, `delete_ignored`, `disconnect`, `refresh_account`, `add_folder`, `update_folder`, `remove_folder`, `set_paused`, `sync_now`, `set_upload_limit`, `set_autostart`, `set_custom_titlebar`, `set_animations`, `set_mounted`, `set_updates`, `install_update`, `contributors`, `open_link`, `open_mount`, `open_drive`

## Data

- Config directory, `~/.config/app.drivebridge.desktop` or `%APPDATA%\app.drivebridge.desktop`:
  - `config.json`, `history.json`
  - `rclone.conf` with the token, remote name `drive`
  - `client.conf` with the user's own API keys, kept after sign-out
  - `skip-list.txt`, `skip-list.sent` while `.ignore` is being edited
  - `changes-<id>.txt` while a list of changed files is uploading
- On Drive: `DriveBridge/.ignore` and `DriveBridge/<host name>/<folder>/`.
- Status file: `$XDG_RUNTIME_DIR/drivebridge.status` or `%LOCALAPPDATA%\DriveBridge\status`. Tab separated. A `F root synced syncing` line per folder, then `S path` (skipped), `P path` (pending) and `E path` (failed).

## File manager plugins

| Path | For |
| --- | --- |
| `integrations/linux/drivebridge.py` | Nautilus and Nemo |
| `integrations/dolphin/` | Dolphin, C++ |
| `integrations/windows/` | Explorer, Rust DLL. Logic in `status.rs`, COM in `shell.rs` |

If the status file format changes, update `badges.rs` and all three plugins.

## Packaging

- `assets/`, `src-tauri/icons/`: icons, emblems and the README screenshot.
- `src-tauri/tauri.conf.json`: deb, rpm, AppImage, nsis. The deb and rpm include the Nautilus, Nemo and Dolphin plugins. Build the Dolphin one first with `npm run dolphin`.
- `src-tauri/tauri.windows.conf.json`, `src-tauri/windows/hooks.nsh`: Explorer plugin registration and WinFsp install.
- `src-tauri/capabilities/default.json`: window permissions.
- `packaging/arch/PKGBUILD`: Arch package, built from the release tag.
- `packaging/drivebridge.desktop`: Linux menu entry.
- `packaging/linux/`: deb and rpm install scripts that add or remove the DriveBridge repository.
- `packaging/repository/key.asc`: public key of the APT, RPM and pacman repositories, shipped in the deb and rpm.
- `.github/workflows/build.yml`: runs on every push. One job per system: Debian 13 (deb), Fedora (rpm), Arch (pkg), Ubuntu 22.04 (AppImage), Windows (installer). The AppImage and the Windows installer get the latest rclone at build time. The installer also gets the latest WinFsp. The Debian job runs the checks and makes sure all versions match.
- `.github/workflows/release.yml`: on a `v*` tag, runs the build, publishes the files and `latest.json` (for the updater) as a GitHub release, and rebuilds the APT, RPM and pacman repositories on GitHub Pages.

## Where to change things

- New setting: `config.rs` (field and default), `core.rs` (`Status`), `commands.rs`, the command list in `main.rs`, `Settings.vue`.
- New icon: the list in `components/Icon.vue`.
- New color token: `theme.js` and `style.css`.
- Files that are always skipped: `TEMPORARY` in `ignore.rs`.
