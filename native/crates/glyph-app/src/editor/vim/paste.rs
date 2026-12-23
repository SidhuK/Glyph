use super::{
    registers::{Held, Shape},
    sheet::{Sheet, Spot, indent_of, width},
};

fn matched(lines: Vec<String>, lead: &str) -> Vec<String> {
    let shallowest = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent_of(line).len())
        .min()
        .unwrap_or(0);
    lines
        .into_iter()
        .map(|line| match line.get(shallowest..) {
            Some(rest) if !rest.trim().is_empty() => [lead, rest].concat(),
            _ => line,
        })
        .collect()
}

fn paste_lines(
    sheet: &mut Sheet,
    held: &Held,
    times: usize,
    after: bool,
    follow: bool,
    indent: bool,
) {
    let here = sheet.cursor.line;
    let text = held.text.strip_suffix('\n').unwrap_or(&held.text);
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    if indent {
        let lead = indent_of(sheet.line(here)).to_owned();
        lines = matched(lines, &lead);
    }
    let count = lines.len() * times;
    let lines = lines.iter().cycle().take(count).cloned().collect();
    let at = here + usize::from(after);
    sheet.rewrite(at..at, lines);
    let line = if follow {
        (at + count).min(sheet.len() - 1)
    } else {
        at
    };
    let column = if follow { 0 } else { sheet.first_text(line) };
    sheet.cursor = Spot::new(line, column);
}

fn paste_block(sheet: &mut Sheet, held: &Held, times: usize, column: usize) {
    let first = sheet.cursor.line;
    let rows: Vec<&str> = held.text.split('\n').collect();
    let across = rows.iter().map(|row| width(row)).max().unwrap_or(0);
    let missing = (first + rows.len()).saturating_sub(sheet.len());
    if missing > 0 {
        let end = sheet.len();
        sheet.rewrite(end..end, vec![String::new(); missing]);
    }
    for (step, row) in rows.into_iter().enumerate() {
        let line = first + step;
        let room = sheet.width(line);
        let lead = " ".repeat(column.saturating_sub(room));
        let filled = [row, &" ".repeat(across - width(row))].concat();
        let mut text = [lead, filled.repeat(times)].concat();
        if room <= column {
            text.truncate(text.trim_end().len());
        }
        sheet.put(Spot::new(line, column.min(room)), &text);
    }
    sheet.cursor = Spot::new(first, column);
}

pub fn paste(
    sheet: &mut Sheet,
    held: &Held,
    times: usize,
    after: bool,
    follow: bool,
    indent: bool,
) {
    let spot = sheet.cursor;
    let beside = Spot::new(
        spot.line,
        if after {
            sheet.next_column(spot)
        } else {
            spot.column
        },
    );
    match held.shape {
        Shape::Lines => paste_lines(sheet, held, times, after, follow, indent),
        Shape::Block => paste_block(sheet, held, times, beside.column),
        Shape::Letters if held.text.is_empty() => {}
        Shape::Letters => {
            let end = sheet.put(beside, &held.text.repeat(times));
            sheet.cursor = if follow {
                end
            } else if end.line == beside.line {
                Spot::new(end.line, sheet.previous_column(end))
            } else {
                beside
            };
        }
    }
}
