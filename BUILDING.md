# Building Pinshot

Build on Windows x64 with stable Rust (MSVC target), Visual Studio Build Tools with the C++ workload, and a Windows 10 or 11 SDK. The build script finds `rc.exe` under Windows Kits. Use PowerShell 7 from the repository root.

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked -- --test-threads=1
cargo build --release --locked
```

The executable is `target\release\pinshot.exe`. Use `--tray` for a quiet start. A second quiet launch exits. `--test-hotkey` checks the configured primary capture shortcut (Print Screen by default) without capturing a screenshot (0 registered, 2 disabled or unavailable, 1 initialization error).

### Tests

```powershell
cargo test --release --locked -- --include-ignored --nocapture --test-threads=1
```

The extra tests measure frame times and encoding. The Win32 test creates its own non-interactive window station, desktop and clipboard in a child process. It refuses to run on a visible station. It needs permission to create a private station. The dialog and editor tests use this station. A simulated registrar tests shortcut conflicts and rollback because Windows requires an interactive station to register system-wide hotkeys. Tests use the synthetic fixture `tests/sample.png`. They do not send screenshots to the network or a physical printer. Rendered examples go to `artifacts\rust`.

### Packaging

For distribution, remap build paths, build the release executable and install the pinned WiX CLI and its two extensions. The packaging script reads the version from the executable. Run the extension commands under `artifacts` so WiX resolves the local cache. WiX requires the .NET SDK.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=home","--remap-path-prefix=$PWD=pinshot") -join [char]31
cargo build --release --locked
dotnet tool install wix --version 4.0.6 --tool-path artifacts\wix
$env:PATH = "$PWD\artifacts\wix;$env:PATH"
$env:DOTNET_ROLL_FORWARD = "Major"
Push-Location artifacts
wix extension add WixToolset.UI.wixext/4.0.6 WixToolset.Util.wixext/4.0.6
Pop-Location
.\packaging\build.ps1
```

Publish `Pinshot-x64.msi`, `Pinshot-x64.zip` and `SHA256SUMS.txt` from `artifacts\dist`. Keep debugger databases local. The MSI installs for the current user. It adds no desktop shortcut. Pinshot stores preferences in `HKCU\Software\Pinshot` and, if enabled, its own `Pinshot` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

The static landing page lives in `docs/` and uses local assets only. Serve it from that directory on GitHub Pages. The online demo edits an example in the browser and accepts no file uploads.
