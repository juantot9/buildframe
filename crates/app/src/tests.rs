//! The rules the prototype must hold, checked across widths and settings.

use crate::app::App;
use crate::config::{SETTINGS, Setting};
use crate::doc::Row;
use crate::samples;
use crate::shot::{frame, press, sample};
use buildframe_core::Place;

const SIZES: [(u16, u16); 4] = [(60, 30), (100, 40), (130, 40), (190, 50)];

pub(crate) fn text(app: &App) -> String {
    let buffer = frame(app);
    let line = |y| (0..buffer.area.width).map(|x| buffer[(x, y)].symbol().to_string()).collect::<String>();
    (0..buffer.area.height).map(line).collect::<Vec<_>>().join("\n")
}

fn screen_row(app: &App) -> i32 {
    let rows: Vec<Row> = app.page().rows();
    App::row_of(&rows, app.cursor) as i32 - app.top(&rows)
}

pub(crate) fn set(app: &mut App, setting: Setting, option: &str) {
    while !app.config.is(setting, option) {
        app.config.turn(setting, 1);
    }
}

/// Every option of every setting, in windows from tiny to wide.
pub(crate) const ALL_SIZES: [(u16, u16); 6] = [SIZES[0], SIZES[1], SIZES[2], SIZES[3], (20, 8), (40, 12)];

fn each_option(mut check: impl FnMut(&mut App, &str)) {
    for size in ALL_SIZES {
        each_option_at(size, &mut check);
    }
}

pub(crate) fn each_option_at(size: (u16, u16), mut check: impl FnMut(&mut App, &str)) {
    for row in SETTINGS {
        for option in row.options {
            let mut app = sample(size);
            set(&mut app, row.setting, option);
            app.show_start();
            check(&mut app, &format!("{:?} = {option} at {size:?}", row.setting));
        }
    }
}

