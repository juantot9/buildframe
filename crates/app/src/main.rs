//! `bframe`: the screen, and the bridge that adapters start.

mod app;
mod canvas;
mod colours;
mod config;
mod doc;
mod editor;
mod files;
mod fresh;
mod geometry;
mod grammars;
mod highlight;
mod input;
mod looks;
mod memo;
mod menu;
mod movement;
mod overview;
mod panel;
mod panel_lines;
mod parsing;
mod resume;
mod run;
#[cfg(test)]
mod samples;
mod screen;
mod search;
mod selecting;
#[cfg(test)]
mod shot;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_commits;
#[cfg(test)]
mod tests_fresh;
#[cfg(test)]
mod tests_grammars;
#[cfg(test)]
mod tests_list;
#[cfg(test)]
mod tests_memo;
#[cfg(test)]
mod tests_parsing;
#[cfg(test)]
mod tests_resume;
#[cfg(test)]
mod tests_screen;
#[cfg(test)]
mod tests_search;
#[cfg(test)]
mod tests_selecting;
#[cfg(test)]
mod tests_typing;
#[cfg(test)]
mod tests_walks;
#[cfg(test)]
mod tests_worker;
mod text;
mod time;
mod tint;
mod tree;
mod typing;
mod view;
mod view_overview;
mod view_panel;
mod view_picker;
mod view_reader;
mod view_sessions;
mod view_windows;
mod worker;
mod writing;

use std::process::ExitCode;

const HELP: &str = "\
bframe             show what your coding agent changed in this repository
bframe --git       show what Git has not committed
bframe <commit>    review a commit, or a range such as main..HEAD
bframe --session <id>   show one recorded session
bframe --version
bframe bridge      used by the adapters inside each harness";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["bridge"] => {
            let input = std::io::BufReader::new(std::io::stdin());
            buildframe_bridge::run(input, std::io::stdout(), &buildframe_core::home()).map_err(|why| why.to_string())
        }
        ["--version" | "-V"] => {
            println!("bframe {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => match resume::source(&words) {
            Some(source) => run::run(source),
            None => Err(format!("bframe does not know this command.\n\n{HELP}")),
        },
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
