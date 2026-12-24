//! The screens behind the PC and phone checks.

mod counter;
mod letters;
#[cfg(target_os = "android")]
mod phone;

use kroma::{Length, Theme, Ui};

/// Everything a PC user should look at: sharp letters, and one counter with two buttons.
pub fn pc(ui: &mut Ui, count: &mut i32) {
    ui.row(|ui| {
        for theme in [Theme::light(), Theme::dark()] {
            ui.themed(&theme, |ui| {
                ui.card(letters::samples).width(Length::Fill(1.0));
            });
        }
    })
    .width(Length::Fill(1.0));
    counter::counter(ui, count);
}

/// Where Android starts the phone check.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: kroma::AndroidApp) {
    let mut phone = phone::Phone::new(android.clone());
    if let Err(error) = kroma::app("Kroma check")
        .android(android)
        .run(move |ui| phone.show(ui))
    {
        // Android puts this in its log.
        eprintln!("the phone check stopped: {error}");
    }
}
