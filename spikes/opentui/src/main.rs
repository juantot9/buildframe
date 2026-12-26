//! Throwaway: the diff reader and its comment box on OpenTUI's Rust crate, with the prototype's made-up session.

#[path = "../../../prototypes/main-screen/src/highlight.rs"]
mod highlight;
mod look;
#[allow(dead_code)]
#[path = "../../../prototypes/main-screen/src/model.rs"]
mod model;
mod piece;
mod reader;
#[allow(dead_code)]
#[path = "../../../prototypes/main-screen/src/samples.rs"]
mod samples;
#[cfg(test)]
mod tests;

use look::Look;
use opentui::prelude::*;

fn main() -> opentui::Result<()> {
    let app = App::new(AppOptions::default().with_themes(Look::theme(ThemeMode::Dark), Look::theme(ThemeMode::Light)))?;
    let step = std::env::args().nth(1).and_then(|n| n.parse::<usize>().ok()).map_or(samples::LATEST, |n| n - 1);
    let reader = reader::Reader::start(&app, samples::session(), step);
    app.root().on_click(move |_, event| reader.click(event.y));
    app.run()
}
