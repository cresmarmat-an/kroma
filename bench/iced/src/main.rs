//! The counter in iced.

use iced::Element;
use iced::widget::{button, column, text};

fn main() -> iced::Result {
    iced::application(Counter::default, Counter::update, Counter::view)
        .window_size((720.0, 480.0)) // Window size
        .run()
}

#[derive(Default)]
struct Counter {
    count: i64,
}

#[derive(Debug, Clone, Copy)]
enum Message {
    AddOne,
}

impl Counter {
    fn update(&mut self, message: Message) {
        match message {
            Message::AddOne => self.count += 1,
        }
    }

    fn view(&self) -> Element<'_, Message> {
        column![
            text(format!("Count: {}", self.count)).size(30),
            button("Add one").on_press(Message::AddOne),
        ]
        .into()
    }
}
