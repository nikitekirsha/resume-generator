//! From positioned glyphs to lines of text in reading order.
//!
//! Glyphs are grouped into rows by baseline; a row is cut into words where the gap between two
//! glyphs is wider than a fifth of an em, and a gap wider than a whole em is kept as a tab (the
//! dates at the right edge of an entry, a column of a table). A page with two text columns, found
//! as a vertical gutter that few rows cross, is read column by column.

// Coordinates are page points: small, and the casts below turn them into bin indices.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use super::interpret::Glyph;
use crate::line::Line;

/// A gap wider than this fraction of the font size separates words.
const WORD_GAP: f32 = 0.17;
/// A gap wider than this many font sizes is a tab.
const TAB_GAP: f32 = 1.0;
/// Two glyphs whose baselines differ by less than this fraction of the size share a row.
const ROW_TOLERANCE: f32 = 0.3;
/// A vertical distance larger than this many font sizes between two baselines is a blank line.
const BLANK_GAP: f32 = 1.8;
/// A column holds at least this share of the width of the text; shorter blocks at the right edge
/// are dates.
const MIN_COLUMN_SHARE: f32 = 0.22;
/// Narrowest gutter between columns, in points.
const MIN_GUTTER: f32 = 14.0;

struct Row {
    y: f32,
    glyphs: Vec<Glyph>,
}

/// The lines of one page in reading order.
pub(super) fn page_lines(mut glyphs: Vec<Glyph>) -> Vec<Line> {
    glyphs.retain(|g| g.size > 0.0);
    glyphs.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x0.total_cmp(&b.x0)));
    let mut rows: Vec<Row> = Vec::new();
    for glyph in glyphs {
        match rows.last_mut() {
            Some(row) if (glyph.y - row.y).abs() <= ROW_TOLERANCE * glyph.size => {
                row.glyphs.push(glyph);
            }
            _ => rows.push(Row {
                y: glyph.y,
                glyphs: vec![glyph],
            }),
        }
    }
    for row in &mut rows {
        row.glyphs.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        remove_doubled_glyphs(&mut row.glyphs);
    }
    let lines = match find_gutter(&rows) {
        Some(gutter) => columns_in_order(rows, gutter),
        None => rows
            .into_iter()
            .map(|r| (r.y, row_line(&r.glyphs)))
            .collect(),
    };
    mark_blank_lines(lines)
}

/// Bold text is often drawn twice with a small offset; keep one copy.
fn remove_doubled_glyphs(glyphs: &mut Vec<Glyph>) {
    glyphs
        .dedup_by(|b, a| a.text == b.text && (b.x0 - a.x0).abs() < 0.3 && (b.y - a.y).abs() < 0.3);
}

/// A gutter: the x range between two columns.
#[derive(Clone, Copy)]
struct Gutter {
    from: f32,
    to: f32,
}

/// Looks for a vertical gap that the rows keep clear and that has a column of text on each side.
fn find_gutter(rows: &[Row]) -> Option<Gutter> {
    let glyphs = || rows.iter().flat_map(|r| r.glyphs.iter());
    let min_x = glyphs().map(|g| g.x0).fold(f32::INFINITY, f32::min);
    let max_x = glyphs().map(|g| g.x1).fold(f32::NEG_INFINITY, f32::max);
    if rows.len() < 8 || !(max_x - min_x).is_finite() || max_x - min_x < 4.0 * MIN_GUTTER {
        return None;
    }
    let width = (max_x - min_x).ceil() as usize + 1;
    // For every point, how many rows have ink there.
    let mut covered = vec![0usize; width];
    for row in rows {
        let mut marks = vec![false; width];
        for g in &row.glyphs {
            let from = (g.x0 - min_x).max(0.0) as usize;
            let to = ((g.x1 - min_x).ceil() as usize).min(width - 1);
            for mark in marks.iter_mut().take(to + 1).skip(from) {
                *mark = true;
            }
        }
        for (count, mark) in covered.iter_mut().zip(marks) {
            *count += usize::from(mark);
        }
    }
    let limit = rows.len() / 5;
    // The widest run of nearly clear points away from the page edges.
    let mut best: Option<(usize, usize)> = None;
    let mut run_start = None;
    for (i, count) in covered.iter().enumerate() {
        if *count <= limit {
            run_start.get_or_insert(i);
        } else if let Some(start) = run_start.take()
            && start > 0
            && best.is_none_or(|(s, e)| i - start > e - s)
        {
            best = Some((start, i));
        }
    }
    let (start, end) = best?;
    if (end - start) as f32 >= MIN_GUTTER {
        let gutter = Gutter {
            from: min_x + start as f32,
            to: min_x + end as f32,
        };
        has_two_columns(rows, gutter).then_some(gutter)
    } else {
        None
    }
}

