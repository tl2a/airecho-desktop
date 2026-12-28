//! Welcome window for a first start without croc. AirEcho stays behind it — no tray icon,
//! no receiving, no main window — until croc is downloaded. Cancelling quits the app.

use adw::prelude::*;
use adw::gtk::{Button, Label, ProgressBar};
use adw::{Application, ApplicationWindow};
use gtk4::glib;

use crate::{croc_install, receiver};

/// Activated once croc is available: starts everything `setup_app` held back.
pub const ACTION_FINISH_SETUP: &str = "finish-setup";

enum Event {
    Progress(f64),
    Finished(Result<(), String>),
}

pub fn build_window(app: &Application) -> ApplicationWindow {
    let builder = gtk4::Builder::from_resource("/in/tl2a/airEcho/ui/setup.ui");
    let window: ApplicationWindow = builder.object("setup_window").expect("setup_window");
    let progress_bar: ProgressBar = builder.object("progress_bar").expect("progress_bar");
    let error_label: Label = builder.object("error_label").expect("error_label");
    let download_button: Button = builder.object("download_button").expect("download_button");
    let cancel_button: Button = builder.object("cancel_button").expect("cancel_button");

    window.set_application(Some(app));
    window.set_default_widget(Some(&download_button));

    {
        let window = window.downgrade();
        cancel_button.connect_clicked(move |_| {
            if let Some(window) = window.upgrade() {
                window.close();
            }
        });
    }
    // Quitting ends the process, and with it a download in progress
    window.connect_close_request(|window| {
        if let Some(app) = window.application() {
            app.quit();
        }
        glib::Propagation::Proceed
    });

    let window_ref = window.downgrade();
    download_button.connect_clicked(move |button| {
        // Installed by hand in the meantime (e.g. after a failed download)?
        if receiver::find_croc().is_some() {
            finish(&window_ref);
            return;
        }
        button.set_sensitive(false);
        error_label.set_visible(false);
        progress_bar.set_fraction(0.0);
        progress_bar.set_visible(true);

        let events = start_download();
        let (window_ref, button) = (window_ref.clone(), button.clone());
        let (progress_bar, error_label) = (progress_bar.clone(), error_label.clone());
        glib::spawn_future_local(async move {
            while let Ok(event) = events.recv().await {
                match event {
                    Event::Progress(fraction) => progress_bar.set_fraction(fraction),
                    Event::Finished(Ok(())) => finish(&window_ref),
                    Event::Finished(Err(message)) => {
                        eprintln!("[croc-install] {message}");
                        progress_bar.set_visible(false);
                        error_label.set_label(&message);
                        error_label.set_visible(true);
                        button.set_label("Try Again");
                        button.set_sensitive(true);
                    }
                }
            }
        });
    });

    window
}

fn start_download() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("croc-install".into())
        .spawn(move || {
            let result = croc_install::install(|fraction| {
                let _ = tx.send_blocking(Event::Progress(fraction));
            });
            let _ = tx.send_blocking(Event::Finished(result.map(|_| ())));
        })
        .expect("failed to spawn croc-install thread");
    rx
}

/// Replace the setup window with the running app.
fn finish(window: &glib::WeakRef<ApplicationWindow>) {
    let Some(window) = window.upgrade() else { return };
    let Some(app) = window.application() else { return };
    let _hold = app.hold(); // no window between these two calls
    app.activate_action(ACTION_FINISH_SETUP, None);
    window.destroy();
    app.activate();
}
