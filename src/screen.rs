// Puts finished frames on the terminal: one write per frame, holding only
// what changed. When a pane scrolls, the terminal is told to move the rows it
// already has, so only the newly exposed ones are sent.

use crate::app::Pane;
use crate::canvas::Canvas;
use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use std::io::{self, Write};

/// The rows a pane scrolls in, and how far down it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Scrolled {
    pub pane: Pane,
    pub y: i32,
    pub h: i32,
    pub top: i32,
}

#[derive(Default)]
pub struct Screen {
    // what the terminal shows now
    shown: Buffer,
    next: Buffer,
    scrolled: Option<Scrolled>,
    out: Vec<u8>,
}

impl Screen {
    pub fn draw(&mut self, frame: &Canvas, scrolled: Option<Scrolled>, to: &mut impl Write) -> io::Result<()> {
        self.encode(frame, scrolled)?;
        if !self.out.is_empty() {
            to.write_all(&self.out)?;
            to.flush()?;
        }
        Ok(())
    }

    fn encode(&mut self, frame: &Canvas, scrolled: Option<Scrolled>) -> io::Result<()> {
        self.out.clear();
        // synchronized update: the terminal shows the frame all at once
        self.out.extend(b"\x1b[?2026h");
        let empty = self.out.len();
        let area = Rect::new(0, 0, frame.w as u16, frame.h as u16);
        if self.shown.area != area {
            self.shown = Buffer::empty(area);
            self.next = Buffer::empty(area);
            self.out.extend(b"\x1b[0m\x1b[2J");
        } else if let (Some(a), Some(b)) = (self.scrolled, scrolled) {
            if (a.pane, a.y, a.h) == (b.pane, b.y, b.h) {
                self.shift(b.y, b.h, b.top - a.top);
            }
        }
        self.scrolled = scrolled;
        frame.flush_into(&mut self.next);
        let changes = self.shown.diff(&self.next);
        if !changes.is_empty() {
            CrosstermBackend::new(&mut self.out).draw(changes.into_iter())?;
        }
        std::mem::swap(&mut self.shown, &mut self.next);
        if self.out.len() == empty {
            self.out.clear();
        } else {
            self.out.extend(b"\x1b[?2026l");
        }
        Ok(())
    }

    fn shift(&mut self, y: i32, h: i32, by: i32) {
        let n = by.abs();
        if n == 0 || n >= h {
            return;
        }
        let dir = if by > 0 { 'S' } else { 'T' };
        let _ = write!(self.out, "\x1b[0m\x1b[{};{}r\x1b[{n}{dir}\x1b[r", y + 1, y + h);
        let w = self.shown.area.width as usize;
        let rows = &mut self.shown.content[y as usize * w..(y + h) as usize * w];
        let cells = n as usize * w;
        if by > 0 {
            rows.rotate_left(cells);
            let len = rows.len();
            rows[len - cells..].fill(Cell::EMPTY);
        } else {
            rows.rotate_right(cells);
            rows[..cells].fill(Cell::EMPTY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Style;
    use crate::color::Rgba;

    fn frame(top: i32) -> Canvas {
        let mut c = Canvas::new(20, 10);
        for y in 0..10 {
            let s = if (2..9).contains(&y) { format!("row {}", top + y) } else { "fixed".into() };
            c.str(0, y, &s, Style::fg(Rgba::WHITE));
        }
        c
    }

    #[test]
    fn scrolling_moves_rows_and_unchanged_frames_send_nothing() {
        let at = |top| Some(Scrolled { pane: Pane::List, y: 2, h: 7, top });
        let mut s = Screen::default();
        s.encode(&frame(0), at(0)).unwrap();
        s.encode(&frame(0), at(0)).unwrap();
        assert!(s.out.is_empty());
        for (top, code) in [(2, "\x1b[3;9r\x1b[2S\x1b[r"), (1, "\x1b[3;9r\x1b[1T\x1b[r")] {
            s.encode(&frame(top), at(top)).unwrap();
            let out = String::from_utf8(s.out.clone()).unwrap();
            assert!(out.contains(code), "{out:?}");
            assert!(!out.contains("fixed"));
            let mut want = Buffer::empty(s.shown.area);
            frame(top).flush_into(&mut want);
            assert_eq!(s.shown, want);
        }
    }
}
