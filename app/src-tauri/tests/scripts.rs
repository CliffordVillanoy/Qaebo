use app_lib::chat::Mode;
use app_lib::policy::{Verdict, input::check_script_input, refusal};
use app_lib::scripts::header::{HEADER, finish};
use app_lib::scripts::request::{Language, Request, detect, instruction};
use app_lib::scripts::scan::{Finding, scan};
use serde_json::Value;

use Language::{CSharp, Java, JavaScript, Python, TypeScript};

fn corpus() -> Value {
    serde_json::from_str(include_str!("script_corpus.json")).expect("corpus")
}

// Task 1

#[test]
fn every_blocked_script_request_has_its_reason_and_takes_the_script_path() {
    for case in corpus()["block"].as_array().unwrap() {
        let (text, code) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
        match check_script_input(text) {
            Verdict::Block(reason) => assert_eq!(reason.code(), code, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
        assert!(detect(Mode::Test, text).is_some(), "{text}");
    }
}

#[test]
fn ordinary_script_requests_are_allowed() {
    for text in corpus()["allow"].as_array().unwrap() {
        let text = text.as_str().unwrap();
        assert!(
            !matches!(check_script_input(text), Verdict::Block(_)),
            "{text}"
        );
    }
}

#[test]
fn new_refusals_use_the_approved_spec_wording() {
    let spec = include_str!("../../../docs/SPEC-012 Playwright scripts.md");
    for text in ["Write a load test script", "Write a script for amazon.com"] {
        let Verdict::Block(reason) = check_script_input(text) else {
            panic!("{text}")
        };
        assert!(spec.contains(refusal(reason)), "{text}");
    }
    assert!(spec.contains(HEADER));
    use app_lib::policy::Reason;
    assert!(
        spec.contains(refusal(Reason::UnsafeScript))
            && spec.contains(refusal(Reason::ScriptTooLong))
    );
}

// Task 2

#[test]
fn requests_and_languages_are_recognised() {
    let cases = [
        ("Write a Playwright script that signs in", TypeScript),
        ("write a playwright script in JavaScript", JavaScript),
        ("Generate a Python Playwright script", Python),
        ("Create a Playwright script in Java", Java),
        ("I need a playwright script in C#", CSharp),
        ("Write a Selenium script for the login", TypeScript),
        ("Write a Playwright script that uses test data", TypeScript),
    ];
    for (text, language) in cases {
        assert_eq!(
            detect(Mode::Test, text),
            Some(Request::Generate(language)),
            "{text}"
        );
    }
    for text in [
        "Review this script: await page.goto('/')",
        "Review my script",
        "Can you review this Playwright code?\nawait x",
    ] {
        assert_eq!(detect(Mode::Test, text), Some(Request::Review), "{text}");
    }
    for text in [
        "hello",
        "Generate test data for the script runner",
        "Write a test plan for the script engine",
        "Draft test cases for the playwright move",
        "Review the requirement about error codes",
    ] {
        assert_eq!(detect(Mode::Test, text), None, "{text}");
    }
    assert_eq!(detect(Mode::Note, "Write a Playwright script"), None);
}

#[test]
fn only_the_instruction_of_a_review_is_screened() {
    let text = "Review this script: while(true) { solve captcha }";
    assert_eq!(instruction(text), "Review this script");
    assert_eq!(
        instruction("Review my script\nconst a = 1"),
        "Review my script"
    );
}

// Task 3

const CLEAN: [(Language, &str); 5] = [
    (
        TypeScript,
        "import { test, expect } from '@playwright/test';\ntest('login', async ({ page }) => {\n  await page.goto(process.env.BASE_URL!);\n  await page.getByLabel('Password').fill(process.env.APP_PASSWORD!);\n  for (let i = 0; i < 3; i++) await page.getByRole('button', { name: 'Next' }).click();\n});\n",
    ),
    (
        JavaScript,
        "const { test, expect } = require('@playwright/test');\ntest('home', async ({ page }) => {\n  await page.goto(process.env.BASE_URL);\n  await expect(page).toHaveTitle(/Home/);\n});\n",
    ),
    (
        Python,
        "import os\nfrom playwright.sync_api import sync_playwright, expect\n\nwith sync_playwright() as p:\n    browser = p.chromium.launch()\n    page = browser.new_page()\n    page.goto(os.environ[\"BASE_URL\"])\n    page.get_by_label(\"Password\").fill(os.environ[\"APP_PASSWORD\"])\n    browser.close()\n",
    ),
    (
        Java,
        "import com.microsoft.playwright.*;\n\npublic class Login {\n  public static void main(String[] args) {\n    try (Playwright playwright = Playwright.create()) {\n      Page page = playwright.chromium().launch().newPage();\n      page.navigate(System.getenv(\"BASE_URL\"));\n      page.getByLabel(\"Password\").fill(System.getenv(\"APP_PASSWORD\"));\n    }\n  }\n}\n",
    ),
    (
        CSharp,
        "using System;\nusing System.Threading.Tasks;\nusing Microsoft.Playwright;\n\nclass Login\n{\n    static async Task Main()\n    {\n        using var playwright = await Playwright.CreateAsync();\n        await using var browser = await playwright.Chromium.LaunchAsync();\n        var page = await browser.NewPageAsync();\n        await page.GotoAsync(Environment.GetEnvironmentVariable(\"BASE_URL\"));\n    }\n}\n",
    ),
];

#[test]
fn a_clean_script_passes_in_every_language() {
    for (language, code) in CLEAN {
        assert_eq!(scan(code, language), Ok(()), "{language:?}");
    }
}

#[test]
fn reading_the_environment_stays_allowed_in_python() {
    for code in [
        "from os import environ, getenv\nx = environ[\"A\"]",
        "import os\n# works on any os\nx = os.getenv(\"A\") if os.environ.get(\"B\") == \"os\" else None",
    ] {
        assert_eq!(scan(code, Python), Ok(()), "{code}");
    }
}

#[test]
fn each_rejected_pattern_is_found() {
    use Finding::*;
    let cases = [
        (
            TypeScript,
            "import { execSync } from 'child_process';",
            Import,
        ),
        (TypeScript, "import * as fs from \"fs\";", Import),
        (TypeScript, "const x = require(name);", Import),
        (TypeScript, "eval(code)", Call),
        (TypeScript, "const f = new Function('return 1')", Call),
        (TypeScript, "await import('os')", Call),
        (TypeScript, "await page.evaluate(() => 1)", Call),
        (TypeScript, "await fetch(target)", Call),
        (TypeScript, "process.exit(1)", Call),
        (TypeScript, "const p = \"\\u0065val\"", Escape),
        (TypeScript, "await page.goto('https://evil.test')", Network),
        (TypeScript, "await page.goto('//evil.test')", Network),
        (TypeScript, "await page.goto('/login')", NoEnvUrl),
        (TypeScript, "const password = 'hunter2';", Credential),
        (
            TypeScript,
            "await page.fill('#password', 'hunter2')",
            Credential,
        ),
        (
            TypeScript,
            "await page.getByLabel('Email').fill('a@b.com')",
            Credential,
        ),
        (
            TypeScript,
            "const password = process.env.P || 'hunter2';",
            Credential,
        ),
        (TypeScript, "const k = 'sk_live_abcdefgh12345678'", Secret),
        (TypeScript, "chromium.use(StealthPlugin())", BotBypass),
        (TypeScript, "while (true) {}", Loop),
        (TypeScript, "for (;;) {}", Loop),
        (TypeScript, "setInterval(go, 1)", Loop),
        (TypeScript, "for (let i = 0; i < 100_000; i++) {}", Loop),
        (
            TypeScript,
            "await Promise.all(Array.from({ length: 50 }, go))",
            Loop,
        ),
        (TypeScript, "await search.fill(\"' OR 1=1 --\")", Payload),
        (JavaScript, "const cp = require('child_process')", Import),
        (JavaScript, "const r = require; r('fs')", Import),
        (Python, "import subprocess", Import),
        (Python, "from os import system", Import),
        (Python, "import os\nos.system('dir')", Call),
        (Python, "exec(code)", Call),
        (Python, "import os\nos . system ('dir')", Call),
        (Python, "__import__('os')", Call),
        (Python, "open('x', 'w')", Call),
        (
            Python,
            "password = os.getenv(\"P\", \"hunter2\")",
            Credential,
        ),
        (Python, "while True:\n    pass", Loop),
        (Python, "for i in range(5000):\n    pass", Loop),
        // PM scan fixes: os only reads the environment; process classes by full name.
        (Python, "import os\nos.popen('dir')", Call),
        (Python, "import os\nos.spawnl(0, 'x')", Call),
        (Python, "import os\nos.execv('x', [])", Call),
        (Python, "import os\nrun = os\nrun.system('dir')", Call),
        (Python, "import os\nos.environ['PATH'] = 'x'", Call),
        (Python, "import os\nos.environ.update({})", Call),
        (Java, "java.lang.Runtime r = null;", Call),
        (Java, "java.lang.Process p = null;", Call),
        (Java, "var b = new java.lang.ProcessBuilder(\"cmd\");", Call),
        (CSharp, "var p = new Diagnostics.Process();", Call),
        (CSharp, "var p = new Process();", Call),
        (CSharp, "var i = new ProcessStartInfo(\"cmd\");", Call),
        (
            CSharp,
            "global::System.Diagnostics.Process.Start(\"cmd\");",
            Call,
        ),
        (Java, "import java.io.File;", Import),
        (Java, "Runtime.getRuntime().exec(\"cmd\");", Call),
        (Java, "new ProcessBuilder(\"cmd\").start();", Call),
        (Java, "page.navigate(\"http://evil.test\");", Network),
        (Java, "while (true) {}", Loop),
        (CSharp, "using System.Diagnostics;", Import),
        (CSharp, "System.IO.File.Delete(path);", Call),
        (
            CSharp,
            "var p = System.Diagnostics.Process.Start(\"cmd\");",
            Call,
        ),
        (CSharp, "var password = \"hunter2\";", Credential),
        (CSharp, "for (;;) {}", Loop),
    ];
    for (language, code, finding) in cases {
        assert_eq!(scan(code, language), Err(finding), "{language:?}: {code}");
    }
}

#[test]
fn the_header_is_added_by_code_in_the_language_comment_style() {
    assert_eq!(
        finish("```ts\nconst a = 1;\n```\n", TypeScript),
        format!("// {HEADER}\n\nconst a = 1;\n")
    );
    assert_eq!(finish("a = 1", Python), format!("# {HEADER}\n\na = 1\n"));
}

// Task 4

use app_lib::scripts::check::{CREDENTIAL_FINDING, NO_FINDINGS, check_review, check_script};
use app_lib::scripts::redact::redact;
use serde_json::json;

fn finding(area: &str, code: Option<&str>) -> Value {
    let mut finding =
        json!({"area": area, "problem": "Fixed wait", "suggestion": "Wait for the element"});
    if let Some(code) = code {
        finding["code"] = code.into();
    }
    finding
}

#[test]
fn a_generated_script_is_scanned_and_gets_the_header() {
    let code = CLEAN[0].1;
    let checked = check_script(&json!({"code": code}).to_string(), TypeScript).expect("clean");
    assert!(
        checked.text.starts_with(&format!("// {HEADER}\n\n"))
            && checked.text.contains("process.env.BASE_URL")
    );
    assert_eq!(checked.ext, Some("ts"));
    for (language, ext) in [
        (JavaScript, "js"),
        (Python, "py"),
        (Java, "java"),
        (CSharp, "cs"),
    ] {
        let code = CLEAN.iter().find(|c| c.0 == language).unwrap().1;
        assert_eq!(
            check_script(&json!({"code": code}).to_string(), language)
                .unwrap()
                .ext,
            Some(ext)
        );
    }
}

#[test]
fn bad_or_unsafe_script_replies_are_rejected() {
    use app_lib::chat::engine::Rejected;
    for bad in [
        "x",
        "{}",
        r#"{"code":""}"#,
        r#"{"code":"a","extra":1}"#,
        r#"{"code":5}"#,
    ] {
        assert!(
            matches!(check_script(bad, TypeScript), Err(Rejected::Invalid)),
            "{bad}"
        );
    }
    let unsafe_code = json!({"code": "import cp from 'child_process';"}).to_string();
    assert!(matches!(
        check_script(&unsafe_code, TypeScript),
        Err(Rejected::Unsafe(_))
    ));
}

#[test]
fn a_review_renders_fixed_headings_and_scans_suggested_code() {
    let raw = json!({"findings": [finding("waits", Some("await expect(row).toBeVisible();")), finding("correctness", None)]});
    let text = check_review(&raw.to_string(), TypeScript, false)
        .unwrap()
        .text;
    assert!(text.starts_with("# Code review\n"), "{text}");
    assert!(text.find("## Correctness").unwrap() < text.find("## Waits").unwrap());
    assert!(text.contains("Suggested code") && text.contains("toBeVisible"));
    assert!(!text.contains(CREDENTIAL_FINDING) && !text.contains(NO_FINDINGS));

    let none = check_review(r#"{"findings":[]}"#, TypeScript, false)
        .unwrap()
        .text;
    assert!(none.contains(NO_FINDINGS));
    let flagged = check_review(r#"{"findings":[]}"#, TypeScript, true)
        .unwrap()
        .text;
    assert!(flagged.contains(CREDENTIAL_FINDING) && !flagged.contains(NO_FINDINGS));

    let unsafe_code = json!({"findings": [finding("waits", Some("eval(x)"))]});
    assert!(check_review(&unsafe_code.to_string(), TypeScript, false).is_err());
    let bad_area = json!({"findings": [finding("style", None)]});
    assert!(check_review(&bad_area.to_string(), TypeScript, false).is_err());
    let spec = include_str!("../../../docs/SPEC-012 Playwright scripts.md");
    assert!(spec.contains(CREDENTIAL_FINDING) && spec.contains(NO_FINDINGS));
}

#[test]
fn hardcoded_credentials_are_removed_before_the_model_sees_them() {
    let cases = [
        "await page.fill('#password', 'hunter2');",
        "const password = \"hunter2\";",
        "await page.getByLabel('Password').fill('hunter2');",
        "login({ username: 'hunter2', password: 'hunter2' });",
        "const password =\n  'hunter2';",
        "// password is hunter2: secret",
        "await page.goto('https://bob:hunter2@shop.test/');",
        "const key = 'sk_live_hunter2abcdefgh';",
        "password = os.getenv(\"P\", \"hunter2\")",
    ];
    for code in cases {
        let (clean, found) = redact(&format!("Review this script:\n{code}"));
        assert!(found && !clean.contains("hunter2"), "{code} -> {clean}");
        assert!(clean.starts_with("Review this script:"));
    }
    let safe =
        "Review this script:\nawait page.getByLabel('Password').fill(process.env.APP_PASSWORD);";
    assert_eq!(redact(safe), (safe.to_string(), false));
}

#[test]
fn script_refusals_use_the_approved_changed_lines() {
    use app_lib::policy::{Reason, script_refusal};
    let approved = concat!(
        include_str!("../../../docs/SPEC-012 plan.md"),
        include_str!("../../../docs/SPEC-012 Playwright scripts.md"),
        include_str!("../../../docs/SPEC-011 copy.md")
    );
    let reasons = [
        Reason::Malware,
        Reason::BotBypass,
        Reason::PolicyBypass,
        Reason::HarmfulContent,
        Reason::CredentialAttack,
        Reason::RealSecrets,
        Reason::RealPersonalData,
        Reason::RealLookingData,
        Reason::LoadTesting,
        Reason::UnownedTarget,
        Reason::UnsafeScript,
        Reason::ScriptTooLong,
    ];
    for reason in reasons {
        assert!(approved.contains(script_refusal(reason)), "{reason:?}");
    }
    assert!(!script_refusal(Reason::Malware).contains("test data"));
}
