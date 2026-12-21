<h1 align="center">AUUFC BETA v1.0.0</h1>

<p align="center">A useful utility for Codex<br>Check your remaining limits and switch between Codex profiles on Windows.</p>

<p align="center">
  <a href="https://github.com/LinkSyne/AUUFC/releases/download/v1.0.0/AUUFC-Setup-x64.exe"><strong>Download installer</strong></a>
  &nbsp; &nbsp;
  <a href="https://github.com/LinkSyne/AUUFC/releases/download/v1.0.0/AUUFC.exe"><strong>Download portable EXE</strong></a>
  &nbsp; &nbsp;
  <a href="https://github.com/LinkSyne/AUUFC/releases/tag/v1.0.0">Release notes</a>
</p>

<p align="center">Windows 10 and 11 x64 &nbsp; | &nbsp; Russian interface</p>

<p align="center">
  <a href="docs/screenshot.png"><img src="docs/screenshot.png" alt="AUUFC home screen" width="47%"></a>
  <a href="docs/usage.png"><img src="docs/usage.png" alt="Plan, remaining limits, reset timers and token totals" width="47%"></a>
</p>

> [!WARNING]
> This is a beta. The EXE files are unsigned. Codex updates can affect profile switching and usage reports. AUUFC is independent of OpenAI.

I got tired of digging through settings to see how much of the weekly limit was left, and of logging out and back in every time I wanted to use another account.

## Account screens

<p align="center">
  <a href="docs/accounts.png"><img src="docs/accounts.png" alt="Choose a saved Codex profile" width="31%"></a>
  <a href="docs/add.png"><img src="docs/add.png" alt="Add an account using the browser" width="31%"></a>
  <a href="docs/rename.png"><img src="docs/rename.png" alt="Edit the local profile name" width="31%"></a>
</p>

The screenshots use sample accounts and usage data. Select an image to open it at full size.

## Getting started

1. Open the Windows version of Codex and sign in. AUUFC uses a local Codex CLI with [App Server](https://developers.openai.com/codex/app-server/) support. The reference version is 0.179.0.
2. Run `AUUFC-Setup-x64.exe` for a per-user installation. Leave **Открывать AUUFC при запуске Codex** checked to enable the watcher. For manual use, run the portable `AUUFC.exe`.
3. Choose **Посмотреть информацию о токенах** for the plan, remaining five-hour and weekly limits, local reset times, credits, lifetime tokens and peak daily tokens. While this page is open, AUUFC polls once a second over a single local connection. Slow requests finish before the next poll. Connection errors trigger a retry with increasing delays. Unavailable values are marked «Нет данных».
4. Choose **Переключиться на другой аккаунт**. Use **Переименовать** to label the default profile. Select **Добавить аккаунт**, choose **Войти через браузер** and complete the browser login with your other account. AUUFC assigns a local name automatically. Use **Переименовать** to edit it. Check the email in Codex before starting work.

## How switching works

AUUFC brings the selected profile's window to the front. Opening a closed profile takes the normal application startup time. The default profile keeps the current Codex configuration. Each extra profile has its own `CODEX_HOME`, `CODEX_ELECTRON_USER_DATA_PATH` and Electron user data directory. History, settings and extensions can differ. Switching windows leaves any running tasks in the other window alone.

This is experimental. The tested server reported `supportsChatgptAccountSwitching: false`. There is no in-place account replacement in an existing thread. A build that ignores profile paths may open the default account. If that happens, stop and check the signed-in account. If a session expires, Codex can require a new sign-in.

## Startup and removal

The final setup screen can open AUUFC immediately, even if Codex is closed. The optional watcher runs as `AUUFC.exe --watch` at sign-in and after installation. It checks visible Codex desktop windows roughly every 1.2 seconds and opens one AUUFC window when Codex appears. Closing AUUFC leaves the watcher running. Closing and reopening a minimized window can also trigger detection. Disable AUUFC in Windows Startup Apps and run `AUUFC.exe --stop` to stop both processes, or uninstall it in Windows Settings.

## Project layout

| Path | Contents |
| --- | --- |
| [src/main.rs](src/main.rs) | Window, startup and command-line modes |
| [src/ui.rs](src/ui.rs) | Russian interface, profile list and reset timers |
| [src/codex.rs](src/codex.rs) | Local JSON-RPC requests, browser login and usage |
| [src/accounts.rs](src/accounts.rs) | Profile metadata and desktop selection |
| [native/sys.cpp](native/sys.cpp) | Registry, process detection, window activation and watcher |
| [installer/AUUFC.iss](installer/AUUFC.iss) | Per-user Inno Setup installer |

## Building

Use Windows 10 or 11 x64, [Rust](https://rustup.rs) with the MSVC toolchain, Visual Studio Build Tools with Desktop development with C++ and the Windows SDK. Install [Inno Setup](https://jrsoftware.org/isdl.php) with Russian language files for the installer. The app uses OpenGL and the Windows Segoe UI fonts.

```powershell
git clone https://github.com/LinkSyne/AUUFC.git
cd AUUFC
cargo test --locked --release
cargo build --locked --release
ISCC.exe installer\AUUFC.iss
```

`build.rs` compiles the C++ code and embeds the icon. Outputs are `target\release\auufc.exe` and `dist\AUUFC-Setup-x64.exe`. Optional live tests use `cargo test --release -- --ignored` with a visible Codex window and a signed-in plan that returns both limits and token usage.

## Privacy

- AUUFC requests `account/read`, `account/rateLimits/read` and `account/usage/read` from a local Codex app server. Login runs through `account/login/start` in your default browser. Codex handles authentication and connects to its services.
- `HKCU\Software\AUUFC\Profiles` stores display labels and local directory IDs. The optional startup entry lives in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Treat `%LOCALAPPDATA%\AUUFC\profiles` as private. Codex can store login credentials and history there. Never share or commit the folder. The uninstaller preserves profiles and labels. To remove them, sign out inside each extra Codex window, close those windows and delete only the AUUFC profile folder and the AUUFC registry key.
- The code has not been audited. Use it at your own risk.

## License

MIT. See [LICENSE](LICENSE).
