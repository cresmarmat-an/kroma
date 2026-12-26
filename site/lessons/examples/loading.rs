use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use kroma::{Align, Ui, Waker};

const PARTS: u32 = 20;
const EACH: Duration = Duration::from_millis(100);

/// Stands in for a real download, and says how far it is.
fn download(waker: Waker) -> Receiver<f32> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        for part in 1..=PARTS {
            thread::sleep(EACH);
            // Nobody listens any more once the window is closed.
            if send.send(part as f32 / PARTS as f32).is_err() {
                return;
            }
            waker.wake();
        }
    });
    receive
}

struct Maps {
    done: f32,
    news: Option<Receiver<f32>>,
}

impl Maps {
    fn view(&mut self, ui: &mut Ui) {
        if let Some(news) = &self.news {
            self.done = news.try_iter().last().unwrap_or(self.done);
        }
        let is_loading = self.news.is_some() && self.done < 1.0;
        ui.row(|ui| {
            ui.text("Map of the coast");
            if is_loading {
                ui.busy("Loading");
            }
        })
        .align(Align::Center);
        ui.progress("Map of the coast", self.done);
        if ui.button("Download").disabled(is_loading).clicked() {
            self.done = 0.0;
            self.news = Some(download(ui.waker()));
        }
    }
}

fn main() -> kroma::Result {
    let mut maps = Maps {
        done: 0.0,
        news: None,
    };
    kroma::app("Maps")
        .size(320.0, 160.0)
        .run(move |ui| maps.view(ui))
}

#[cfg(test)]
mod tests {
    use kroma::testing::{TestError, Tester};

    use super::*;

    #[test]
    fn the_button_rests_until_the_map_is_there()
    -> Result<(), TestError> {
        let mut maps = Maps {
            done: 0.0,
            news: None,
        };
        let mut test = Tester::new(move |ui| maps.view(ui));
        test.click("Download")?;
        assert!(test.has("Loading"));
        // The download is real, so this waits as long as it takes.
        thread::sleep(EACH * (PARTS + 5));
        test.wait(EACH);
        assert!(!test.has("Loading"));
        Ok(())
    }
}
