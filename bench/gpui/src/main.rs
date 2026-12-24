//! The counter in GPUI. GPUI has no button of its own, so the app draws one.

use gpui::{
    App, Bounds, Context, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};

struct Counter {
    count: i32,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, context: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .p_4()
            .bg(rgb(0xffffff))
            .child(div().text_xl().child(format!("Count: {}", self.count)))
            .child(
                div()
                    .id("add-one")
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0xd0d0d0))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xf0f0f0)))
                    .active(|style| style.bg(rgb(0xe0e0e0)))
                    .child("Add one")
                    .on_click(context.listener(|counter, _, _, context| {
                        counter.count += 1;
                        context.notify();
                    })),
            )
    }
}

fn main() {
    gpui_platform::application().run(|app: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.0), px(480.0)), app); // Window size
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)), // Window size
            ..Default::default()
        };
        app.open_window(options, |_, app| app.new(|_| Counter { count: 0 }))
            .detach_and_log_err(app);
    });
}
