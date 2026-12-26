//! The picture of one frame: a grid of styled cells. The screens draw on it, tests read it, and OpenTUI
//! paints it. It exists so that drawing needs no terminal, and so that a window can fade what is under it.

use crate::looks::OWN;
use opentui::prelude::{Attributes, Color, Component, Painter, Style};
use std::ops::{Index, IndexMut};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

/// An area of the screen, in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    pub const fn new(x: u16, y: u16, width: u16, height: u16) -> Rect {
        Rect { x, y, width, height }
    }
    pub const fn right(self) -> u16 {
        self.x.saturating_add(self.width)
    }
    pub const fn bottom(self) -> u16 {
        self.y.saturating_add(self.height)
    }
    pub fn contains(self, x: u16, y: u16) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    /// What is written here: usually one character, with whatever combines with it.
    symbol: String,
    pub fg: Color,
    pub bg: Color,
    pub attributes: Attributes,
}

impl Cell {
    fn blank() -> Cell {
        Cell { symbol: String::new(), fg: OWN, bg: OWN, attributes: Attributes::NONE }
    }
    pub fn symbol(&self) -> &str {
        if self.symbol.is_empty() { " " } else { &self.symbol }
    }
    /// Lays a style over the one already here.
    fn patch(&mut self, style: Style) {
        self.fg = style.fg.unwrap_or(self.fg);
        self.bg = style.bg.unwrap_or(self.bg);
        // Never bold and dim at once: some terminals then show only the one they got last.
        if style.attributes.contains(Attributes::BOLD) {
            self.attributes = (self.attributes | style.attributes) & !Attributes::DIM;
        } else if style.attributes.contains(Attributes::DIM) {
            self.attributes = (self.attributes | style.attributes) & !Attributes::BOLD;
        } else {
            self.attributes |= style.attributes;
        }
    }
    /// Replaces the style that was here.
    pub fn restyle(&mut self, style: Style) {
        (self.fg, self.bg, self.attributes) = (OWN, OWN, Attributes::NONE);
        self.patch(style);
    }
    pub fn clear(&mut self) {
        *self = Cell::blank();
    }
    /// The terminal's own colours are left out, so it draws them itself.
    fn style(&self) -> Style {
        let own = |color: Color| (color != OWN).then_some(color);
        Style { fg: own(self.fg), bg: own(self.bg), attributes: self.attributes }
    }
}

pub struct Buffer {
    pub area: Rect,
    cells: Vec<Cell>,
}

impl Index<(u16, u16)> for Buffer {
    type Output = Cell;
    fn index(&self, (x, y): (u16, u16)) -> &Cell {
        assert!(self.area.contains(x, y), "{x},{y} is outside {:?}", self.area);
        &self.cells[y as usize * self.area.width as usize + x as usize]
    }
}

impl IndexMut<(u16, u16)> for Buffer {
    fn index_mut(&mut self, (x, y): (u16, u16)) -> &mut Cell {
        assert!(self.area.contains(x, y), "{x},{y} is outside {:?}", self.area);
        &mut self.cells[y as usize * self.area.width as usize + x as usize]
    }
}

impl Buffer {
    pub fn empty((width, height): (u16, u16)) -> Buffer {
        let area = Rect::new(0, 0, width, height);
        Buffer { area, cells: vec![Cell::blank(); width as usize * height as usize] }
    }

    /// Lays a style over an area, whatever is written there.
    pub fn set_style(&mut self, area: Rect, style: Style) {
        for y in area.y..area.bottom().min(self.area.height) {
            for x in area.x..area.right().min(self.area.width) {
                self[(x, y)].patch(style);
            }
        }
    }

    /// Writes one row of text up to the column `end`, and returns the next free column.
    pub fn write(&mut self, x: u16, y: u16, end: u16, text: &str, style: Style) -> u16 {
        let (mut x, end) = (x, end.min(self.area.width));
        if y >= self.area.height {
            return x;
        }
        for symbol in text.graphemes(true).filter(|s| !s.contains(char::is_control)) {
            let wide = symbol.width() as u16;
            if wide == 0 {
                continue;
            }
            if x.saturating_add(wide) > end {
                break;
            }
            let cell = &mut self[(x, y)];
            cell.symbol.clear();
            cell.symbol.push_str(symbol);
            cell.patch(style);
            for hidden in x + 1..x + wide {
                self[(hidden, y)].clear();
            }
            x += wide;
        }
        x
    }

    pub fn border(&mut self, area: Rect, style: Style) {
        if area.width < 2 || area.height < 2 {
            return;
        }
        let (right, bottom) = (area.right() - 1, area.bottom() - 1);
        let across = "─".repeat(area.width as usize - 2);
        for (y, from, to) in [(area.y, "┌", "┐"), (bottom, "└", "┘")] {
            self.write(area.x, y, area.right(), &format!("{from}{across}{to}"), style);
        }
        for y in area.y + 1..bottom {
            self.write(area.x, y, right, "│", style);
            self.write(right, y, area.right(), "│", style);
        }
    }
}

impl Component for Buffer {
    /// Runs of one style. A run ends after a wide or combined symbol: OpenTUI may measure it differently, and
    /// then only that symbol is off, not the rest of the row.
    fn paint(&self, painter: &mut Painter<'_>) {
        let mut run = String::new();
        for y in 0..self.area.height {
            let mut x = 0;
            while x < self.area.width {
                let (from, style) = (x, self[(x, y)].style());
                run.clear();
                while x < self.area.width && self[(x, y)].style() == style {
                    let symbol = self[(x, y)].symbol();
                    run.push_str(symbol);
                    x += (symbol.width() as u16).max(1);
                    if symbol.width() > 1 || symbol.chars().nth(1).is_some() {
                        break;
                    }
                }
                painter.text(from.into(), y.into(), &run, style);
            }
        }
    }
}
