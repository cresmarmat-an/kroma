/*!
    A type sheet in two inks. It shows every font on the computer, and any font file that is
    dropped on it.
*/

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sheet;

fn main() -> kroma::Result {
    let mut sheet = sheet::Sheet::new();
    let app = kroma::app("Fonts")
        .theme(sheet::theme())
        .size(1180.0, 800.0)
        .min_size(1010.0, 770.0);
    sheet::FILES
        .into_iter()
        .fold(app, |app, file| app.add_font(file))
        .run(move |ui| sheet.show(ui))
}
