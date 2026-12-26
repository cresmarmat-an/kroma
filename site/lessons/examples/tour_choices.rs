use kroma::Ui;

const PAPER: [&str; 3] = ["A4", "A5", "Photo, 10 x 15 cm"];

#[derive(PartialEq)]
enum Turn {
    Upright,
    Sideways,
}

struct Print {
    paper: usize,
    turn: Turn,
    both_sides: bool,
    copies: f64,
}

impl Print {
    fn view(&mut self, ui: &mut Ui) {
        ui.text("Paper");
        ui.select("Paper", &mut self.paper, &PAPER);
        ui.radio_group(|ui| {
            ui.radio("Upright", &mut self.turn, Turn::Upright);
            ui.radio("Sideways", &mut self.turn, Turn::Sideways);
        });
        ui.checkbox("Print on both sides", &mut self.both_sides);
        ui.text("Copies");
        ui.number_field("Copies", &mut self.copies, 1.0..=99.0)
            .width(90.0);
        ui.main_button("Print")
            .tooltip("Goes to the printer in the hall");
    }
}

fn main() -> kroma::Result {
    let mut print = Print {
        paper: 0,
        turn: Turn::Upright,
        both_sides: true,
        copies: 2.0,
    };
    kroma::app("Print")
        .size(320.0, 386.0)
        .run(move |ui| print.view(ui))
}
