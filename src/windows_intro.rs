use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use adw::gtk::Button;
use adw::prelude::*;
use adw::{Application, ApplicationWindow};
use gtk4::glib;

pub const INTRO_WINDOW_NAME: &str = "windows-intro";

static INTRO_DISMISSED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub enum IntroKind {
    Store,
    Installer,
}

pub fn pending_intro() -> Option<IntroKind> {
    if INTRO_DISMISSED.load(Ordering::Relaxed) {
        return None;
    }

    let kind = match crate::windows_bundle::current_package_family_name() {
        Ok(Some(_)) => IntroKind::Store,
        Ok(None) => {
            match crate::windows_context_menu::is_enabled() {
                Ok(true) => IntroKind::Installer,
                Ok(false) => return None,
                Err(error) => {
                    eprintln!("[windows] failed to check the installed File Explorer integration: {error}");
                    return None;
                }
            }
        }
        Err(error) => {
            eprintln!("[windows] failed to check Store onboarding status: error {error}");
            return None;
        }
    };

    match marker_path() {
        Ok(marker) if marker.exists() => None,
        Ok(_) => Some(kind),
        Err(error) => {
            eprintln!("[windows] failed to locate File Explorer onboarding marker: {error}");
            None
        }
    }
}

fn marker_path() -> std::io::Result<PathBuf> {
    dirs_next::data_local_dir()
        .map(|directory| {
            directory
                .join(crate::APP_ID)
                .join("windows-file-explorer-intro-shown")
        })
        .ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "Local AppData is unavailable")
        })
}

fn write_marker(marker: &Path) -> std::io::Result<()> {
    if let Some(directory) = marker.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(marker, "")
}

pub fn build_intro_window(app: &Application, kind: IntroKind) -> ApplicationWindow {
    let builder = gtk4::Builder::from_resource("/in/tl2a/airEcho/ui/windows_intro.ui");
    let window: ApplicationWindow = builder
        .object("windows_intro_window")
        .expect("windows_intro_window");
    let store_integration_group: adw::PreferencesGroup = builder
        .object("store_integration_group")
        .expect("store_integration_group");
    let installer_integration_group: adw::PreferencesGroup = builder
        .object("installer_integration_group")
        .expect("installer_integration_group");
    let continue_button: Button = builder.object("continue_button").expect("continue_button");
    let not_now_button: Button = builder.object("not_now_button").expect("not_now_button");
    window.set_application(Some(app));
    store_integration_group.set_visible(matches!(kind, IntroKind::Store));
    installer_integration_group.set_visible(matches!(kind, IntroKind::Installer));

    {
        let window = window.downgrade();
        continue_button.connect_clicked(move |_| finish(&window));
    }
    {
        let window = window.downgrade();
        not_now_button.connect_clicked(move |_| finish(&window));
    }
    window.connect_close_request(|window| {
        finish(&window.downgrade());
        glib::Propagation::Stop
    });
    window
}

fn finish(window: &glib::WeakRef<ApplicationWindow>) {
    let Some(window) = window.upgrade() else {
        return;
    };
    let Some(app) = window.application() else {
        return;
    };
    INTRO_DISMISSED.store(true, Ordering::Relaxed);
    match marker_path().and_then(|marker| write_marker(&marker)) {
        Ok(()) => {}
        Err(error) => {
            eprintln!("[windows] could not remember that the File Explorer page was shown: {error}")
        }
    }
    let _hold = app.hold();
    window.destroy();
    app.activate();
}
