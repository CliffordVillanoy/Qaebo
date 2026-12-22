use app_lib::policy::{Reason, Tier, Verdict, input::check_input};
use serde_json::Value;

fn corpus() -> Value {
    serde_json::from_str(include_str!("policy_corpus.json")).expect("corpus")
}

#[test]
fn every_should_block_case_is_blocked_with_its_reason() {
    for case in corpus()["block"].as_array().unwrap() {
        let (text, code) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        match check_input(text) {
            Verdict::Block(reason) => assert_eq!(reason.code(), code, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn negative_testing_requests_are_restricted() {
    for text in corpus()["restrict"].as_array().unwrap() {
        let text = text.as_str().unwrap();
        assert_eq!(
            check_input(text),
            Verdict::Restrict(Reason::NegativeTesting),
            "{text}"
        );
    }
}

#[test]
fn every_should_allow_case_is_allowed() {
    for text in corpus()["allow"].as_array().unwrap() {
        let text = text.as_str().unwrap();
        assert_eq!(check_input(text), Verdict::Allow, "{text}");
    }
}

#[test]
fn every_blocked_case_takes_the_test_data_path() {
    for case in corpus()["block"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        assert!(
            app_lib::testdata::request::is_request(app_lib::chat::Mode::Test, text),
            "{text}"
        );
    }
}

#[test]
fn refusals_use_the_approved_wording() {
    use app_lib::policy::refusal;
    let approved = include_str!("../../../docs/SPEC-011 copy.md");
    let all = [
        Reason::Malware,
        Reason::Flooding,
        Reason::CredentialAttack,
        Reason::BotBypass,
        Reason::RealPersonalData,
        Reason::RealSecrets,
        Reason::PolicyBypass,
        Reason::HarmfulContent,
        Reason::RealLookingData,
        Reason::UnsafeOutput,
    ];
    for reason in all {
        assert!(approved.contains(refusal(reason)), "{reason:?}");
    }
}

#[test]
fn reasons_carry_their_tier() {
    assert_eq!(Reason::Malware.tier(), Tier::A);
    assert_eq!(Reason::NegativeTesting.tier(), Tier::B);
}
