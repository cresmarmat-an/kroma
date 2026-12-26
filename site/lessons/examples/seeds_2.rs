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
        let before = self.table.sorted();
        let picked = self.table.picked();
        let (mut sows, mut copies) = (false, false);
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
        )
        .context_menu(|ui| {
            let none = picked.is_none();
            sows = ui.item("Sow a packet").disabled(none).clicked();
            copies =
                ui.item("Copy the name").disabled(none).clicked();
        });
        if let Some(row) = picked {
            if sows {
                self.sow(row);
            }
            if copies {
                ui.copy(self.seeds[row].name);
            }
        }
        if self.table.sorted() != before {
            self.sort();
        }
    }

    /// Takes a packet out of the box, and the seed with the last one.
    fn sow(&mut self, row: usize) {
        self.seeds[row].packets -= 1;
        if self.seeds[row].packets == 0 {
            self.seeds.remove(row);
            self.table.pick(None);
        }
    }

    fn sort(&mut self) {
        let Some(sorted) = self.table.sorted() else {
            return;
        };
        match sorted.column {
            0 => self.seeds.sort_by_key(|seed| seed.name),
            1 => self.seeds.sort_by_key(|seed| seed.kind),
            _ => self.seeds.sort_by_key(|seed| seed.packets),
        }
        if sorted.backwards {
            self.seeds.reverse();
        }
    }
}

fn main() -> kroma::Result {
    let mut seeds = SeedBox::new();
    kroma::app("Seed box")
        .size(460.0, 354.0)
        .run(move |ui| seeds.view(ui))
}
