//! SPEC-012: Playwright scripts. Code recognises the request, scans what the model wrote and adds the
//! header. Nothing here runs, imports or compiles a script (FR-55).

pub mod check;
pub mod header;
pub mod redact;
pub mod request;
pub mod scan;
