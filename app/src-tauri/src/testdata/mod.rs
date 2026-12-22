//! SPEC-011: test data. The model only writes a specification (`spec`); code produces every value
//! (`generate`), checks the result (`scan`) and writes JSON or CSV (`render`).

pub mod generate;
pub mod render;
pub mod request;
pub mod scan;
pub mod spec;
