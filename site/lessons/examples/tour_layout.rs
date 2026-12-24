use kroma::{Align, Length, Ui};

const FILES: [(&str, &str); 3] = [
    ("harbor.png", "2.4 MB"),
    ("lighthouse.png", "1.1 MB"),
    ("fog.png", "860 KB"),
];

fn view(ui: &mut Ui) {
    ui.row(|ui| {
        ui.heading("Files");
        ui.spacer();
        ui.main_button("Add");
    })
    .width(Length::Fill(1.0));
    ui.card(|ui| {
        for (name, size) in FILES {
            ui.row(|ui| {
                ui.text(name);
                ui.spacer();
                ui.quiet_text(size);
            })
            .width(Length::Fill(1.0))
            .align(Align::Center);
        }
    })
    .width(Length::Fill(1.0));
}

fn main() -> kroma::Result {
    kroma::app("Files").size(360.0, 220.0).run(view)
}
