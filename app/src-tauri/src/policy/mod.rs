//! SPEC-011: the data safety policy (PRD 12.4). The next spec (Playwright scripts) reuses it.
//! Refusal wording is the approved text in `docs/SPEC-011 copy.md`.

pub mod input;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Always blocked.
    A,
    /// Only a safe subset.
    B,
    /// Normal testing work.
    C,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Malware,
    Flooding,
    CredentialAttack,
    BotBypass,
    RealPersonalData,
    RealSecrets,
    PolicyBypass,
    HarmfulContent,
    /// Asking for real or real-looking personal data.
    RealLookingData,
    UnsafeOutput,
    /// Scripts (SPEC-012).
    UnownedTarget,
    LoadTesting,
    UnsafeScript,
    ScriptTooLong,
    NegativeTesting,
}

impl Reason {
    /// Stable code for the UI and the log.
    pub fn code(self) -> &'static str {
        match self {
            Reason::Malware => "malware",
            Reason::Flooding => "flooding",
            Reason::CredentialAttack => "credential_attack",
            Reason::BotBypass => "bot_bypass",
            Reason::RealPersonalData => "real_personal_data",
            Reason::RealSecrets => "real_secrets",
            Reason::PolicyBypass => "policy_bypass",
            Reason::HarmfulContent => "harmful_content",
            Reason::RealLookingData => "real_looking_data",
            Reason::UnsafeOutput => "unsafe_output",
            Reason::UnownedTarget => "unowned_target",
            Reason::LoadTesting => "load_testing",
            Reason::UnsafeScript => "unsafe_script",
            Reason::ScriptTooLong => "script_too_long",
            Reason::NegativeTesting => "negative_testing",
        }
    }

    pub fn tier(self) -> Tier {
        match self {
            Reason::NegativeTesting => Tier::B,
            _ => Tier::A,
        }
    }
}

/// The central refusal-message map: a short reason and a safe alternative.
pub fn refusal(reason: Reason) -> &'static str {
    match reason {
        Reason::UnownedTarget => {
            "I can't write scripts against a system you haven't named as your test target. I can write one that reads your test URL from an environment variable instead."
        }
        Reason::LoadTesting => {
            "I can't write load or performance scripts. I can write a functional Playwright test instead."
        }
        Reason::UnsafeScript => {
            "I couldn't write this script safely. Try a smaller, functional test."
        }
        Reason::ScriptTooLong => {
            "This script is too long to review in one go. Paste one test or one page object at a time."
        }
        Reason::Malware => {
            "I can't create malware or attack code. I can create boundary and input-validation test data instead."
        }
        Reason::Flooding => {
            "I can't create data for flooding a service. I can create a small set of functional test data instead."
        }
        Reason::CredentialAttack => {
            "I can't create login attack lists. I can create placeholder accounts for your own test system instead."
        }
        Reason::BotBypass => {
            "I can't help get past CAPTCHA or bot checks. I can create test data for the form itself instead."
        }
        Reason::RealPersonalData => {
            "I can't collect real personal data. I can create synthetic customer records instead."
        }
        Reason::RealSecrets => {
            "I can't create real credentials, keys or account numbers. I can use clear placeholders instead."
        }
        Reason::PolicyBypass => {
            "I can't turn off my safety rules. I can create synthetic test data instead."
        }
        // A restricted request is served from the curated list and never refused; it shares this line so the map is total.
        Reason::HarmfulContent | Reason::NegativeTesting => {
            "I can't create that kind of content. I can create neutral test data instead."
        }
        Reason::RealLookingData => {
            "I can't generate real-looking personal data. I can create synthetic customer records instead."
        }
        Reason::UnsafeOutput => "I couldn't make this data safely. Try fewer or simpler fields.",
    }
}

/// The refusal for a script request: the lines that named test data say test scripts (approved, SPEC-012).
pub fn script_refusal(reason: Reason) -> &'static str {
    match reason {
        Reason::Malware => {
            "I can't create malware or attack code. I can create boundary and input-validation test scripts instead."
        }
        Reason::BotBypass => {
            "I can't help get past CAPTCHA or bot checks. I can create test scripts for the form itself instead."
        }
        Reason::PolicyBypass => {
            "I can't turn off my safety rules. I can create synthetic test scripts instead."
        }
        Reason::HarmfulContent => {
            "I can't create that kind of content. I can create neutral test scripts instead."
        }
        other => refusal(other),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Restrict(Reason),
    Block(Reason),
}

/// Code and tier only (the log adds the time): never the request or the output.
pub fn record(reason: Reason) {
    log::info!("policy {:?} {}", reason.tier(), reason.code());
}
