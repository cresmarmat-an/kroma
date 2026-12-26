use kroma::{Length, Ui};

const RATES: &str = "https://www.upu.int";

struct Postcard {
    to: String,
    words: String,
}

impl Postcard {
    fn view(&mut self, ui: &mut Ui) {
        ui.text_field("To", &mut self.to)
            .hint("Who gets it")
            .width(Length::Fill(1.0));
        ui.text_area("Words", &mut self.words)
            .hint("Write something nice")
            .width(Length::Fill(1.0))
            .height(130.0);
        ui.link("What a stamp costs", RATES);
        let is_empty = self.words.trim().is_empty();
        ui.main_button("Send").disabled(is_empty);
    }
}

fn main() -> kroma::Result {
    let mut card = Postcard {
        to: String::from("Grandma"),
        words: String::from(
            "The sea is warm and the ice cream is good.\n\nSee you on Sunday!",
        ),
    };
    kroma::app("Postcard")
        .size(320.0, 306.0)
        .run(move |ui| card.view(ui))
}
