//! One kind of seed in the library, and how it is written down in the file.

/// What sort of plant grows from it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Vegetable,
    Herb,
    Flower,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Vegetable, Self::Herb, Self::Flower];
    pub const NAMES: [&str; 3] = ["Vegetable", "Herb", "Flower"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }
}

/// Where it wants to stand.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Light {
    Sun,
    Both,
    Shade,
}

impl Light {
    pub const ALL: [Self; 3] = [Self::Sun, Self::Both, Self::Shade];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sun => "Full sun",
            Self::Both => "Sun or shade",
            Self::Shade => "Shade",
        }
    }
}

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub name: String,
    pub kind: Kind,
    pub light: Light,
    /// The month to sow in, counted from 0.
    pub sow: usize,
    /// How many bags are in the drawer.
    pub bags: u32,
    /// The last year in which most of them still come up.
    pub good_until: u32,
    /// Whether members may take some home.
    pub to_give: bool,
    pub notes: String,
}

impl Packet {
    pub fn new() -> Self {
        Self {
            name: "New seeds".to_owned(),
            kind: Kind::Vegetable,
            light: Light::Sun,
            sow: 3,
            bags: 1,
            good_until: 2029,
            to_give: true,
            notes: String::new(),
        }
    }

    /// One line of the file. Tabs part the columns, so the notes write theirs down as `\t`.
    pub fn line(&self) -> String {
        let columns = [
            self.name.replace('\t', " "),
            self.kind.name().to_owned(),
            self.light.name().to_owned(),
            MONTHS[self.sow].to_owned(),
            self.bags.to_string(),
            self.good_until.to_string(),
            if self.to_give { "yes" } else { "no" }.to_owned(),
            escaped(&self.notes),
        ];
        columns.join("\t")
    }

    /// Reads such a line, or says which column makes no sense.
    pub fn read(line: &str) -> Result<Self, String> {
        let columns: Vec<&str> = line.split('\t').collect();
        let [name, kind, light, sow, bags, good_until, to_give, notes] = columns[..] else {
            return Err(format!("it has {} columns instead of 8", columns.len()));
        };
        let number = |text: &str| text.parse().map_err(|_| format!("{text:?} is no number"));
        let unknown = |text: &str| format!("{text:?} is not known");
        Ok(Self {
            name: name.to_owned(),
            kind: found(Kind::ALL, |known| known.name() == kind).ok_or_else(|| unknown(kind))?,
            light: found(Light::ALL, |known| known.name() == light)
                .ok_or_else(|| unknown(light))?,
            sow: MONTHS
                .iter()
                .position(|month| *month == sow)
                .ok_or_else(|| unknown(sow))?,
            bags: number(bags)?,
            good_until: number(good_until)?,
            to_give: to_give == "yes",
            notes: plain(notes),
        })
    }
}

fn found<T: Copy>(all: [T; 3], is_it: impl Fn(&T) -> bool) -> Option<T> {
    all.into_iter().find(is_it)
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        plain.push(match (letter, letter == '\\') {
            (_, true) => match letters.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some(other) => other,
                None => '\\',
            },
            (letter, false) => letter,
        });
    }
    plain
}
