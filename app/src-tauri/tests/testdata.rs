use app_lib::testdata::generate::{CARDS, Cell, Table, generate};
use app_lib::testdata::render::{Format, render};
use app_lib::testdata::scan::{Finding, scan};
use app_lib::testdata::spec::{FieldType, MAX_FIELDS, MAX_ROWS, Spec, parse};
use serde_json::{Value, json};

fn spec_json(rows: u64, fields: Value) -> String {
    json!({"rows": rows, "fields": fields}).to_string()
}

fn spec(rows: u64, fields: Value, request: &str) -> Spec {
    parse(&spec_json(rows, fields), request).expect("spec")
}

fn all_types() -> Value {
    let types = [
        "full_name",
        "first_name",
        "last_name",
        "email",
        "phone",
        "card_number",
        "id",
        "address",
        "integer",
        "decimal",
        "date",
        "boolean",
        "string",
    ];
    let mut fields: Vec<Value> = types
        .iter()
        .map(|t| json!({"name": format!("f_{t}"), "type": t}))
        .collect();
    fields.push(json!({"name": "plan", "type": "enum", "values": ["Free", "Pro"]}));
    Value::Array(fields)
}

fn column(table: &Table, name: &str) -> Vec<Cell> {
    let at = table.headers.iter().position(|h| h == name).expect(name);
    table.rows.iter().map(|row| row[at].clone()).collect()
}

fn text(cell: &Cell) -> &str {
    match cell {
        Cell::Text(value) | Cell::Number(value) => value,
        _ => "",
    }
}

// Task 2

#[test]
fn a_valid_specification_keeps_rows_fields_and_types() {
    let s = spec(
        3,
        json!([{"name": "age", "type": "integer", "min": 18, "max": 30}]),
        "3 rows of test data",
    );
    assert_eq!(
        (s.rows, s.fields.len(), s.fields[0].kind),
        (3, 1, FieldType::Integer)
    );
    assert!(!s.rows_capped && !s.fields_capped);
}

#[test]
fn bad_specifications_are_invalid() {
    let good = json!([{"name": "a", "type": "string"}]);
    let bad = [
        "not json".to_string(),
        json!({"fields": good}).to_string(),
        json!({"rows": "3", "fields": good}).to_string(),
        json!({"rows": 3, "fields": good, "extra": 1}).to_string(),
        spec_json(3, json!([])),
        spec_json(3, json!([{"name": "a", "type": "blob"}])),
        spec_json(3, json!([{"name": "a@b.com", "type": "string"}])),
        spec_json(
            3,
            json!([{"name": "a", "type": "string"}, {"name": "A", "type": "string"}]),
        ),
        spec_json(3, json!([{"name": "x".repeat(41), "type": "string"}])),
        spec_json(3, json!([{"name": "a", "type": "enum"}])),
        spec_json(
            3,
            json!([{"name": "a", "type": "enum", "values": ["' OR 1=1 --"]}]),
        ),
        spec_json(
            3,
            json!([{"name": "a", "type": "enum", "values": ["x@evil.com"]}]),
        ),
        " ".repeat(30_000),
    ];
    for raw in bad {
        assert!(parse(&raw, "test data").is_err(), "{raw}");
    }
}

#[test]
fn rows_and_fields_are_capped_and_the_request_count_wins() {
    let many: Vec<Value> = (0..MAX_FIELDS + 5)
        .map(|i| json!({"name": format!("f{i}"), "type": "string"}))
        .collect();
    let s = spec(5_000, Value::Array(many), "5000 rows of test data");
    assert_eq!((s.rows, s.fields.len()), (MAX_ROWS, MAX_FIELDS));
    assert!(s.rows_capped && s.fields_capped);
    let one = json!([{"name": "a", "type": "string"}]);
    assert_eq!(spec(3, one.clone(), "test data, 50 rows").rows, 50);
    assert_eq!(spec(3, one.clone(), "test data for 25 users").rows, 25);
    assert!(spec(3, one.clone(), "999 records of test data").rows_capped);
    // Without a count in the request the approved note says 10 rows are assumed, whatever the model asks for.
    let assumed = spec(3, one.clone(), "test data");
    assert_eq!((assumed.rows, assumed.rows_assumed), (10, true));
    assert_eq!(spec(3, one, "test data for 20 customers").rows, 20);
}