/// Whether the text left and right of the gutter forms two real columns: several rows on each
/// side, and the right-hand rows start at about one x (right-aligned dates do not).
fn has_two_columns(rows: &[Row], gutter: Gutter) -> bool {
    let all = || rows.iter().flat_map(|r| r.glyphs.iter());
    let content_width = all().map(|g| g.x1).fold(f32::NEG_INFINITY, f32::max)
        - all().map(|g| g.x0).fold(f32::INFINITY, f32::min);
    let mut left = 0usize;
    let mut right_widths: Vec<f32> = Vec::new();
    let mut right_starts: Vec<f32> = Vec::new();
    let mut crossing = 0usize;
    for row in rows {
        let has_left = row.glyphs.iter().any(|g| g.x1 <= gutter.from);
        let right: Vec<&Glyph> = row.glyphs.iter().filter(|g| g.x0 >= gutter.to).collect();
        let crosses = row
            .glyphs
            .iter()
            .any(|g| g.x0 < gutter.from && g.x1 > gutter.to);
        if crosses {
            crossing += 1;
        }
        left += usize::from(has_left);
        if let (Some(first), Some(last)) = (right.first(), right.last()) {
            right_starts.push(first.x0);
            right_widths.push(last.x1 - first.x0);
        }
    }
    if left < 4 || right_starts.len() < 4 || crossing * 4 > rows.len() {
        return false;
    }
    // Dates set at the right margin are short; a column is not.
    right_widths.sort_by(f32::total_cmp);
    if right_widths[right_widths.len() / 2] < MIN_COLUMN_SHARE * content_width {
        return false;
    }
    let mode = right_starts
        .iter()
        .map(|candidate| {
            right_starts
                .iter()
                .filter(|s| (**s - candidate).abs() < 2.0)
                .count()
        })
        .max()
        .unwrap_or(0);
    mode * 10 >= right_starts.len() * 6
}

/// Rows grouped in bands between full-width rows; inside a band the left column is read first.
fn columns_in_order(rows: Vec<Row>, gutter: Gutter) -> Vec<(f32, Line)> {
    let mut out = Vec::new();
    let mut left: Vec<(f32, Line)> = Vec::new();
    let mut right: Vec<(f32, Line)> = Vec::new();
    let flush = |left: &mut Vec<(f32, Line)>,
                 right: &mut Vec<(f32, Line)>,
                 out: &mut Vec<(f32, Line)>| {
        // The column that holds the largest type (the name) goes first.
        let size = |lines: &[(f32, Line)]| lines.iter().map(|(_, l)| l.size).fold(0.0, f32::max);
        if size(right) > size(left) {
            out.append(right);
            out.append(left);
        } else {
            out.append(left);
            out.append(right);
        }
    };
    for row in rows {
        let crosses = row
            .glyphs
            .iter()
            .any(|g| g.x0 < gutter.to && g.x1 > gutter.from);
        if crosses {
            flush(&mut left, &mut right, &mut out);
            out.push((row.y, row_line(&row.glyphs)));
            continue;
        }
        let (l, r): (Vec<Glyph>, Vec<Glyph>) =
            row.glyphs.into_iter().partition(|g| g.x1 <= gutter.from);
        if !l.is_empty() {
            left.push((row.y, row_line(&l)));
        }
        if !r.is_empty() {
            right.push((row.y, row_line(&r)));
        }
    }
    flush(&mut left, &mut right, &mut out);
    out
}

