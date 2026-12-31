# Architecture

How AirEcho is put together. For the croc side in detail see
[receiver.md](receiver.md); for platform-specific choices see
[platform-decisions.md](platform-decisions.md).

## Overview

```
┌───────────────────────────── GTK main thread ─────────────────────────────┐
│                                                                            │
│  AdwApplication ── app actions (the app's state) ──┬── window              │
│     │  │           enabled, tray, relay-mode, …    ├── tray menu           │
│     │  └─ open(files) ◀── Finder / Nautilus /      └── shortcuts           │
│     │                     airecho <files>                           │
│     ├── Tray (tray.rs)                                                     │
│     ├── clipboard watcher (clipboard.rs) ── copied text ──┐                │
│     └── Transfers (transfers.rs) ◀───────────────────────┘                │
│            │  one croc code: receive OR send             notification.rs  │
│            ▼                          ▲ events (async-channel)             │
└────────────┼──────────────────────────┼────────────────────────────────────┘
             ├── croc-receive thread: receive_loop (receiver.rs) runs croc again and again
             └── croc-send thread:    run_send (sender.rs), one `croc send` at a time
```

| File | Responsibility |
|---|---|
| `src/main.rs` | Startup, app actions, window wiring, `open` → send files |
| `src/transfers.rs` | Receive/send coordination: pause receiving, send queue, no echo |
| `src/receiver.rs` | The croc receive loop on a background thread; parses croc's output |
| `src/sender.rs` | One `croc send` (text or files) on a background thread |
| `src/setup.rs`, `src/croc_install.rs` | First-start window that downloads croc; everything else waits for it |
| `src/croc_update.rs` | Advanced → *croc*: version and *Update* for the downloaded croc |
| `src/croc_names.rs` | Sends files whose names croc refuses under safe names (staged hard links) |
| `src/clipboard.rs` | Write received text; watch for text the user copies |
| `src/macos_services.rs` | Finder → Services → *Send with AirEcho* (macOS) |
| `data/macos/share-extension/` | *AirEcho* in the macOS Share menu: a separate sandboxed bundle that opens the files with the app |
| `src/macos_share.rs` | One-time page about the Share menu, and whether the entry is on (macOS) |
| `src/macos_bundle.rs` | Release `.app` only: points GTK at the libraries' data bundled in `Contents/Resources` |
| `src/tray.rs` | Tray / menu bar icon and menu |
| `src/notification.rs` | System notifications (Linux: gio, macOS: notify-rust) |
| `data/ui/window.blp` | The window (Blueprint) |

## App state lives in actions

Every piece of app-wide state is a **stateful `gio::SimpleAction`** registered on the
application in `setup_app()`:

| Action | Type | Default | Used by |
|---|---|---|---|
| `app.enabled` | bool | `true` | power toggle (Home), tray *Enable*; starts/stops the receiver |
| `app.tray` | bool | `true` | Advanced → *Show in System Tray* |
| `app.relay-mode` | string | `local` | `local` / `own-relay` / `public-relay` |
| `app.relay-address` | string | `""` | Own Relay, `host:port` |
| `app.relay-password` | string | `""` | Own Relay |
| `app.receive-code` | string | built-in default | croc code, ≥ 6 characters |
| `app.sender-ip` | string | `""` | Local mode, optional manual `host[:port]` override for automatic discovery |
| `app.send-clipboard` | bool | `true` | Advanced → *Send Copied Text* |
| `app.send-files` | — | | Advanced → *Send Files…* (file chooser) |
| `app.show-window`, `app.quit` | — | | tray *Settings* / *Quit*, `Ctrl/Cmd+Q` |

Why actions:

- **One source of truth.** The power toggle is bound in Blueprint with
  `action-name: "app.enabled"`; the tray menu activates the same action; both always agree
  without extra code.
- **Validation in one place.** Every setting's `change_state` handler validates the value
  (e.g. code length) and ignores invalid ones; the UI marks the field with the `error`
  style when its value didn't stick.
- **Side effects in one place.** An accepted receiver setting restarts the receive loop;
  `app.enabled` also updates the tray icon and sends the "enabled" notification;
  `app.tray` creates or removes the tray.

The window reads the current action states when it is built, so it always shows the
current values.

## Lifecycle

- **startup** (once per process): tray, actions, notification permission (macOS), Finder
  Services provider (macOS), clipboard watcher, receiver start (AirEcho starts enabled).
- **open** (files handed to AirEcho): `Transfers::send_files` — the window is not shown.
  On Linux a second `airecho <files>` forwards them to the running instance over
  D-Bus. On macOS GApplication can't detect a running instance (no D-Bus), so files must
  come through LaunchServices (Finder Share / Open With / Services), which GTK delivers to the
  running process.
- **activate** (each launch / tray *Settings*): `show_window()` presents the one window,
  creating it on first use — never a second one.
- **close button**: hides the window while the tray is on (`Propagation::Stop`); with the
  tray off it closes normally and the app exits.
- **quit**: `app.quit()` → shutdown drops the tray (icon + hold guard), stops the receiver
  and kills a running `croc send` → the process exits with nothing left running.

The tray keeps an `ApplicationHoldGuard`, which is what keeps the process alive while
every window is hidden.

## Threads and events

| Thread | What runs there |
|---|---|
| GTK main thread | everything touching widgets, actions, clipboard, notifications |
| `croc-receive` | `receive_loop`: spawn croc, watch it, wait for the next poll |
| `croc-send` | `run_send`: one `croc send`, watched until delivered / timed out / cancelled |
| two reader threads per croc run | drain croc's stdout and stderr (a full pipe would block croc) |
| tray menu thread (Linux `ksni`) | tray-icon delivers menu clicks here |

Crossing to the main thread:

- **Receiver → UI:** `ReceiverEvent` (`Received(names)`, `Text(text)`, `Failed(msg)`) over an
  `async-channel`, consumed by a `glib::spawn_future_local` future. It wakes only when an
  event arrives — no polling.
- **Tray → app:** the menu item id is the action name; the click handler forwards only that
  string with `glib::idle_add_once`, which then activates `app.<id>` on the main thread.
- **Sender → UI:** one `SendOutcome` per send over an `async-channel`; `Transfers` reports it
  and starts the next send (or resumes receiving).
- **macOS notifications:** sent with notify-rust's async API from a future on the GTK loop.
- **macOS clipboard watching:** a 500 ms GLib timeout on the main thread (no thread).

Stopping the receiver sets an `AtomicBool`; the loop notices within 200 ms, kills croc and
exits, so turning AirEcho off never blocks the UI.

## UI

One `Adw.ApplicationWindow` with a `ViewStack` of two tabs, switched from the header bar
(or a bottom bar on narrow windows). The header's trailing menu opens About AirEcho or
quits the application:

- **Home:** the power toggle and a status line.
- **Advanced:** receive settings (relay mode, relay address/password, sender IP, receive
  code, save folder), *Send* (*Send Copied Text*, *Send Files…*) and *Show in System Tray*. Rows that don't apply to the selected mode
  are hidden.

Text fields apply on Enter or ✓. Toasts confirm saves and report received transfers.
Coding patterns: [gtk4-libadwaita-patterns.md](gtk4-libadwaita-patterns.md).
