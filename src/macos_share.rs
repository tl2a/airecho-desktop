//! The macOS Share menu entry (`data/macos/share-extension/`), seen from the app: macOS keeps
//! the extension off until the user turns it on in System Settings. AirEcho never does that
//! itself — it explains it once on a "Send Files from Finder" page before the main window
//! first opens, and Advanced → *Share Menu* opens the same setting later.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use adw::prelude::*;
use adw::gtk::Button;
use adw::{Application, ApplicationWindow};
use gtk4::glib;

/// Opens System Settings where Share Extensions are turned on.
pub const ACTION_OPEN_SHARE_SETTINGS: &str = "open-share-settings";

/// Widget name of the page's window, set in share_intro.blp.
pub const INTRO_WINDOW_NAME: &str = "share-intro";

const EXTENSION_ID: &str = "in.tl2a.airEcho.ShareExtension";
/// General → Login Items & Extensions, at its Extensions list.
const SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.LoginItems-Settings.extension?ExtensionItems";

/// Whether this AirEcho has the extension (a bare `target/debug/airecho` doesn't).
pub fn is_available() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join("PlugIns/ShareExtension.appex")))
        .is_some_and(|extension| extension.is_dir())
}

/// Whether the user turned the extension on. Runs `pluginkit` (~10 ms).
pub fn is_enabled() -> bool {
    Command::new("/usr/bin/pluginkit")
        .args(["-m", "-i", EXTENSION_ID])
        .output()
        .is_ok_and(|output| lists_as_enabled(&String::from_utf8_lossy(&output.stdout)))
}

/// `pluginkit -m` starts a line with `+` (on), `-` (off) or a space (never chosen = off).
fn lists_as_enabled(listing: &str) -> bool {
    listing.lines().any(|line| line.starts_with('+') && line.contains(EXTENSION_ID))
}

pub fn open_settings() {
    match Command::new("/usr/bin/open").arg(SETTINGS_URL).status() {
        Ok(status) if status.success() => {}
        result => eprintln!("[share] could not open System Settings: {result:?}"),
    }
}

/// Whether the page is still to be shown: once per user, and not if there is nothing to do.
pub fn intro_pending() -> bool {
    is_available()
        && !intro_marker().is_none_or(|marker| marker.exists())
        && !is_enabled()
}

/// Empty file that records that the page was shown (AirEcho doesn't save settings yet).
fn intro_marker() -> Option<PathBuf> {
    Some(dirs_next::data_local_dir()?.join(crate::APP_ID).join("share-menu-intro-shown"))
}

fn write_marker(marker: &Path) -> std::io::Result<()> {
    if let Some(dir) = marker.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(marker, "")
}

/// The page. Every way out of it — both buttons and the close button — continues to the
/// main window.
pub fn build_intro_window(app: &Application) -> ApplicationWindow {
    let builder = gtk4::Builder::from_resource("/in/tl2a/airEcho/ui/share_intro.ui");
    let window: ApplicationWindow = builder.object("share_intro_window").expect("share_intro_window");
    let settings_button: Button = builder.object("settings_button").expect("settings_button");
    let not_now_button: Button = builder.object("not_now_button").expect("not_now_button");
    window.set_application(Some(app));

    {
        let window = window.downgrade();
        settings_button.connect_clicked(move |_| {
            finish(&window);
            open_settings(); // last, so System Settings ends up in front
        });
    }
    {
        let window = window.downgrade();
        not_now_button.connect_clicked(move |_| finish(&window));
    }
    window.connect_close_request(|window| {
        finish(&window.downgrade());
        glib::Propagation::Stop // finish() destroyed it
    });
    window
}

fn finish(window: &glib::WeakRef<ApplicationWindow>) {
    let Some(window) = window.upgrade() else { return };
    let Some(app) = window.application() else { return };
    if let Some(Err(error)) = intro_marker().map(|marker| write_marker(&marker)) {
        eprintln!("[share] could not remember that the Share menu page was shown: {error}");
    }
    let _hold = app.hold(); // no window between these two calls
    window.destroy();
    app.activate();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_state_from_pluginkit() {
        assert!(lists_as_enabled("+    in.tl2a.airEcho.ShareExtension(0.6.5)\n"));
        assert!(!lists_as_enabled("     in.tl2a.airEcho.ShareExtension(0.6.5)\n"));
        assert!(!lists_as_enabled("-    in.tl2a.airEcho.ShareExtension(0.6.5)\n"));
        assert!(!lists_as_enabled("  (no matches)\n"));
    }
}
