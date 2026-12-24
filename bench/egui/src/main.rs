//! The counter in egui.

use eframe::egui;

fn main() -> eframe::Result {
    let mut count = 0;
    let mut options = eframe::NativeOptions::default();
    options.viewport.inner_size = Some(egui::vec2(720.0, 480.0)); // Window size
    eframe::run_ui_native("Counter", options, move |ui, _frame| {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(format!("Count: {count}"));
            if ui.button("Add one").clicked() {
                count += 1;
            }
        });
    })
}
