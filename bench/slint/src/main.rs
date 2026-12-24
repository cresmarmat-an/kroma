//! The counter in Slint.

slint::slint! {
    import { Button, VerticalBox } from "std-widgets.slint";
    export component Counter inherits Window {
        title: "Counter";
        preferred-width: 720px; // Window size
        preferred-height: 480px; // Window size
        in-out property <int> count: 0;
        VerticalBox {
            alignment: start;
            Text { text: "Count: " + root.count; font-size: 24px; }
            Button { text: "Add one"; clicked => { root.count += 1; } }
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    Counter::new()?.run()
}