fn row_line(glyphs: &[Glyph]) -> Line {
    let mut text = String::new();
    let mut previous: Option<&Glyph> = None;
    for glyph in glyphs {
        if let Some(prev) = previous {
            let gap = glyph.x0 - prev.x1;
            let size = prev.size.max(glyph.size);
            if gap > TAB_GAP * size {
                text.push('\t');
            } else if gap > WORD_GAP * size {
                text.push(' ');
            }
        }
        text.push_str(&glyph.text);
        previous = Some(glyph);
    }
    let letters = glyphs
        .iter()
        .filter(|g| g.text.chars().any(char::is_alphanumeric));
    let (count, bold) = letters.clone().fold((0usize, 0usize), |(n, b), g| {
        (n + 1, b + usize::from(g.bold))
    });
    // The size of the line is the size most of its letters are set in.
    let size = letters
        .map(|g| g.size)
        .fold(Vec::<(f32, usize)>::new(), |mut tally, s| {
            match tally.iter_mut().find(|(known, _)| (known - s).abs() < 0.2) {
                Some((_, n)) => *n += 1,
                None => tally.push((s, 1)),
            }
            tally
        })
        .into_iter()
        .max_by_key(|(_, n)| *n)
        .map_or(0.0, |(s, _)| s);
    Line {
        text,
        left: glyphs.first().map_or(0.0, |g| g.x0),
        right: glyphs.last().map_or(0.0, |g| g.x1),
        size,
        bold: count > 0 && bold * 10 >= count * 6,
        ..Line::default()
    }
}

fn mark_blank_lines(lines: Vec<(f32, Line)>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    let mut previous: Option<(f32, f32)> = None;
    for (y, mut line) in lines {
        if let Some((prev_y, prev_size)) = previous {
            let distance = y - prev_y;
            line.blank_before = distance > BLANK_GAP * prev_size.max(line.size) || distance < 0.0;
        }
        previous = Some((y, line.size));
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(text: &str, x: f32, y: f32) -> Glyph {
        Glyph {
            text: text.to_owned(),
            x0: x,
            x1: x + 5.0,
            y,
            size: 10.0,
            bold: false,
        }
    }

    /// Glyphs of `text` from `x`, five points per letter, with a seven point gap for a space.
    fn word_run(text: &str, mut x: f32, y: f32) -> Vec<Glyph> {
        let mut out = Vec::new();
        for c in text.chars() {
            if c == ' ' {
                x += 2.0;
            } else {
                out.push(glyph(&c.to_string(), x, y));
                x += 5.0;
            }
        }
        out
    }

    #[test]
    fn glyphs_on_one_baseline_make_a_line_with_spaces_between_words() {
        let lines = page_lines(word_run("Hello big world", 50.0, 100.0));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hello big world");
    }

    #[test]
    fn a_gap_wider_than_an_em_becomes_a_tab() {
        let mut glyphs = word_run("Engineer", 50.0, 100.0);
        glyphs.extend(word_run("2021", 400.0, 100.0));
        let lines = page_lines(glyphs);
        assert_eq!(lines[0].text, "Engineer\t2021");
    }

    #[test]
    fn lines_come_top_to_bottom() {
        let mut glyphs = word_run("second", 50.0, 140.0);
        glyphs.extend(word_run("first", 50.0, 100.0));
        let texts: Vec<_> = page_lines(glyphs).into_iter().map(|l| l.text).collect();
        assert_eq!(texts, ["first", "second"]);
    }

    #[test]
    fn two_columns_are_read_one_after_the_other() {
        let mut glyphs = Vec::new();
        for row in 0u8..10 {
            let y = 100.0 + f32::from(row) * 14.0;
            glyphs.extend(word_run(&format!("left{row}"), 50.0, y));
            glyphs.extend(word_run(&format!("right column text {row}"), 300.0, y));
        }
        let texts: Vec<_> = page_lines(glyphs).into_iter().map(|l| l.text).collect();
        let expected: Vec<String> = (0..10)
            .map(|r| format!("left{r}"))
            .chain((0..10).map(|r| format!("right column text {r}")))
            .collect();
        assert_eq!(texts, expected);
    }

    #[test]
    fn right_aligned_dates_do_not_make_two_columns() {
        let mut glyphs = Vec::new();
        for row in 0u8..10 {
            let y = 100.0 + f32::from(row) * 14.0;
            glyphs.extend(word_run(&format!("Job{row}"), 50.0, y));
            let date = "x".repeat(usize::from(4 + row % 3));
            glyphs.extend(word_run(&date, 500.0 - 5.0 * f32::from(4 + row % 3), y));
        }
        let lines = page_lines(glyphs);
        assert_eq!(lines.len(), 10);
        assert!(lines[0].text.starts_with("Job0\t"));
    }
}
