//! The table as JSON or CSV, within the size limit. A CSV cell never starts a spreadsheet formula.

use super::generate::{Cell, Table};

/// Provisional v0 limit on the saved file.
pub const MAX_OUTPUT_BYTES: usize = 100 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Json,
    Csv,
}

pub struct Output {
    pub text: String,
    /// Rows that fitted within the size limit.
    pub rows: usize,
}

pub fn render(table: &Table, format: Format) -> Output {
    let (mut text, separator, end) = match format {
        Format::Json => ("[\n".to_string(), ",\n", "\n]\n"),
        Format::Csv => (csv_line(table.headers.iter().map(|h| csv_text(h))), "", ""),
    };
    let mut rows = 0;
    for row in &table.rows {
        let line = match format {
            Format::Json => json_row(&table.headers, row),
            Format::Csv => csv_line(row.iter().map(csv_cell)),
        };
        if text.len() + separator.len() + line.len() + end.len() > MAX_OUTPUT_BYTES {
            break;
        }
        if rows > 0 {
            text.push_str(separator);
        }
        text.push_str(&line);
        rows += 1;
    }
    text.push_str(end);
    Output { text, rows }
}

fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Written by hand so that the keys stay in the order of the fields.
fn json_row(headers: &[String], row: &[Cell]) -> String {
    let pairs: Vec<String> = headers
        .iter()
        .zip(row)
        .map(|(header, cell)| {
            let value = match cell {
                Cell::Text(text) => quoted(text),
                Cell::Number(number) => number.clone(),
                Cell::Bool(flag) => flag.to_string(),
                Cell::Empty => "\"\"".to_string(),
            };
            format!("    {}: {value}", quoted(header))
        })
        .collect();
    format!("  {{\n{}\n  }}", pairs.join(",\n"))
}

fn csv_line(cells: impl Iterator<Item = String>) -> String {
    format!("{}\r\n", cells.collect::<Vec<_>>().join(","))
}

fn csv_cell(cell: &Cell) -> String {
    match cell {
        Cell::Text(text) => csv_text(text),
        Cell::Number(number) => number.clone(),
        Cell::Bool(flag) => flag.to_string(),
        Cell::Empty => String::new(),
    }
}

fn csv_text(text: &str) -> String {
    // A plain number such as -5 or +3.5 cannot run as a formula.
    let number = text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.'))
        && text.parse::<f64>().is_ok();
    let guard = if !number && text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        "'"
    } else {
        ""
    };
    let safe = format!("{guard}{text}");
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}