#[test]
fn live_changes_never_move_the_line_being_read() {
    let mut app = sample((100, 30));
    app.open(samples::working(0));
    press(&mut app, "<down><down><down><down>");
    let reading = |app: &App| {
        let g = app.geometry().reader;
        let buffer = frame(app);
        (g.y..g.bottom())
            .map(|y| (g.x..g.right()).map(|x| buffer[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
    };
    let (cursor, before) = (app.cursor, reading(&app));
    app.refresh(samples::working(1));
    assert_eq!(app.cursor, cursor);
    assert_eq!(reading(&app), before);
    assert_eq!(app.unseen, 2);
    // Following is the one thing that moves it.
    press(&mut app, "f");
    assert_eq!(app.cursor.step, 6);
    app.refresh(samples::working(2));
    assert_eq!((app.cursor.file, app.unseen), (1, 0));
}

#[test]
fn commenting_keeps_the_line_on_its_row_and_lists_the_comment() {
    let mut app = sample((100, 40));
    press(&mut app, "]<down><down><down>");
    let (row, place) = (screen_row(&app), app.cursor);
    press(&mut app, "cWhy this?");
    assert_eq!(screen_row(&app), row);
    press(&mut app, "<enter>");
    assert_eq!(app.session.comments[&place].text, "Why this?");
    press(&mut app, "<right><left><left>v");
    assert!(text(&app).contains("Why this?"));
    let at = crate::panel::items(&app).iter().position(|i| *i == crate::panel::Item::Comment(place)).unwrap();
    app.panel_at = at;
    press(&mut app, "<enter>");
    assert_eq!(app.cursor, place);
}

#[test]
fn changing_any_setting_keeps_the_line_in_view() {
    each_option(|app, what| {
        if app.size.1 < 20 {
            return;
        }
        app.config = Default::default();
        press(app, "]<down><down><down><down><down>");
        let place = app.cursor;
        for row in SETTINGS.iter().filter(|r| r.setting != Setting::Show) {
            app.config.turn(row.setting, 1);
            app.settle();
            assert_eq!(app.cursor, place, "{what}");
            assert!((0..app.geometry().reader.height as i32).contains(&screen_row(app)), "{what}");
        }
    });
}

#[test]
fn a_folder_or_a_step_is_marked_at_once_and_undone() {
    let mut app = sample((130, 40));
    app.cursor = Place::start(2, 0);
    press(&mut app, "<tab>");
    let items = crate::panel::items(&app);
    app.panel_at = items.iter().position(|i| matches!(i, crate::panel::Item::Folder(..))).unwrap();
    press(&mut app, " ");
    assert_eq!(app.session.left_in(2), 50);
    press(&mut app, "<esc>u");
    assert_eq!(app.session.left_in(2), 60);
}

#[test]
fn many_files_stay_short_in_the_lists() {
    let mut app = sample((130, 40));
    app.cursor = Place::start(2, 0);
    assert!(crate::panel::items(&app).len() < 25);
    assert!(crate::overview::rows(&app).len() < 25);
    press(&mut app, "/billing/mer<enter>");
    assert_eq!(app.session.steps[2].files[app.cursor.file].path, "src/handlers/billing/merge.ts");
}

#[test]
fn finding_goes_by_name_first_and_by_folder_when_no_name_matches() {
    let found = |typed: &str| {
        let mut app = sample((130, 40));
        press(&mut app, typed);
        let paths = crate::panel::items(&app).into_iter().filter_map(|i| {
            if let crate::panel::Item::File(s, f) = i { Some(app.session.steps[s].files[f].path.clone()) } else { None }
        });
        paths.collect::<Vec<_>>()
    };
    assert!(found("/li").iter().all(|p| p.rsplit('/').next().unwrap().contains("li")));
    assert_eq!(found("/billing").len(), 10);
    assert_eq!(found("/billing merge"), ["src/handlers/billing/merge.ts"]);
}

#[test]
fn what_is_left_hides_reviewed_files_and_ends() {
    let mut app = sample((100, 40));
    set(&mut app, Setting::Show, "only what is left");
    press(&mut app, "mmmmmmmmm");
    assert_eq!(app.session.left_in(app.cursor.step), 0);
    assert!(text(&app).contains("Nothing left to review"));
}

#[test]
fn a_huge_step_draws_quickly() {
    for option in ["inline", "side by side"] {
        let mut app = sample((190, 50));
        set(&mut app, Setting::Diff, option);
        app.cursor = Place::start(2, 30);
        app.show_start();
        let start = std::time::Instant::now();
        app.page().rows();
        println!("huge Step {option}: {:?} for its first rows", start.elapsed());
        let start = std::time::Instant::now();
        for _ in 0..20 {
            press(&mut app, "<down>");
            frame(&app);
        }
        let each = start.elapsed() / 20;
        println!("huge Step {option}: {each:?} per key and frame, {} rows", app.page().rows().len());
        assert!(each.as_millis() < 100);
    }
}

#[test]
fn a_theme_file_changes_only_what_it_names_and_reports_mistakes() {
    use crate::looks::{Look, Theme, read_theme};
    let (theme, problems) =
        read_theme("from = Airport signs\nbackground = light\nground = #102030\nshiny = #FFFFFF\ntext = red\n");
    let base = Theme::new(Look::Airport, false, true);
    assert_eq!(theme.p.ground, opentui::style::Color::rgb(0x10, 0x20, 0x30));
    assert_eq!((theme.p.panel, theme.p.text), (base.p.panel, base.p.text));
    assert_eq!(problems.len(), 2);
}

#[test]
fn letters_move_like_arrows_everywhere() {
    for place in ["", "<tab>", "v", "o", ","] {
        for (letter, arrow) in
            [("jjj", "<down><down><down>"), ("jjk", "<down><down><up>"), ("hl", "<left><right>"), ("l", "<right>")]
        {
            let after = |keys: &str| {
                let mut app = sample((130, 40));
                press(&mut app, place);
                press(&mut app, keys);
                text(&app)
            };
            assert_eq!(after(letter), after(arrow), "{place} {letter}");
        }
    }
}

#[test]
fn a_file_has_the_same_name_with_and_without_the_filter() {
    for step in [2, 5] {
        let mut app = sample((130, 60));
        app.cursor = Place::start(step, 1);
        press(&mut app, "<tab>");
        if step == 2 {
            // Its folder is closed until it is opened.
            press(&mut app, "<enter>");
        }
        let named = |app: &App| {
            let items = crate::panel::items(app);
            let at = items.iter().position(|i| *i == crate::panel::Item::File(step, 1)).unwrap();
            let lines = crate::panel_lines::lines(app, &items, 36, false, true);
            lines.iter().find(|l| l.item == Some(at)).unwrap().left.iter().map(|(t, _)| t.clone()).collect::<String>()
        };
        let before = named(&app);
        press(&mut app, if step == 2 { "/create" } else { "/router" });
        assert_eq!(named(&app), before);
    }
}

#[test]
fn a_glide_ends_where_an_instant_jump_does_and_never_holds_a_key() {
    let mut app = sample((130, 30));
    let before = app.before();
    press(&mut app, " ");
    let there = app.cursor;
    app.glide_from(before);
    assert!(app.lag().abs() > 1.0);
    press(&mut app, " ");
    assert_ne!(app.cursor, there);
    std::thread::sleep(std::time::Duration::from_millis(130));
    assert_eq!(app.lag(), 0.0);
    set(&mut app, Setting::Motion, "instant");
    let before = app.before();
    press(&mut app, " ");
    app.glide_from(before);
    assert!(app.glide.is_none());
}

#[test]
fn terminal_colours_are_read_and_stay_readable() {
    use crate::colours::{SAMPLE_DARK, SAMPLE_LIGHT, Terminal, contrast};
    let mut answered = opentui::term::TerminalPalette {
        colors: vec![Some(opentui::style::Color::hex(0x808080)); 7],
        foreground: Some(opentui::style::Color::hex(0xFFFFFF)),
        background: Some(opentui::style::Color::hex(0x1E1E2E)),
        cursor: None,
    };
    assert_eq!(Terminal::of(&answered).unwrap().ground, (0x1e, 0x1e, 0x2e));
    answered.colors[6] = None;
    assert!(Terminal::of(&answered).is_none());
    let plain = |text, ground| Terminal {
        text,
        ground,
        six: [(205, 0, 0), (0, 205, 0), (205, 205, 0), (0, 0, 238), (205, 0, 205), (0, 205, 205)],
    };
    let rgb = |c: opentui::style::Color| (c.r, c.g, c.b);
    for own in [SAMPLE_DARK, SAMPLE_LIGHT, plain((229, 229, 229), (0, 0, 0)), plain((0, 0, 0), (255, 255, 255))] {
        let p = own.theme().p;
        for front in [p.text, p.quiet, p.keyword, p.string, p.number, p.call, p.kind, p.note, p.plus, p.minus] {
            for back in [own.ground, rgb(p.panel), rgb(p.here), rgb(p.added), rgb(p.removed)] {
                assert!(contrast(rgb(front), back) >= 4.5, "{front:?} on {back:?}");
            }
        }
        for (front, back) in [(p.text, p.added_word), (p.text, p.removed_word), (p.on_mark, p.mark)] {
            assert!(contrast(rgb(front), rgb(back)) >= 4.5, "{front:?} on {back:?}");
        }
    }
}

fn luminance(colour: opentui::style::Color) -> f64 {
    assert_eq!(colour.intent(), opentui::style::Intent::Rgb, "not a fixed colour");
    let part = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b)
}

#[test]
fn text_is_readable_on_every_fill() {
    use crate::looks::{LOOKS, Look, Theme};
    let mut poor = Vec::new();
    for look in LOOKS.into_iter().filter(|l| *l != Look::Terminal) {
        for dark in [false, true] {
            let p = Theme::new(look, dark, true).p;
            let code = [
                ("text", p.text),
                ("quiet", p.quiet),
                ("keyword", p.keyword),
                ("string", p.string),
                ("number", p.number),
                ("call", p.call),
                ("type", p.kind),
            ];
            let fills = [
                ("ground", p.ground),
                ("panel", p.panel),
                ("here", p.here),
                ("added", p.added),
                ("removed", p.removed),
            ];
            let mut pairs: Vec<_> = code.iter().flat_map(|a| fills.iter().map(move |b| (*a, *b))).collect();
            pairs.extend([
                (("text", p.text), ("added word", p.added_word)),
                (("text", p.text), ("removed word", p.removed_word)),
                (("on mark", p.on_mark), ("mark", p.mark)),
                (("note", p.note), ("panel", p.panel)),
                (("plus", p.plus), ("ground", p.ground)),
                (("plus", p.plus), ("panel", p.panel)),
                (("plus", p.plus), ("here", p.here)),
                (("minus", p.minus), ("ground", p.ground)),
                (("minus", p.minus), ("panel", p.panel)),
                (("minus", p.minus), ("here", p.here)),
                (("plus", p.plus), ("added", p.added)),
                (("minus", p.minus), ("removed", p.removed)),
                (("ink", p.ink), ("ground", p.ground)),
            ]);
            for ((a, front), (b, back)) in pairs {
                let (x, y) = (luminance(front), luminance(back));
                let ratio = (x.max(y) + 0.05) / (x.min(y) + 0.05);
                if ratio < 4.5 {
                    poor.push(format!("{look:?} {} {a} on {b}: {ratio:.1}", if dark { "dark" } else { "light" }));
                }
            }
        }
    }
    assert!(poor.is_empty(), "\n{}", poor.join("\n"));
}

#[test]
fn settings_are_written_short_and_read_back() {
    use crate::files::{parse_settings, write_settings};
    let mut app = sample((100, 40));
    assert_eq!(write_settings(&app.config).lines().count(), 1);
    app.config.choose(Setting::Diff, "side by side");
    app.config.choose(Setting::Theme, "Timetable");
    let text = write_settings(&app.config);
    assert_eq!(parse_settings(&text), app.config);
    // A newer or mistyped line is skipped, and the rest still counts.
    assert_eq!(parse_settings(&format!("colour of the sky = blue\nTheme = nothing\n{text}")), app.config);
}

#[test]
fn a_reading_of_the_session_never_takes_away_what_is_being_typed() {
    let mut app = sample((100, 40));
    press(&mut app, "]<down><down>cHalf a th");
    let place = app.cursor;
    app.refresh(samples::session());
    press(&mut app, "ought");
    assert_eq!((app.cursor, app.session.comments[&place].text.as_str()), (place, "Half a thought"));
}

#[test]
fn code_is_coloured_by_language() {
    use crate::highlight::{Language, Token, language, tokens};
    let at = |line: &str, path: &str, word: &str| tokens(line, language(path))[line.find(word).unwrap()];
    assert_eq!(at("fn main<'a>() { let x = 1; }", "a.rs", "let"), Token::Keyword);
    assert_eq!(at("x = 1  # why", "a.py", "why"), Token::Remark);
    assert_eq!(at("const url = 'http://a'; // why", "a.ts", "http"), Token::Text);
    assert_eq!(at("const url = 'http://a'; // why", "a.ts", "why"), Token::Remark);
    assert_eq!(at("SELECT id FROM users", "a.sql", "FROM"), Token::Keyword);
    assert_eq!(language("README.md"), Language::Prose);
    for line in ["'", "\"\\", "'\\", "日本 '語", ""] {
        assert_eq!(tokens(line, Language::Rust).len(), line.chars().count());
    }
}

#[test]
fn a_folder_with_one_file_is_still_a_folder() {
    let mut app = sample((130, 60));
    app.cursor = Place::start(2, 0);
    let mut session = app.session.clone();
    let alone = session.steps[5].files[0].clone();
    session.steps[2].files.push(buildframe_core::FileChange { path: "lonely/place/only.ts".into(), ..alone });
    app.open(session);
    press(&mut app, "<left><left><left>");
    assert!(text(&app).contains("▸ lonely/place"), "{}", text(&app));
}

#[test]
fn the_comments_tab_says_what_to_do_when_it_is_empty() {
    for size in [(130, 40), (70, 30)] {
        let mut app = sample(size);
        app.session.comments.clear();
        press(&mut app, "v");
        assert!(text(&app).contains("No comments yet"), "{}", text(&app));
    }
}