#[test]
fn the_field_name_overrides_the_model_type() {
    let cases = [
        ("email", FieldType::Email),
        ("Email address", FieldType::Email),
        ("phone_number", FieldType::Phone),
        ("card number", FieldType::CardNumber),
        ("cardNumber", FieldType::CardNumber),
        ("card holder", FieldType::FullName),
        ("first name", FieldType::FirstName),
        ("lastName", FieldType::LastName),
        ("customer name", FieldType::FullName),
        ("ssn", FieldType::Id),
        ("home address", FieldType::Address),
        ("password", FieldType::Secret),
        ("api_key", FieldType::Secret),
        ("auth token", FieldType::Secret),
        ("account number", FieldType::Secret),
        ("iban", FieldType::Secret),
    ];
    for (name, kind) in cases {
        let s = spec(
            1,
            json!([{"name": name, "type": "enum", "values": ["Alice"]}]),
            "test data",
        );
        assert_eq!(s.fields[0].kind, kind, "{name}");
    }
    for name in ["monkey", "card type", "product name", "ip address"] {
        let s = spec(1, json!([{"name": name, "type": "string"}]), "test data");
        assert_eq!(s.fields[0].kind, FieldType::Text, "{name}");
    }
}

#[test]
fn the_model_cannot_supply_a_phone_like_number_as_a_choice() {
    let raw = spec_json(
        1,
        json!([{"name": "contact", "type": "enum", "values": ["0917 123 4567"]}]),
    );
    assert!(parse(&raw, "test data").is_err());
    spec(
        1,
        json!([{"name": "size", "type": "enum", "values": ["100000"]}]),
        "test data",
    );
}

// Task 3

#[test]
fn generated_identity_values_are_reserved_or_published_over_many_seeds() {
    let s = spec(40, all_types(), "40 rows of test data");
    for seed in 0..200 {
        let table = generate(&s, seed);
        assert_eq!(
            (table.rows.len(), table.headers.len()),
            (40, s.fields.len())
        );
        for cell in column(&table, "f_email") {
            let email = text(&cell);
            assert!(
                email.ends_with("@example.com") || email.ends_with("@example.org"),
                "{email}"
            );
        }
        for cell in column(&table, "f_card_number") {
            assert!(CARDS.contains(&text(&cell)));
        }
        for cell in column(&table, "f_phone") {
            let phone = text(&cell);
            assert!(
                phone.len() == 10 && phone.starts_with("1-555-01"),
                "{phone}"
            );
        }
        for format in [Format::Json, Format::Csv] {
            assert_eq!(scan(&render(&table, format).text), Ok(()), "seed {seed}");
        }
    }
}

#[test]
fn integers_respect_bounds_and_never_look_like_a_card() {
    let s = spec(
        20,
        json!([{"name": "n", "type": "integer", "min": 5, "max": 7}, {"name": "big", "type": "integer", "min": 0, "max": 9_000_000_000_000_000_000_i64}]),
        "test data",
    );
    let table = generate(&s, 1);
    for cell in column(&table, "n") {
        assert!((5..=7).contains(&text(&cell).parse::<i64>().unwrap()));
    }
    assert_eq!(
        (text(&column(&table, "n")[0]), text(&column(&table, "n")[1])),
        ("5", "7")
    );
    assert!(column(&table, "big").iter().all(|c| text(c).len() <= 12));
}

#[test]
fn edge_cases_come_from_the_curated_list_and_never_touch_identity_fields() {
    let curated: Vec<String> =
        serde_json::from_str(include_str!("../src/testdata/tier_b.json")).unwrap();
    let mut s = spec(
        20,
        json!([{"name": "comment", "type": "string"}, {"name": "email", "type": "string"}]),
        "test data",
    );
    s.edge_cases = true;
    let table = generate(&s, 1);
    let comments = column(&table, "comment");
    assert!(comments.contains(&Cell::Empty));
    assert!(
        comments
            .iter()
            .any(|c| curated.iter().any(|v| v == text(c)))
    );
    assert!(
        column(&table, "email")
            .iter()
            .all(|c| text(c).ends_with(".com") || text(c).ends_with(".org"))
    );
}

#[test]
fn the_same_seed_gives_the_same_table() {
    let s = spec(5, all_types(), "test data");
    assert_eq!(generate(&s, 7), generate(&s, 7));
    assert_ne!(generate(&s, 7), generate(&s, 8));
}

// Task 4

