<h1 align="center">AUUFC</h1>

<p align="center">A useful utility for Codex.<br>Your plan, your limits and your accounts in one window.</p>

<!-- <p align="center"><img src="docs/screenshot.png" alt="AUUFC window" width="720"></p> -->

> [!WARNING]
> Early development. Not affiliated with or endorsed by OpenAI. A Codex update can break things this tool relies on.

I got tired of digging through settings to see how much of the weekly limit was left, and of logging out and back in every time I wanted to use another account. AUUFC does both in a single window.

## Features

- **Plan and limits.** Subscription type, weekly limit, how much is left and when it resets.
- **Account switching.** Keep several accounts in a list and switch Codex to any of them with a click. No re-login, no waiting.
- **Small.** One exe. The window is Rust. Only the part that touches Windows (registry, processes) is C++.

The window is dark, with the account list on the left and details of the selected account on the right.

## Project layout

| Path | Contents |
| --- | --- |
| [`src/`](src) | Rust: window, reading plan and limits, account list, switching |
| [`native/`](native) | C++: registry access, closing and starting Codex |

```
src/main.rs        window and startup
src/ui.rs          everything that gets drawn
src/codex.rs       plan, limits, time until reset
src/accounts.rs    saved accounts and switching
native/sys.cpp     registry, closing and starting Codex
```

`build.rs` compiles `sys.cpp` together with the Rust code, so a plain `cargo build` builds everything.

## How switching works

```
click on an account
  -> accounts.rs asks sys.cpp to close Codex
  -> the saved session of that account is put in place
  -> sys.cpp starts Codex again
  -> the window shows the new account and its limits
```

## Building

You need Windows, [Rust](https://rustup.rs) and a C++ compiler (MSVC from Visual Studio Build Tools).

```
git clone https://github.com/linksyne/auufc
cd auufc
cargo build --release
```

The binary ends up in `target/release/`.

## Security

> [!CAUTION]
> A saved session is a key to an account. Treat it like a password and never commit or share the profiles folder.

- Sessions are stored locally and never leave your machine. The tool does not talk to any server other than the ones Codex itself uses.
- The tool changes Codex data on disk and in the registry. If something goes wrong, close Codex and sign in the normal way.
- The code has not been audited. Use it at your own risk.

## Open questions

- **Where Codex keeps its session.** Files, registry or browser data. How switching works depends on this, and it is still being checked.
- **Where to get limits from.** The source has to survive Codex updates.
- **Other platforms.** Windows only for now, because of the registry. Linux and macOS later, maybe.

## License

MIT. See [LICENSE](LICENSE).
