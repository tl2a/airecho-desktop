use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use adw::gtk::{Button, Picture};
use adw::prelude::*;
use adw::{Application, ApplicationWindow};
use gtk4::glib;

pub const INTRO_WINDOW_NAME: &str = "linux-intro";

static INTRO_DISMISSED: AtomicBool = AtomicBool::new(false);

pub fn intro_pending() -> bool {
    if INTRO_DISMISSED.load(Ordering::Relaxed) {
        return false;
    }

    match marker_path() {
        Ok(marker) => !marker.exists(),
        Err(error) => {
            eprintln!("[linux] failed to locate file-manager onboarding marker: {error}");
            false
        }
    }
}

fn marker_path() -> std::io::Result<PathBuf> {
    dirs_next::data_local_dir()
        .map(|directory| {
            directory
                .join(crate::APP_ID)
                .join("linux-file-manager-intro-shown")
        })
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "local data directory is unavailable",
            )
        })
}

fn write_marker(marker: &Path) -> std::io::Result<()> {
    if let Some(directory) = marker.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(marker, "")
}

pub fn build_intro_window(app: &Application) -> ApplicationWindow {
    let builder = gtk4::Builder::from_resource("/in/tl2a/airEcho/ui/linux_intro.ui");
    let window: ApplicationWindow = builder
        .object("linux_intro_window")
        .expect("linux_intro_window");
    let picture: Picture = builder
        .object("file_manager_screenshot")
        .expect("file_manager_screenshot");
    let continue_button: Button = builder.object("continue_button").expect("continue_button");
    let not_now_button: Button = builder.object("not_now_button").expect("not_now_button");

    let image = glib::Bytes::from_static(include_bytes!(
        "../docs/assets/file-manager-integration.png"
    ));
    let texture = gtk4::gdk::Texture::from_bytes(&image)
        .expect("failed to load file-manager integration screenshot");
    picture.set_paintable(Some(&texture));

    window.set_application(Some(app));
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
            eprintln!("[linux] could not remember that the file-manager page was shown: {error}")
        }
    }
    let _hold = app.hold();
    window.destroy();
    app.activate();
}