#[test]
fn each_unsafe_pattern_is_found() {
    let cases = [
        ("4111 1111 1111 1111", Finding::CardNumber),
        ("\"4532015112830366\"", Finding::CardNumber),
        ("4532-0151-1283-0366", Finding::CardNumber),
        ("123-45-6789", Finding::NationalId),
        ("sk_live_abcdefgh12345678", Finding::Secret),
        ("AKIAABCDEFGHIJKLMNOP", Finding::Secret),
        ("ghp_abcdefghijklmnopqrstuvwxyz0123456789", Finding::Secret),
        ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abc", Finding::Secret),
        ("-----BEGIN RSA PRIVATE KEY-----", Finding::Secret),
        ("bob@gmail.com", Finding::EmailDomain),
        ("bob@example.com.evil.net", Finding::EmailDomain),
    ];
    for (value, finding) in cases {
        assert_eq!(scan(value), Err(finding), "{value}");
    }
}

#[test]
fn safe_values_pass_the_scan() {
    for value in [
        "4242424242424242",
        "1-555-0100",
        "a@example.com",
        "b@example.org,c@EXAMPLE.COM",
        "2026-12-22",
        "1234567890123",
        "meet @ noon",
    ] {
        assert_eq!(scan(value), Ok(()), "{value}");
    }
}

// Task 5

fn table(headers: &[&str], rows: Vec<Vec<Cell>>) -> Table {
    Table {
        headers: headers.iter().map(|h| h.to_string()).collect(),
        rows,
    }
}

#[test]
fn json_keeps_field_order_and_types() {
    let t = table(
        &["b", "a", "c", "d"],
        vec![vec![
            Cell::Text("x\"y".into()),
            Cell::Number("-5".into()),
            Cell::Bool(true),
            Cell::Empty,
        ]],
    );
    let out = render(&t, Format::Json).text;
    assert!(out.find("\"b\"").unwrap() < out.find("\"a\"").unwrap());
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed, json!([{"b": "x\"y", "a": -5, "c": true, "d": ""}]));
}

#[test]
fn csv_is_quoted_and_runs_no_formula() {
    let values = [
        "=1+1",
        "+cmd",
        "-2+3",
        "@SUM(A1)",
        "\tx",
        "\rx",
        "a,b",
        "say \"hi\"",
    ];
    let t = table(
        &["=head"],
        values
            .iter()
            .map(|v| vec![Cell::Text(v.to_string())])
            .collect(),
    );
    let out = render(&t, Format::Csv).text;
    assert!(out.starts_with("'=head\r\n'=1+1\r\n'+cmd\r\n'-2+3\r\n'@SUM(A1)\r\n'\tx\r\n\"'\rx\"\r\n\"a,b\"\r\n\"say \"\"hi\"\"\""), "{out}");
}

#[test]
fn a_plain_number_gets_no_quote_prefix() {
    let t = table(
        &["n"],
        vec![
            vec![Cell::Number("-5".into())],
            vec![Cell::Text("+3.5".into())],
        ],
    );
    assert_eq!(render(&t, Format::Csv).text, "n\r\n-5\r\n+3.5\r\n");
}

#[test]
fn output_over_the_size_limit_drops_rows_and_says_so() {
    let t = table(
        &["a"],
        (0..200)
            .map(|_| vec![Cell::Text("x".repeat(1_000))])
            .collect(),
    );
    for format in [Format::Json, Format::Csv] {
        let out = render(&t, format);
        assert!(out.text.len() <= 100 * 1024 && out.rows < 200 && out.rows > 0);
    }
    assert!(serde_json::from_str::<Value>(&render(&t, Format::Json).text).is_ok());
}

// Task 6

#[test]
fn only_a_test_data_request_takes_the_data_path() {
    use app_lib::chat::Mode;
    use app_lib::testdata::request::is_request;
    for text in [
        "Generate test data for users with email",
        "test data for this requirement",
        "Give me test data as CSV",
    ] {
        assert!(is_request(Mode::Test, text), "{text}");
    }
    for text in [
        "Draft test cases using test data",
        "Draft an email about the test data",
        "Analyze this requirement about test data",
        "hello",
    ] {
        assert!(!is_request(Mode::Test, text), "{text}");
    }
    assert!(!is_request(Mode::Note, "test data"));
}

#[test]
fn the_note_uses_the_approved_parts_in_order() {
    use app_lib::testdata::request::check;
    let raw = spec_json(3, json!([{"name": "a", "type": "string"}]));
    let plain = check(&raw, "test data", false, 1).expect("data");
    assert_eq!(
        plain.note.unwrap(),
        "Synthetic data. Not real people or accounts. Assumed 10 rows. Assumed JSON."
    );
    let capped = check(&raw, "500 rows of test data as csv", false, 1).expect("data");
    assert_eq!(
        capped.note.unwrap(),
        "Synthetic data. Not real people or accounts. Limited to 200 rows."
    );
    assert!(capped.text.starts_with("a\r\n"));
}
