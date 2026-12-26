//! Draws everything the session changed as one table.

use crate::app::App;
use crate::canvas::{Buffer, Rect};
use crate::looks::Theme;
use crate::overview::{cell, rows, size};
use crate::panel::named;
use crate::text::{fit, when, wrap};
use crate::tint;
use crate::view::{Hit, Hits, bar, facts, put, put_right};

pub fn draw(app: &App, t: &Theme, area: Rect, buf: &mut Buffer, hits: &mut Hits) {
    let end = area.right();
    put(
        buf,
        area.x,
        0,
        end,
        &[(
            match (app.is_git(), app.is_loose()) {
                (true, _) => "Everything not committed yet",
                (_, true) => "Everything these commits changed",
                _ => "Everything this session changed",
            }
            .into(),
            t.bold(),
        )],
    );
    let mut y = 1;
    for part in wrap(&facts(app), area.width as usize) {
        put(buf, area.x, y, end, &tint::sizes(t, t.quiet(), &part));
        y += 1;
    }
    y += 1;
    let rows = rows(app);
    let total = app.session.steps.len();
    // Columns for as many of the latest Steps as fit, always with the chosen one.
    let cells = if area.width >= 110 {
        20
    } else if area.width >= 80 {
        10
    } else {
        0
    };
    let sizes = if area.width >= 64 { 13 } else { 0 };
    let fixed = cells as u16 + sizes + 4;
    let names = rows.iter().map(|r| crate::text::width(&r.path)).max().unwrap_or(0) + 18;
    let names = names.clamp(24, area.width.saturating_sub(fixed + 12).clamp(24, 64));
    let columns = ((area.width.saturating_sub(fixed + names)) / 4).max(1) as usize;
    let first = total.saturating_sub(columns).min(app.over_step);
    let shown = first..(first + columns).min(total);
    let grid = area.x + names;

    let step = &app.session.steps[app.over_step];
    put(
        buf,
        area.x,
        y,
        end,
        &[
            (format!("Step {} at {}  ", app.over_step + 1, when(step.started)), t.ink()),
            (fit(&step.title, area.width.saturating_sub(18), false), t.text()),
        ],
    );
    y += 2;
    for (at, step) in shown.clone().enumerate() {
        let style = if step == app.over_step { t.mark() } else { t.quiet() };
        put(buf, grid + at as u16 * 4, y, end, &[(format!("{:^3}", step + 1), style)]);
    }
    y += 1;
    let height = area.bottom().saturating_sub(y + 2) as usize;
    // Sizes sit right after the columns, so the eye does not cross an empty screen.
    let sizes_end = (grid + shown.len() as u16 * 4 + 2 + sizes).min(end - cells as u16 - 2);
    let from = (app.over_row as i32 - height as i32 / 2).clamp(0, (rows.len() as i32 - height as i32).max(0)) as usize;
    let most = rows.iter().map(|r| size(app, r)).map(|(a, b)| a + b).max().unwrap_or(1);
    for (at, row) in rows.iter().enumerate().skip(from).take(height) {
        let y = y + (at - from) as u16;
        let chosen = at == app.over_row;
        let line = Rect::new(area.x, y, area.width, 1);
        if chosen {
            buf.set_style(line, if t.bare() { t.bold() } else { t.here() });
            put(buf, area.x, y, end, &[("▌".into(), t.ink())]);
        }
        hits.push((line, Hit::Cell(at, None)));
        let lead = match (row.folder, row.open) {
            (true, true) => "▾ ",
            (true, false) => "▸ ",
            (false, true) => "    ",
            _ => "  ",
        };
        let room = names.saturating_sub(4 + lead.chars().count() as u16);
        let (name, more) = if row.folder {
            let more = format!("  {} files", row.count);
            (fit(&row.path, room.saturating_sub(crate::text::width(&more)), true), more)
        } else {
            let (name, folder) = named(&row.path, room);
            (name, if row.open { String::new() } else { folder })
        };
        put(
            buf,
            area.x + 2,
            y,
            grid,
            &[(lead.into(), t.quiet()), (name, if chosen { t.bold() } else { t.text() }), (more, t.quiet())],
        );
        for (column, step) in shown.clone().enumerate() {
            let glyph = cell(app, row, step);
            let x = grid + column as u16 * 4;
            let style = match glyph {
                _ if chosen && step == app.over_step => t.mark(),
                "·" => t.rule(),
                "✓" => t.quiet(),
                _ => t.bold(),
            };
            put(buf, x, y, end, &[(format!(" {glyph} "), style)]);
            hits.push((Rect::new(x, y, 4, 1), Hit::Cell(at, Some(step))));
        }
        let total = size(app, row);
        if sizes > 0 {
            put_right(
                buf,
                sizes_end,
                y,
                &tint::sizes(t, t.quiet(), &format!("{:>6} {:>6}", format!("+{}", total.0), format!("−{}", total.1))),
            );
        }
        if cells > 0 {
            put(buf, sizes_end + 2, y, end, &bar(t, total, most, cells, false));
        }
    }
    let legend = "○ to review   ◐ partly reviewed   ✓ reviewed   ↻ changed since you reviewed it";
    put(buf, area.x, area.bottom() - 1, end, &[(fit(legend, area.width, false), t.quiet())]);
}
