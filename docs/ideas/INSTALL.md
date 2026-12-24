# Installing and running Prisme

This document gathers the ideas for making Prisme easier to install and to run: a package manager (winget, then Scoop and Homebrew), a service started with the session, a Docker image, and the questions still open. The subject was raised on 2026-12-21. Nothing is built yet; the points below are drawn from the documentation of each tool and from the current code, and are to be measured before any of them becomes a decision.

## 1. Where Prisme stands

- Each release provides three executables (`prisme-vX.Y.Z-windows-x86_64.exe`, `prisme-vX.Y.Z-linux-x86_64`, `prisme-vX.Y.Z-macos-universal`) and a file `SHA256SUMS`, attached by the job `release` of `.github/workflows/ci.yaml`. The user downloads one and starts it by hand.
- The executables are not signed: SmartScreen warns on Windows, and macOS needs its quarantine lifted.
- Prisme listens on `127.0.0.1` only; `--listen` refuses a non-local address.
- The data folder is `%APPDATA%\Prisme` on Windows (`--data-dir` to change it).
- On first launch Prisme asks its port and the email address of the user in the terminal (`--setup` asks again). Without an interactive terminal the defaults apply (port 10000, `me@local`).
- The update from the interface (`docs/roadmaps/UPDATE.md`) replaces the executable, keeps `prisme.old`, and restarts Prisme with the same arguments. It is disabled under Docker and in a folder Prisme cannot write (`crates/server/src/updater/platform.rs`): only the warning stays.

## 2. Need

Install with one command, start with the session of the user without a terminal, reach the interface without typing its address, and be updated without friction.

## 3. Package managers

### 3.1 winget (Windows)

winget hosts no file: it publishes a manifest that points to the executable of the release on GitHub.

- The public repository `microsoft/winget-pkgs` holds one folder per package and per version (`manifests/s/sfaut/Prisme/X.Y.Z/`), with YAML files: the installer manifest (URL of the asset, `InstallerSha256`, type, architecture), a version manifest and a locale manifest (name, description, license).
- `winget install sfaut.Prisme` reads the manifest, downloads the executable, checks the SHA256, installs.
- Publication: a pull request on `microsoft/winget-pkgs`, by hand or with `wingetcreate` (`wingetcreate new <url>` the first time, `wingetcreate update --submit` afterwards). A robot validates the manifest (schema, download of the URL, hash, antivirus scan, installation in a virtual machine), then a moderator or the robot merges. The first package takes hours to days, an update often less than an hour.
- Installer type: winget handles `exe`, `msi`, `msix`, `zip` and `portable`. A lone executable is declared `portable`: winget copies it to its own folder and creates a command alias. This type fits Prisme without any installer.
- Signature: not mandatory. SmartScreen may still warn; an executable downloaded by winget often escapes it, because winget checks the hash and does not set the web download mark. To measure.
- The name of the asset changes with each version, so the manifest is generated again at each release: a step of the job `release` runs `wingetcreate update sfaut.Prisme --version X.Y.Z --urls <asset> --submit`. It needs a GitHub token able to open a pull request from a fork of `winget-pkgs`.
- Update from the interface: winget installs in its own folder. If the folder is not writable, Prisme takes it for a managed installation and only warns; the interface then tells to run `winget upgrade sfaut.Prisme`. To check on a real installation.

### 3.2 Later

- Scoop: a manifest of a bucket, without moderation.
- Homebrew: a tap for macOS and Linux.
- A `.deb` package for Debian and Ubuntu.
- An `.msi` installer only if the executables get signed.

## 4. Running as a service

Prisme is a local server that reads the data folder of the user. A service at the level of the user, started with the session, fits it better than a system service.

### 4.1 Windows

- A real Windows service (crate `windows-service`) starts at boot, outside any session, and is managed with `sc` or `services.msc`. It runs under `LocalSystem` by default, with another `%APPDATA%`: `--data-dir` must be set, or the service must run under the account of the user, which needs their password. Installing needs administrator rights (UAC), and the executable must speak the protocol of the service manager (start, stop).
- A scheduled task at logon (`schtasks /create /sc onlogon`), or a shortcut in `shell:startup`: no administrator right, right account, right `%APPDATA%`, no code in Prisme. The simplest variant.

### 4.2 Linux

A systemd user unit, `~/.config/systemd/user/prisme.service`, with `ExecStart=%h/.local/bin/prisme` and `Restart=on-failure`, then `systemctl --user enable --now prisme`. It starts with the session, or at boot with `loginctl enable-linger`. The logs are read with `journalctl --user -u prisme`.

### 4.3 macOS

A `launchd` agent, `~/Library/LaunchAgents/com.prisme.plist` (`RunAtLoad`, `KeepAlive`), loaded with `launchctl bootstrap gui/$UID`.

### 4.4 One command

`prisme service install | uninstall | start | stop | status` writes the right file for the system, with the path of the executable and its options, and calls `schtasks`, `systemctl` or `launchctl`. No new dependency is needed for it, except `windows-service` if a real Windows service is chosen.

### 4.5 Points particular to Prisme

- First launch: without a terminal the defaults apply, so `prisme --setup` runs before the service is installed.
- Update from the interface: Prisme replaces its executable then starts again with the same arguments. Under a supervisor there must be neither a second instance nor a loop of restarts: either Prisme restarts itself as today, or it exits with a code the supervisor restarts (`Restart=always`). To measure.
- The service points to a fixed path of the executable; `prisme.old` stays beside it after an update, and the path does not change.
- Opening the interface: a service opens no browser. A command `prisme open` (or an option `--open`), or a shortcut to `http://prisme.localhost:10000`, does it.
- Logs: systemd and launchd capture them; on Windows they go to a file of the data folder.

## 5. Docker

- A minimal `Dockerfile` (`scratch` or `distroless` with a static Linux executable if possible, else `debian-slim`).
- An image published on GHCR by the CI (`ghcr.io/sfaut/prisme`), tagged `vX.Y.Z` and `latest`, for `amd64` and `arm64`.
- A volume for the data folder; the port is published on `127.0.0.1` of the host only; an example `compose.yaml` for the users.
- Databases of the host: `host.docker.internal`, to document.
- Update: `docker pull`; the interface only warns, as it already does under Docker.
- Prisme refuses a non-local address: inside a container it must listen on `0.0.0.0`, the only address the published port reaches. Allowing it only when a container is detected (`/.dockerenv`, `/run/.containerenv`, already detected by the updater) keeps the rule everywhere else.

## 6. Draft of the plan

Order proposed:

1. The service (`prisme service`), which the other channels also use.
2. winget.
3. Docker, after the decision on the non-local address.
4. Scoop and Homebrew.

Documents to update when the work starts: a new roadmap `INSTALL.md` in `docs/roadmaps/` (decisions and boxes ⬜ / ✅) listed in `docs/README.md`, the section "Installation" of `README.md`, `docs/guides/DEVELOPER.md` (CI and release), `docs/ideas/QUESTIONS.md`.

## 7. Open questions

1. A Windows service or a scheduled task at logon.
2. A non-local listening address, only inside a detected container.
3. Order of the channels: service, then winget, then Docker.
4. Signing the executables before submitting to winget (SmartScreen).
5. Type `portable` of winget, and what the update from the interface does in its folder (to measure).
6. Restart after an update under a supervisor (to measure).
