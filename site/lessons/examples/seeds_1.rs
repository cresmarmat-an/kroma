use kroma::{Column, Table, Ui};

struct Seed {
    name: &'static str,
    kind: &'static str,
    packets: u32,
}

const fn seed(
    name: &'static str,
    kind: &'static str,
    packets: u32,
) -> Seed {
    Seed {
        name,
        kind,
        packets,
    }
}

const SEEDS: [Seed; 9] = [
    seed("Pea Kelvedon Wonder", "Vegetable", 4),
    seed("Basil Genovese", "Herb", 2),
    seed("Sweet pea Matucana", "Flower", 3),
    seed("Carrot Nantes", "Vegetable", 5),
    seed("Tomato Black Krim", "Vegetable", 1),
    seed("Sunflower Velvet Queen", "Flower", 2),
    seed("Broad bean Aquadulce", "Vegetable", 6),
    seed("Dill Mammoth", "Herb", 1),
    seed("Beetroot Boltardy", "Vegetable", 3),
];

struct SeedBox {
    seeds: Vec<Seed>,
    table: Table,
}

impl SeedBox {
    fn new() -> Self {
        Self {
            seeds: SEEDS.into(),
            table: Table::new([
                Column::new("Name"),
                Column::new("Kind").width(110.0),
                Column::new("Packets").width(90.0).at_end(),
            ]),
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        let seeds = &self.seeds;
        let count = seeds.len();
        ui.table(
            "Seeds",
            &mut self.table,
            count,
            |ui, row, column| {
                let seed = &seeds[row];
                match column {
                    0 => ui.text(seed.name),
                    1 => ui.text(seed.kind),
                    _ => ui.text(seed.packets.to_string()),
                };
            },
        );
    }
}

fn main() -> kroma::Result {
    let mut seeds = SeedBox::new();
    kroma::app("Seed box")
        .size(460.0, 354.0)
        .run(move |ui| seeds.view(ui))
}
