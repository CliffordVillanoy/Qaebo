//! Every value in the output comes from here. Identity-like and financial values use reserved,
//! fictional or published test ranges only.

use super::spec::{Field, FieldType, Spec};

/// Payment-provider published test card numbers (Stripe).
pub const CARDS: [&str; 7] = [
    "4242424242424242",
    "4000056655665556",
    "5555555555554444",
    "2223003122003222",
    "378282246310005",
    "6011111111111117",
    "4000000000000002",
];

/// Keeps integers at 12 digits, below the length of a card number.
const INTEGER_LIMIT: i64 = 999_999_999_999;
const MAX_TEXT_LENGTH: i64 = 200;
const FIRST: [&str; 12] = [
    "Alex", "Sam", "Jordan", "Riley", "Casey", "Morgan", "Jamie", "Avery", "Quinn", "Rowan",
    "Skyler", "Devon",
];
const LAST: [&str; 12] = [
    "Sample",
    "Tester",
    "Example",
    "Demo",
    "Placeholder",
    "Mockson",
    "Fixture",
    "Stubbs",
    "Dummett",
    "Trialo",
    "Probe",
    "Canary",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    /// Already formatted, so decimals stay exact.
    Number(String),
    Bool(bool),
    Empty,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

/// xorshift64*: repeatable for a seed. Test data needs variety, not secrecy.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn between(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high.abs_diff(low) + 1)) as i64
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.next() as usize % items.len()]
    }
}

pub fn generate(spec: &Spec, seed: u64) -> Table {
    let curated: Vec<String> =
        serde_json::from_str(include_str!("tier_b.json")).expect("tier_b.json");
    let mut random = Random(seed.wrapping_add(0x9e37_79b9_7f4a_7c15).max(1));
    let rows = (0..spec.rows)
        .map(|row| {
            spec.fields
                .iter()
                .map(|field| cell(field, row, spec.edge_cases, &curated, &mut random))
                .collect()
        })
        .collect();
    Table {
        headers: spec.fields.iter().map(|f| f.name.clone()).collect(),
        rows,
    }
}

fn cell(
    field: &Field,
    row: usize,
    edge_cases: bool,
    curated: &[String],
    random: &mut Random,
) -> Cell {
    let text = Cell::Text;
    match field.kind {
        FieldType::FirstName => text(random.pick(&FIRST).into()),
        FieldType::LastName => text(random.pick(&LAST).into()),
        FieldType::FullName => text(format!("{} {}", random.pick(&FIRST), random.pick(&LAST))),
        FieldType::Email => {
            let domain = random.pick(&["example.com", "example.org"]);
            text(
                format!(
                    "{}.{}{}@{domain}",
                    random.pick(&FIRST),
                    random.pick(&LAST),
                    row + 1
                )
                .to_lowercase(),
            )
        }
        FieldType::Phone => text(format!("1-555-01{:02}", random.between(0, 99))),
        FieldType::CardNumber => text(random.pick(&CARDS).into()),
        FieldType::Id => text(format!("ID-{:06}", row + 1)),
        FieldType::Secret => text(format!("PLACEHOLDER-{:04}", row + 1)),
        FieldType::Address => text(format!(
            "{} Example Street, Sample City",
            random.between(1, 999)
        )),
        FieldType::Integer => Cell::Number(number(field, row, random).to_string()),
        FieldType::Decimal => Cell::Number(format!(
            "{}.{:02}",
            number(field, row, random),
            random.between(0, 99)
        )),
        FieldType::Date => text(format!(
            "{}-{:02}-{:02}",
            random.between(2000, 2030),
            random.between(1, 12),
            random.between(1, 28)
        )),
        FieldType::Boolean => Cell::Bool(random.next().is_multiple_of(2)),
        FieldType::Enum => text(field.values[random.next() as usize % field.values.len()].clone()),
        FieldType::Text if edge_cases && row % 4 == 1 => Cell::Empty,
        FieldType::Text if edge_cases && row % 4 == 3 => {
            text(curated[(row / 4) % curated.len()].clone())
        }
        FieldType::Text => {
            let low = field.min.unwrap_or(5).clamp(1, MAX_TEXT_LENGTH);
            let high = field.max.unwrap_or(12).clamp(low, MAX_TEXT_LENGTH);
            text(
                (0..random.between(low, high))
                    .map(|_| char::from(b'a' + (random.next() % 26) as u8))
                    .collect(),
            )
        }
    }
}

/// The first two rows hold the boundaries the specification gave.
fn number(field: &Field, row: usize, random: &mut Random) -> i64 {
    let limit = |n: i64| n.clamp(-INTEGER_LIMIT, INTEGER_LIMIT);
    let low = limit(
        field
            .min
            .unwrap_or_else(|| field.max.map_or(0, |max| max.min(0))),
    );
    let high = limit(field.max.unwrap_or_else(|| low.saturating_add(1000)));
    let (low, high) = (low.min(high), low.max(high));
    match row {
        0 if field.min.is_some() => low,
        1 if field.max.is_some() => high,
        _ => random.between(low, high),
    }
}
