//! Which fonts there are: the built-in one, those an app adds, and the computer's own.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use kroma_core::text::{FontError, TextSpec};
use kroma_core::theme::BUILT_IN_FONT;
use parley::FontContext;
use parley::fontique::{Blob, Collection, CollectionOptions, FamilyInfo, SourceCache, SourceKind};
use parley::style::{FontFamilyName, GenericFamily};

const BUILT_IN_FONT_FILE: &[u8] = include_bytes!("../fonts/Inter.ttf");

/// The first bytes of the two kinds of font that are packed for web pages.
const WEB_FONTS: [&[u8]; 2] = [b"wOFF", b"wOF2"];

/// Systems start the names of fonts that nobody should pick with this.
const HIDDEN: char = '.';

/// How the files of fonts that Kroma can read end. Linux lists older kinds too.
const READABLE: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

fn is_readable(family: &FamilyInfo) -> bool {
    family
        .fonts()
        .iter()
        .any(|font| match font.source().kind() {
            SourceKind::Memory(_) => true,
            SourceKind::Path(path) => path.extension().is_some_and(|ending| {
                READABLE
                    .iter()
                    .any(|known| ending.eq_ignore_ascii_case(known))
            }),
        })
}

pub(crate) struct Fonts {
    pub context: FontContext,
    /// Whether the computer's own fonts were looked up. That takes a while, so it waits.
    knows_system: bool,
    /// What each file brought, so adding one again costs no memory.
    added: HashMap<u64, Vec<String>>,
    names: Option<Rc<[String]>>,
}

impl Fonts {
    pub fn new() -> Self {
        let options = CollectionOptions {
            shared: false,
            system_fonts: false,
        };
        let mut collection = Collection::new(options);
        collection.register_fonts(Blob::from(BUILT_IN_FONT_FILE.to_vec()), None);
        Self {
            context: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            knows_system: false,
            added: HashMap::new(),
            names: None,
        }
    }

    /// Adds a font from the bytes of its file. Returns the family names it brought.
    pub fn add(&mut self, file: Vec<u8>) -> Result<Vec<String>, FontError> {
        let mut hasher = DefaultHasher::new();
        file.hash(&mut hasher);
        let file_hash = hasher.finish();
        if let Some(names) = self.added.get(&file_hash) {
            return Ok(names.clone());
        }
        if WEB_FONTS.iter().any(|start| file.starts_with(start)) {
            return Err(FontError::MadeForWebPages);
        }
        let collection = &mut self.context.collection;
        let families = collection.register_fonts(Blob::from(file), None);
        let names: Vec<String> = families
            .into_iter()
            .filter_map(|(family, _)| collection.family_name(family).map(str::to_owned))
            .collect();
        if names.is_empty() {
            return Err(FontError::NotAFont);
        }
        self.names = None;
        self.added.insert(file_hash, names.clone());
        Ok(names)
    }

    /// The names of all font families, in alphabetical order.
    pub fn names(&mut self) -> Rc<[String]> {
        self.look_up_system();
        let collection = &mut self.context.collection;
        let names = self.names.get_or_insert_with(|| {
            let mut names: Vec<String> = collection.family_names().map(str::to_owned).collect();
            names.retain(|name| {
                let family = collection.family_by_name(name);
                !name.starts_with(HIDDEN) && family.is_some_and(|family| is_readable(&family))
            });
            names.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
            names.dedup();
            names.into()
        });
        names.clone()
    }

    /// Where to look for the letters of a text, best first.
    pub fn families<'a>(&self, spec: &'a TextSpec) -> [FontFamilyName<'a>; 4] {
        let chosen = match FontFamilyName::parse(&spec.family) {
            Some(kind @ FontFamilyName::Generic(_)) => kind,
            _ => FontFamilyName::Named(Cow::Borrowed(&*spec.family)),
        };
        [
            chosen,
            FontFamilyName::Named(Cow::Borrowed(BUILT_IN_FONT)),
            FontFamilyName::Generic(GenericFamily::SansSerif),
            FontFamilyName::Generic(GenericFamily::Emoji),
        ]
    }

    /// Whether a family can be used without looking at the computer's own fonts.
    pub fn knows(&mut self, family: &str) -> bool {
        self.context.collection.family_id(family).is_some()
    }

    pub fn knows_system(&self) -> bool {
        self.knows_system
    }

    /// Looks up the computer's own fonts, unless that has happened before.
    pub fn look_up_system(&mut self) {
        if !self.knows_system {
            self.context.collection.load_system_fonts();
            self.knows_system = true;
            self.names = None;
        }
    }
}
