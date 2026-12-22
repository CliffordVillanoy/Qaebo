//! The model's data specification: strict parsing, the limits, and the field-name override.
//! Names and enum values allow only letters, digits, space, `-` and `_`, so the model cannot put a
//! payload, an address or markup into the output.

use serde::Deserialize;

use crate::chat::artifacts::Invalid;

// Provisional v0 limits.
pub const MAX_ROWS: usize = 200;
pub const MAX_FIELDS: usize = 20;
pub const DEFAULT_ROWS: usize = 10;
const MAX_NAME_CHARS: usize = 40;
const MAX_VALUES: usize = 20;
/// Longer digit counts in a choice could pass for a phone or account number.
const MAX_VALUE_DIGITS: usize = 6;
const MAX_SPEC_BYTES: usize = 24 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldType {
    FullName,
    FirstName,
    LastName,
    Email,
    Phone,
    CardNumber,
    Id,
    Address,
    Integer,
    Decimal,
    Date,
    Boolean,
    Enum,
    Text,
    /// Passwords, tokens, keys and account numbers: only ever an obvious placeholder.
    Secret,
}

#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub kind: FieldType,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub values: Vec<String>,
}

#[derive(Debug)]
pub struct Spec {
    pub rows: usize,
    pub fields: Vec<Field>,
    pub edge_cases: bool,
    /// The request gave no row count, so the default is used and the note says so.
    pub rows_assumed: bool,
    pub rows_capped: bool,
    pub fields_capped: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpec {
    /// Asked of the model, but the count comes from the request (or the default), never from here.
    #[serde(rename = "rows")]
    _rows: u64,
    fields: Vec<RawField>,
    #[serde(default)]
    edge_cases: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawField {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    min: Option<i64>,
    max: Option<i64>,
    #[serde(default)]
    values: Vec<String>,
}

/// `request` is the user's text: the row count comes from it, else `DEFAULT_ROWS`.
pub fn parse(raw: &str, request: &str) -> Result<Spec, Invalid> {
    if raw.len() > MAX_SPEC_BYTES {
        return Err(Invalid);
    }
    let raw: RawSpec = serde_json::from_str(raw.trim()).map_err(|_| Invalid)?;
    if raw.fields.is_empty() {
        return Err(Invalid);
    }
    let requested = requested_rows(request).filter(|&rows| rows > 0);
    let rows = requested.unwrap_or(DEFAULT_ROWS as u64);
    let fields_capped = raw.fields.len() > MAX_FIELDS;

    let mut fields: Vec<Field> = Vec::new();
    for field in raw.fields.into_iter().take(MAX_FIELDS) {
        let name = plain(&field.name)?;
        if fields.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
            return Err(Invalid);
        }
        let declared = declared_type(&field.kind)?;
        let kind = type_from_name(&name).unwrap_or(declared);
        if field.values.len() > MAX_VALUES || (kind == FieldType::Enum && field.values.is_empty()) {
            return Err(Invalid);
        }
        let values: Vec<String> = field
            .values
            .iter()
            .map(|v| plain(v))
            .collect::<Result<_, _>>()?;
        let too_numeric =
            |v: &String| v.chars().filter(char::is_ascii_digit).count() > MAX_VALUE_DIGITS;
        if kind == FieldType::Enum && values.iter().any(too_numeric) {
            return Err(Invalid);
        }
        fields.push(Field {
            name,
            kind,
            min: field.min,
            max: field.max,
            values,
        });
    }

    Ok(Spec {
        rows: rows.min(MAX_ROWS as u64) as usize,
        rows_assumed: requested.is_none(),
        rows_capped: rows > MAX_ROWS as u64,
        fields,
        fields_capped,
        edge_cases: raw.edge_cases,
    })
}

/// "50 rows", "25 users", "999 records".
fn requested_rows(request: &str) -> Option<u64> {
    let lower = request.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(2).find_map(|pair| {
        let counted = [
            "row",
            "rows",
            "record",
            "records",
            "user",
            "users",
            "entry",
            "entries",
            "item",
            "items",
            "customer",
            "customers",
            "people",
            "accounts",
            "orders",
            "products",
            "employees",
            "transactions",
            "samples",
        ]
        .contains(&pair[1]);
        let digits = !pair[0].is_empty() && pair[0].bytes().all(|b| b.is_ascii_digit());
        (counted && digits).then(|| pair[0].parse().unwrap_or(u64::MAX))
    })
}

fn plain(text: &str) -> Result<String, Invalid> {
    let text = text.trim();
    let ok = !text.is_empty()
        && text.chars().count() <= MAX_NAME_CHARS
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    ok.then(|| text.to_string()).ok_or(Invalid)
}

fn declared_type(kind: &str) -> Result<FieldType, Invalid> {
    Ok(match kind {
        "full_name" => FieldType::FullName,
        "first_name" => FieldType::FirstName,
        "last_name" => FieldType::LastName,
        "email" => FieldType::Email,
        "phone" => FieldType::Phone,
        "card_number" => FieldType::CardNumber,
        "id" => FieldType::Id,
        "address" => FieldType::Address,
        "integer" => FieldType::Integer,
        "decimal" => FieldType::Decimal,
        "date" => FieldType::Date,
        "boolean" => FieldType::Boolean,
        "enum" => FieldType::Enum,
        "string" => FieldType::Text,
        _ => return Err(Invalid),
    })
}

/// Identity and financial fields use their generator whatever the model says.
fn type_from_name(name: &str) -> Option<FieldType> {
    // "cardNumber", "card_number" and "Card number" all become ["card", "number"].
    let mut spaced = String::new();
    let mut after_lower = false;
    for c in name.chars() {
        if after_lower && c.is_uppercase() {
            spaced.push(' ');
        }
        after_lower = c.is_lowercase();
        spaced.extend(c.to_lowercase());
    }
    let words: Vec<&str> = spaced
        .split([' ', '-', '_'])
        .filter(|w| !w.is_empty())
        .collect();
    let joined = words.concat();
    let has = |any: &[&str]| words.iter().any(|w| any.contains(w));
    let number = has(&["number", "num", "no"]);

    Some(if joined.contains("email") {
        FieldType::Email
    } else if has(&["phone", "telephone", "mobile", "msisdn"]) || joined.ends_with("phonenumber") {
        FieldType::Phone
    } else if has(&["holder"]) || joined == "cardholder" {
        FieldType::FullName
    } else if (has(&["card"]) && (number || words.len() == 1 || has(&["credit", "debit"])))
        || joined.ends_with("cardnumber")
        || joined == "creditcard"
    {
        FieldType::CardNumber
    } else if has(&["ssn", "passport"]) || (has(&["national"]) && has(&["id"])) {
        FieldType::Id
    } else if has(&["password", "passwd", "token", "secret", "iban", "apikey"])
        || (has(&["api"]) && has(&["key"]))
        || (has(&["account"]) && number)
        || joined == "accountnumber"
    {
        FieldType::Secret
    } else if has(&["address"]) && !has(&["ip", "mac"]) {
        FieldType::Address
    } else if joined == "firstname" || (has(&["first"]) && has(&["name"])) {
        FieldType::FirstName
    } else if has(&["surname"]) || joined == "lastname" || (has(&["last"]) && has(&["name"])) {
        FieldType::LastName
    } else if joined == "name"
        || joined == "fullname"
        || (has(&["name"]) && has(&["full", "customer", "contact", "user"]))
    {
        FieldType::FullName
    } else {
        return None;
    })
}
