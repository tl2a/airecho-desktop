//! Advanced → *croc*: shows the version of the croc AirEcho downloaded and updates it. Hidden
//! when AirEcho uses a croc the user installed — that one is theirs to update.

use adw::ActionRow;
use adw::gtk::{Builder, Button};
use adw::prelude::*;
use gtk4::{gio, glib};

use crate::croc_install::{self, Update};

enum Event {
    Progress(f64),
    Finished(Result<Update, String>),
}

pub fn setup_row(builder: &Builder) {
    let Some(croc) = croc_install::managed_croc() else { return };
    let group: adw::PreferencesGroup = builder.object("croc_group").expect("croc_group");
    let row: ActionRow = builder.object("croc_row").expect("croc_row");
    let button: Button = builder.object("croc_update_button").expect("croc_update_button");
    group.set_visible(true);

    {
        let (row, button) = (row.clone(), button.clone());
        button.set_sensitive(false); // until the version is known
        glib::spawn_future_local(async move {
            let version = gio::spawn_blocking(move || {
                if let Some(dir) = croc.parent() {
                    croc_install::remove_replaced(dir);
                }
                croc_install::version(&croc)
            })
            .await;
            row.set_subtitle(match &version {
                Ok(Ok(version)) => version,
                _ => "Not working \u{2014} update to repair it",
            });
            button.set_sensitive(true);
        });
    }

    button.connect_clicked(move |button| {
        button.set_sensitive(false);
        row.set_subtitle("Checking for the latest version\u{2026}");
        let events = start_update();
        let (row, button) = (row.clone(), button.clone());
        glib::spawn_future_local(async move {
            while let Ok(event) = events.recv().await {
                match event {
                    Event::Progress(fraction) => {
                        row.set_subtitle(&format!("Downloading\u{2026} {:.0}%", fraction * 100.0));
                    }
                    Event::Finished(Ok(Update::AlreadyLatest(version))) => {
                        row.set_subtitle(&format!("{version} \u{b7} already the latest"));
                    }
                    Event::Finished(Ok(Update::Updated(version))) => {
                        row.set_subtitle(&format!("{version} \u{b7} updated"));
                    }
                    Event::Finished(Err(message)) => {
                        eprintln!("[croc-update] {message}");
                        row.set_subtitle(&glib::markup_escape_text(&message));
                    }
                }
            }
            button.set_sensitive(true); // the thread is done
        });
    });
}

fn start_update() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("croc-update".into())
        .spawn(move || {
            let result = croc_install::update(|fraction| {
                let _ = tx.send_blocking(Event::Progress(fraction));
            });
            let _ = tx.send_blocking(Event::Finished(result));
        })
        .expect("failed to spawn croc-update thread");
    rx
}
