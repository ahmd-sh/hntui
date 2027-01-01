// Word wrap that reproduces OpenTUI's `wrapMode: "word"` line breaks, probed
// against its test renderer: fill greedily to the width, then break *after*
// the last boundary character inside the line (whitespace and a set of
// punctuation, so URLs break after "/"). No boundary → hard break. Spaces
// are never trimmed, so a continuation line can start with one.

use crate::canvas::G;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

fn is_boundary(s: &str) -> bool {
    matches!(
        s,
        " " | "\t" | "/" | "-" | "." | "," | ":" | ";" | "(" | ")" | "[" | "]" | "{" | "}" | "\\" | "?" | "!"
    )
}

// What line breaking needs to know about one grapheme.
struct Unit {
    w: usize,
    boundary: bool,
    newline: bool,
}

fn unit(s: &str, w: usize) -> Unit {
    Unit { w, boundary: is_boundary(s), newline: s == "\n" || s == "\r\n" }
}

// each line as a range of units
fn breaks(units: &[Unit], width: usize) -> Vec<(usize, usize)> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut start = 0;
    for para in units.split(|u| u.newline) {
        let end = start + para.len();
        let mut at = start;
        loop {
            // longest prefix that fits
            let mut n = at;
            let mut used = 0;
            while n < end && used + units[n].w <= width {
                used += units[n].w;
                n += 1;
            }
            if n == end {
                lines.push((at, end));
                break;
            }
            let n = n.max(at + 1);
            let cut = match units[at..n].iter().rposition(|u| u.boundary) {
                Some(i) => at + i + 1,
                None => n,
            };
            lines.push((at, cut));
            at = cut;
        }
        start = end + 1;
    }
    lines
}

pub fn wrap(gs: &[G], width: usize) -> Vec<Vec<G>> {
    let units: Vec<Unit> = gs.iter().map(|g| unit(&g.s, g.w)).collect();
    breaks(&units, width).into_iter().map(|(a, b)| gs[a..b].to_vec()).collect()
}

/// Wraps text of a single style: each line as a byte range of `text`.
pub fn wrap_text(text: &str, width: usize) -> Vec<Range<usize>> {
    let (mut units, mut at) = (Vec::with_capacity(text.len()), Vec::with_capacity(text.len() + 1));
    for (i, g) in text.grapheme_indices(true) {
        units.push(unit(g, if g == "\t" { 1 } else { g.width() }));
        at.push(i);
    }
    at.push(text.len());
    breaks(&units, width).into_iter().map(|(a, b)| at[a]..at[b]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{styled, Style};
    use crate::color::Rgba;

    fn w(s: &str) -> Vec<String> {
        let lines: Vec<String> = wrap(&styled(s, Style::fg(Rgba::WHITE)), 12)
            .into_iter()
            .map(|l| l.iter().map(|g| g.s.as_str()).collect())
            .collect();
        assert_eq!(lines, wrap_text(s, 12).into_iter().map(|r| &s[r]).collect::<Vec<_>>());
        lines
    }

    // Every expectation below is OpenTUI's actual output at width 12.
    #[test]
    fn matches_opentui() {
        assert_eq!(w("aaaa bbbb cccc dddd"), ["aaaa bbbb ", "cccc dddd"]);
        assert_eq!(w("aaaaa/bbbbbbbbb"), ["aaaaa/", "bbbbbbbbb"]);
        assert_eq!(w("aaaaa_bbbbbbbbb"), ["aaaaa_bbbbbb", "bbb"]);
        assert_eq!(w("aaaa  bbbb    cccc"), ["aaaa  bbbb  ", "  cccc"]);
        assert_eq!(w("aaaa bbbb cc dd"), ["aaaa bbbb ", "cc dd"]);
        assert_eq!(w("aaaaaaaaaaaa bb"), ["aaaaaaaaaaaa", " bb"]);
        assert_eq!(w("aaaaaaaaaaa bb"), ["aaaaaaaaaaa ", "bb"]);
        assert_eq!(w("aaaaaaaaaaaab bb"), ["aaaaaaaaaaaa", "b bb"]);
        assert_eq!(w("aaaa bbbbbbb  cc"), ["aaaa ", "bbbbbbb  cc"]);
        assert_eq!(w("aa,bbbbbbbbbbbbbbbbbbbbbb"), ["aa,", "bbbbbbbbbbbb", "bbbbbbbbbb"]);
        assert_eq!(w("ab\n\ncd efgh ijklmnop"), ["ab", "", "cd efgh ", "ijklmnop"]);
    }
}
