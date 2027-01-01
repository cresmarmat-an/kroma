/*!
    Says which keys an app hears while a text has the keyboard, and what is typed into that text.
    `tools/try-keys.ps1` presses them on a real keyboard layout, which no test without a window can.
*/

use kroma::Ui;

/// On a German keyboard, Ctrl+Alt+Q writes an @ and has to stay free for that.
const KEYS: [&str; 7] = [
    "Ctrl+Alt+S",
    "Ctrl+Alt+Q",
    "Ctrl+Alt+Up",
    "Ctrl+Alt+Down",
    "Ctrl+Shift+V",
    "Ctrl+Shift+X",
    "Ctrl+Shift+C",
];

fn main() -> kroma::Result {
    let (mut words, mut had_focus) = (String::new(), true);
    kroma::app("Kroma keys")
        .size(420.0, 260.0)
        .run(move |ui: &mut Ui| {
            for keys in KEYS {
                if ui.shortcut(keys) {
                    println!("keys: {keys}");
                }
            }
            let has_focus = ui.has_focus();
            if has_focus != had_focus {
                println!("keyboard: {has_focus}");
                had_focus = has_focus;
            }
            if ui.text_area("Words", &mut words).changed() {
                println!("words: {words}");
            }
        })
}
