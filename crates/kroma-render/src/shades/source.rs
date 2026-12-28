//! Puts the code of an app's program together with what it can use.

use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};

use kroma_core::shader::{Inputs, Number, Shader, Texture};

use super::MOST_TEXTURES;

const AROUND: &str = include_str!("around.wgsl");
/// What a program can use to see what is behind it. Only one that does gets this.
const BEHIND: &str = include_str!("behind.wgsl");
/// The first place in the bindings that a picture has.
const FIRST_TEXTURE: usize = 2;

/// The same number for the same code with inputs of the same names and kinds.
pub(crate) fn program_of(shader: &Shader, inputs: &Inputs) -> u64 {
    let mut hasher = DefaultHasher::new();
    shader.key().hash(&mut hasher);
    for (name, value) in inputs.values() {
        (name, kind(value)).hash(&mut hasher);
    }
    for (name, texture) in inputs.textures() {
        (name, matches!(texture, Texture::Grid(_))).hash(&mut hasher);
    }
    hasher.finish()
}

fn kind(value: &Number) -> &'static str {
    match value {
        Number::One(_) => "f32",
        Number::Two(_) => "vec2f",
        Number::Four(_) => "vec4f",
    }
}

/// The whole program. The app's code comes first, so its lines keep their numbers.
pub(super) fn write(shader: &Shader, inputs: &Inputs) -> Result<String, String> {
    check_names(inputs)?;
    let mut code = format!("{}\n{AROUND}", shader.code());
    // A picture of the app may have the same name, and then that is what the program means.
    let textures = inputs.textures().iter();
    let is_free = !textures
        .map(|(name, _)| *name)
        .any(|name| name == "backdrop");
    if shader.looks_behind() && is_free {
        code.push_str(BEHIND);
    }
    // Writing into a text never fails.
    let _ = write_inputs(&mut code, inputs);
    Ok(code)
}

fn write_inputs(code: &mut String, inputs: &Inputs) -> std::fmt::Result {
    if !inputs.values().is_empty() {
        writeln!(code, "struct kroma_Values {{")?;
        for (name, value) in inputs.values() {
            writeln!(code, "    @align(16) {name}: {},", kind(value))?;
        }
        writeln!(code, "}}")?;
        writeln!(
            code,
            "@group(1) @binding(1) var<uniform> values: kroma_Values;"
        )?;
    }
    for (index, (name, texture)) in inputs.textures().iter().enumerate() {
        let binding = FIRST_TEXTURE + index;
        writeln!(
            code,
            "@group(1) @binding({binding}) var kroma_texture_{index}: texture_2d<f32>;"
        )?;
        let fit = format!("kroma_frame.fits[{index}]");
        let sample = |level: &str| {
            format!(
                "textureSampleLevel(kroma_texture_{index}, kroma_sampler, \
                 place * {fit}.xy + {fit}.zw, {level})"
            )
        };
        if matches!(texture, Texture::Grid(_)) {
            let look_up = sample("0.0");
            writeln!(
                code,
                "fn {name}(place: vec2f) -> vec4f {{ return {look_up}; }}"
            )?;
            continue;
        }
        let level = format!("kroma_frame.levels[{}][{}]", index / 4, index % 4);
        let look_up = sample(&format!("{level} + blur"));
        writeln!(
            code,
            "fn {name}_soft(place: vec2f, blur: f32) -> vec4f {{\n    \
                 let color = {look_up};\n    \
                 return vec4f(color.rgb / max(color.a, 0.001), color.a);\n\
             }}\n\
             fn {name}(place: vec2f) -> vec4f {{ return {name}_soft(place, 0.0); }}"
        )?;
    }
    Ok(())
}

fn check_names(inputs: &Inputs) -> Result<(), String> {
    let count = inputs.textures().len();
    if count > MOST_TEXTURES {
        return Err(format!(
            "it has {count} pictures and grids, and can have {MOST_TEXTURES}"
        ));
    }
    let values = inputs.values().iter().map(|(name, _)| *name);
    let textures = inputs.textures().iter().map(|(name, _)| *name);
    for names in [values.collect::<Vec<_>>(), textures.collect()] {
        for (index, name) in names.iter().enumerate() {
            if !is_name(name) {
                return Err(format!(
                    "\"{name}\" can't be the name of an input. A name has letters, digits and _, \
                     and begins with a letter"
                ));
            }
            if names[..index].contains(name) {
                return Err(format!("it has two inputs called \"{name}\""));
            }
        }
    }
    Ok(())
}

fn is_name(name: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    name.starts_with(|letter: char| letter.is_ascii_alphabetic())
        && name.chars().all(is_part)
        && !name.starts_with("kroma_")
}

/// Says what is wrong with an app's program, in as few words as possible.
pub(super) fn explain(own: &str, messages: &[wgpu::CompilationMessage], whole: &str) -> String {
    let mistake = messages
        .iter()
        .find(|message| message.message_type == wgpu::CompilationMessageType::Error);
    let Some(mistake) = mistake else {
        return whole.to_owned();
    };
    let what = mistake.message.trim();
    // The GPU library begins with the name of the shader, which is always the same here.
    let what = what
        .split_once(" error: ")
        .map_or(what, |(_, rest)| rest.trim_start());
    let line = mistake
        .location
        .map_or(0, |place| place.line_number as usize);
    if (1..=own.lines().count()).contains(&line) {
        return format!("line {line}: {what}");
    }
    // Only what Kroma adds is wrong, so the app's code doesn't fit it.
    let what = what.lines().next().unwrap_or_default();
    format!(
        "{what}. It needs a function `fn shade(spot: Spot) -> vec4f`, and its other names must \
         not be the ones of its inputs or of Kroma"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma_core::shader::Grid;

    #[test]
    fn a_program_depends_on_its_code_and_the_kinds_of_its_inputs() {
        let shader = Shader::new("code");
        let with = |inputs: Inputs| program_of(&shader, &inputs);
        let first = with(Inputs::new().set("depth", 1.0));
        assert_eq!(first, with(Inputs::new().set("depth", 2.0)));
        assert_ne!(first, with(Inputs::new().set("depth", (1.0, 1.0))));
        assert_ne!(first, with(Inputs::new().set("height", 1.0)));
        let other = Shader::new("other code");
        assert_ne!(first, program_of(&other, &Inputs::new().set("depth", 1.0)));
    }

    #[test]
    fn names_that_can_not_be_used_are_refused() {
        for name in ["", "two words", "1st", "kroma_window", "a-b"] {
            assert!(
                write(&Shader::new(""), &Inputs::new().set(name, 1.0)).is_err(),
                "{name}"
            );
        }
        let twice = Inputs::new().set("one", 1.0).set("one", 2.0);
        assert!(write(&Shader::new(""), &twice).is_err());
        let grid = Grid::from_fn(1, 1, |_, _| [0.0; 4]);
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
        let many = names
            .iter()
            .fold(Inputs::new(), |inputs, name| inputs.grid(name, &grid));
        assert!(write(&Shader::new(""), &many).is_err());
    }
}
