use kroma::{Column, Part, Side, Table, Ui};

struct Seed {
    name: &'static str,
    kind: &'static str,
    packets: u32,
}

const KINDS: [&str; 3] = ["Vegetable", "Herb", "Flower"];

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
    /// The kind that shows. Without one, all of them do.
    kind: Option<&'static str>,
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
            kind: None,
        }
    }

    fn view(&mut self, ui: &mut Ui) {
        ui.split(Side::Left, 150.0, |ui, part| match part {
            Part::Panel => self.kinds(ui),
            Part::Rest => self.list(ui),
        });
    }

    fn kinds(&mut self, ui: &mut Ui) {
        let before = self.kind;
        ui.tree(|ui| {
            let all = ui.branch("All seeds", |ui| {
                for kind in KINDS {
                    let is_shown = before == Some(kind);
                    if ui.leaf(kind).selected(is_shown).clicked() {
                        self.kind = Some(kind);
                    }
                }
            });
            if all.selected(before.is_none()).clicked() {
                self.kind = None;
            }
        });
        if self.kind != before {
            self.table.pick(None);
        }
    }

    /// Says which seed each row stands for.
    fn shown(&self) -> Vec<usize> {
        let is_shown = |seed: &Seed| {
            self.kind.is_none_or(|kind| seed.kind == kind)
        };
        (0..self.seeds.len())
            .filter(|&at| is_shown(&self.seeds[at]))
            .collect()
    }

    fn list(&mut self, ui: &mut Ui) {
        let shown = self.shown();
        let before = self.table.sorted();
        let row = self.table.picked();
        let picked = row.and_then(|row| shown.get(row).copied());
        let (mut sows, mut copies) = (false, false);
        let seeds = &self.seeds;
        let count = shown.len();
        ui.table(
            "Seeds",
            &mut self.table,
            count,
            |ui, row, column| {
                let seed = &seeds[shown[row]];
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
        if let Some(at) = picked {
            if sows {
                self.sow(at);
            }
            if copies {
                ui.copy(self.seeds[at].name);
            }
        }
        if self.table.sorted() != before {
            self.sort();
        }
    }

    /// Takes a packet out of the box, and the seed with the last one.
    fn sow(&mut self, at: usize) {
        self.seeds[at].packets -= 1;
        if self.seeds[at].packets == 0 {
            self.seeds.remove(at);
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
        .size(620.0, 354.0)
        .run(move |ui| seeds.view(ui))
}

#[cfg(test)]
mod tests {
    use kroma::testing::{TestError, Tester};

    use super::*;

    #[test]
    fn a_kind_shows_only_its_own_seeds() -> Result<(), TestError> {
        let mut seeds = SeedBox::new();
        let mut test = Tester::new(move |ui| seeds.view(ui));
        test.click("Flower")?;
        assert!(test.has("Sunflower Velvet Queen"));
        assert!(!test.has("Dill Mammoth"));
        test.click("All seeds")?;
        assert!(test.has("Dill Mammoth"));
        Ok(())
    }

    #[test]
    fn the_last_packet_takes_the_seed_with_it()
    -> Result<(), TestError> {
        let mut seeds = SeedBox::new();
        let mut test = Tester::new(move |ui| seeds.view(ui));
        test.right_click("Dill Mammoth")?;
        test.click("Sow a packet")?;
        assert!(!test.has("Dill Mammoth"));
        Ok(())
    }
}
