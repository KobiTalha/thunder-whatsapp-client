# ⚡ ThunderWhatsApp

[![Rust](https://img.shields.io/badge/rust-1.100%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![egui](https://img.shields.io/badge/UI-egui%200.31-blue)](https://github.com/emilk/egui)
[![whatsapp-rust](https://img.shields.io/badge/protocol-whatsapp--rust%200.8-green)](https://github.com/oxidezap/whatsapp-rust)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)](https://github.com/KobiTalha/thunder-whatsapp-client)

**ThunderWhatsApp** is a fast, native WhatsApp desktop client written in Rust.
No browser engine. No Electron. No hand-written WhatsApp protocol code.

It links to your phone as a companion device — the same approach as
[ZapFast](https://github.com/crmne/zapfast) — and renders everything with
[egui](https://github.com/emilk/egui), an immediate-mode GUI that starts
in milliseconds and sips memory.

> **Status:** v0.1.0 — early, working foundation. QR pairing, live text
> messages and sending all work. Media, replies, history sync and calls
> are on the [roadmap](#-roadmap).

---

## ✨ Features

| Feature | Status |
| --- | --- |
| QR-code pairing (companion-device linking) | ✅ |
| Persistent session — pair once, reuse forever | ✅ |
| Live incoming text messages, grouped by chat | ✅ |
| Send text messages by phone number | ✅ |
| Native desktop UI (egui, no webview) | ✅ |
| Pair-code login (8-character code) | 🔜 |
| Chat list from history sync | 🔜 |
| Replies & reactions | 🔜 |
| Media (images, files) | 🔜 |
| Voice & video calls | 🔜 |
| Multi-account support | 🔜 |

## 🚀 Quick start

### Prerequisites

- **Rust 1.100+** — install via [rustup](https://rustup.rs):
  ```sh
  rustup default stable
  ```
- **Windows:** the Visual Studio C++ build tools (the linker `cargo`
  needs). The `cargo` error message will tell you if they are missing.
- **Linux:** a C compiler and the usual X11/Wayland dev libraries
  (`gcc`, `libxkbcommon`, … — see the
  [eframe setup guide](https://github.com/emilk/egui/tree/main/crates/eframe)
  for your distro).

### Run

```sh
git clone https://github.com/KobiTalha/thunder-whatsapp-client.git
cd thunder-whatsapp-client
cargo run
```

The first build downloads dependencies and takes a few minutes; later
runs are fast.

### Pair your phone

1. The app window shows a **QR code** on first run.
2. On your phone: WhatsApp → **Settings → Linked devices → Link a device**.
3. Scan the code. Your session is saved to `whatsapp.db` next to the
   binary — the next launch skips the QR step entirely.

### Send a message

Type a phone number **with country code** in the `To:` field
(e.g. `8801XXXXXXXXX`), write your message, press **Enter** or **Send**.

## 🏗️ Architecture

ThunderWhatsApp keeps the UI and the protocol strictly apart, the way
ZapFast does — the UI never touches the network, the backend never
touches a widget. The two sides communicate only through two channels:

```text
┌──────────────────────────────────┐   Command (send)    ┌──────────────────────────────┐
│  egui UI — main thread           │ ───────────────────►  │  tokio runtime — own thread  │
│  src/main.rs (ThunderApp)        │ ◄───────────────────  │  whatsapp-rust Bot           │
│  chat list · QR view · composer  │   Event (qr / msg /   │  SqliteStore (whatsapp.db)   │
└──────────────────────────────────┘   status)            └──────────────────────────────┘
```

- **`whatsapp-rust`** speaks the WhatsApp protocol: QR pairing,
  end-to-end encrypted messages, session persistence.
- **`tokio`** runs the `Bot` on its own thread.
- **`egui` / `eframe`** render the native window on the main thread.
- **`qrcode`** turns the pairing string into pixels for the QR view.

```text
thunder-whatsapp-client/
├── Cargo.toml          # crate metadata & dependencies
├── src/
│   └── main.rs         # UI (ThunderApp) + backend (run_backend)
├── .gitignore
├── LICENSE             # MIT
└── README.md
```

## 🛠️ Development

```sh
cargo check        # fast type-check, no codegen
cargo build        # debug build
cargo build --release   # optimised binary (target/release/thunder-whatsapp)
cargo fmt          # format
cargo clippy -- -D warnings   # lint
```

## 🗺️ Roadmap

1. **Pair-code login** — `Bot::builder().with_pair_code(...)` so you can
   link with an 8-character code instead of a QR code (see the library's
   `examples/demo.rs`).
2. **Real chat list** — read chats from history sync / the SQLite store
   instead of building the list from live messages only.
3. **Replies & reactions** — `ctx.reply(...)`, `ctx.react(...)` in the
   message handler, plus a reply button in the UI.
4. **Media** — send/receive images with the library's media upload and
   download, thumbnails in the chat view.
5. **Calls** — the library's optional `voip` feature (native relay
   transport, Opus audio).
6. **Packaging** — release binaries and an installer per OS.

## ⚠️ Disclaimer

ThunderWhatsApp is an **unofficial, independent project**. It is not
affiliated with, endorsed by, or connected to WhatsApp Inc. or Meta
Platforms, Inc.

Using an unofficial client may violate WhatsApp's Terms of Service and
could lead to account suspension. **Use a spare number for testing**
until you are comfortable with the risk.

Also note: `whatsapp-rust`'s own support matrix lists Windows and macOS
as *unqualified* — Linux is the maintained target. It generally builds
and runs fine on Windows (ZapFast ships Windows builds from the same
library), but upstream does not guarantee it.

## 🤝 Contributing

Issues and pull requests are welcome. For larger changes, please open an
issue first to discuss what you'd like to change.

## 📄 License

MIT — see [LICENSE](LICENSE).

## 🙏 Acknowledgements

- [whatsapp-rust](https://github.com/oxidezap/whatsapp-rust) — the
  protocol library this client is built on.
- [ZapFast](https://github.com/crmne/zapfast) — the inspiration and the
  architecture reference.
- [egui](https://github.com/emilk/egui) — the immediate-mode GUI.
