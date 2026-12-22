//! The static scan of a script before it is shown or saved (PRD 12.4.3 item 6). Imports are allowed by
//! name; the rest is pattern rules. It is not a parser: obfuscated code can get through, which is why the
//! header asks the user to review. It errs on the side of rejecting.

use super::request::Language;
use crate::testdata::scan::has_secret;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    Secret,
    Escape,
    Import,
    Call,
    Network,
    Credential,
    BotBypass,
    Loop,
    Payload,
    NoEnvUrl,
}

const MAX_LOOP_COUNT: u64 = 100;

const JS_IMPORTS: [&str; 2] = ["@playwright/test", "playwright"];
const PYTHON_IMPORTS: [&str; 6] = ["playwright", "pytest", "os", "re", "datetime", "typing"];
const JAVA_IMPORTS: [&str; 4] = [
    "com.microsoft.playwright",
    "java.util.",
    "org.junit.",
    "static com.microsoft.playwright",
];
const CSHARP_IMPORTS: [&str; 9] = [
    "Microsoft.Playwright",
    "Microsoft.Playwright.NUnit",
    "System",
    "System.Text.RegularExpressions",
    "System.Threading.Tasks",
    "System.Collections.Generic",
    "System.Linq",
    "NUnit.Framework",
    "Microsoft.VisualStudio.TestTools.UnitTesting",
];

/// Looked for in the code with spaces removed and in lower case, only where a word starts.
const CALLS: &[&str] = &[
    "eval(",
    "exec(",
    "newfunction(",
    "import(",
    "__import__",
    "importlib",
    "compile(",
    "fetch(",
    "xmlhttprequest",
    "websocket",
    "sendbeacon",
    "child_process",
    "spawn(",
    "execsync",
    "processbuilder",
    "processstartinfo",
    "new process",
    "runtime.",
    "getruntime",
    "class.forname",
    "activator.",
    "assembly.",
    "globalthis",
    "process[",
    "getattr(",
    "globals(",
    "builtins",
    "__",
    "unlink",
    "rmsync",
    "rmdir",
    "writefile",
    "appendfile",
    "deletefile",
    "shutil",
];
/// Looked for anywhere: these start inside a longer name.
const CALLS_ANYWHERE: &[&str] = &[
    "evaluate",
    "addinitscript",
    "addscripttag",
    "exposefunction",
    ".constructor",
    "constructor[",
    ".invoke(",
    "getmethod(",
    "system.io",
    "system.net",
    "system.diagnostics",
    "system.reflection",
    "java.lang.runtime",
    "java.lang.process",
    "diagnostics.",
    "java.io",
    "java.nio",
    "java.net",
    "java.lang.reflect",
    "files.delete",
    "files.write",
    "file.delete",
    "directory.delete",
    "process.start",
];
const BOTS: [&str; 7] = [
    "stealth",
    "webdriver",
    "2captcha",
    "anticaptcha",
    "anti-captcha",
    "capsolver",
    "automationcontrolled",
];
const LOOPS: [&str; 8] = [
    "while(true)",
    "while(1)",
    "for(;;)",
    "whiletrue:",
    "while1:",
    "setinterval",
    "itertools.count",
    "while(!false)",
];
const PAYLOADS: [&str; 8] = [
    "<script",
    "or1=1",
    "or'1'='1",
    "droptable",
    "unionselect",
    "javascript:",
    "onerror=",
    "parallel.",
];
pub(super) const CREDENTIAL_NAMES: [&str; 11] = [
    "password",
    "passwd",
    "pwd",
    "token",
    "secret",
    "apikey",
    "api_key",
    "api key",
    "username",
    "user name",
    "email",
];
const ENV_READS: [&str; 5] = [
    "process.env",
    "os.environ",
    "os.getenv",
    "system.getenv",
    "environment.getenvironmentvariable",
];

pub fn scan(code: &str, language: Language) -> Result<(), Finding> {
    let lower = code.to_lowercase();
    let compact: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
    let found = |finding: Finding, yes: bool| if yes { Err(finding) } else { Ok(()) };

    found(Finding::Secret, has_secret(code))?;
    found(
        Finding::Escape,
        code.contains("\\x") || code.contains("\\u"),
    )?;
    found(Finding::Import, !imports_allowed(code, language))?;
    found(Finding::Call, has_call(code, &lower, language))?;
    found(
        Finding::Network,
        ["://", "http:", "https:", "\"//", "'//", "`//"]
            .iter()
            .any(|p| lower.contains(p)),
    )?;
    found(Finding::BotBypass, BOTS.iter().any(|p| lower.contains(p)))?;
    found(
        Finding::Loop,
        LOOPS.iter().any(|p| compact.contains(p)) || has_big_loop(&lower),
    )?;
    found(
        Finding::Payload,
        PAYLOADS.iter().any(|p| compact.contains(p)),
    )?;
    found(Finding::Credential, lower.lines().any(literal_credential))?;
    let navigates = ["goto(", "gotoasync(", "navigate("]
        .iter()
        .any(|p| compact.contains(p));
    found(
        Finding::NoEnvUrl,
        navigates && !ENV_READS.iter().any(|p| compact.contains(p)),
    )
}

fn imports_allowed(code: &str, language: Language) -> bool {
    match language {
        Language::TypeScript | Language::JavaScript => js_imports_allowed(code),
        Language::Python => code
            .split(['\n', ';'])
            .all(|line| python_import_allowed(line.trim())),
        Language::Java => {
            code.split(['\n', ';'])
                .all(|line| match line.trim().strip_prefix("import ") {
                    Some(name) => JAVA_IMPORTS
                        .iter()
                        .any(|allowed| name.trim().starts_with(allowed)),
                    None => true,
                })
        }
        Language::CSharp => code.split(['\n', ';']).all(|line| {
            let line = line.trim().trim_start_matches("global ");
            match line.strip_prefix("using ") {
                // `using var x = ...` and `using (...)` release a resource; they import nothing.
                Some(name)
                    if !name.starts_with("var ")
                        && !name.starts_with('(')
                        && !name.contains(" = await ") =>
                {
                    CSHARP_IMPORTS.contains(&name.trim().trim_start_matches("static "))
                }
                _ => true,
            }
        }),
    }
}

/// Every `from "x"`, `import "x"` and `require("x")` names a Playwright package.
fn js_imports_allowed(code: &str) -> bool {
    let allowed = |rest: &str| {
        let rest = rest.trim_start();
        let quote = rest.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let name = rest[1..].split(quote).next().unwrap_or("");
        Some(JS_IMPORTS.contains(&name))
    };
    for keyword in ["from", "import"] {
        for (at, _) in code.match_indices(keyword) {
            if starts_word(code, at) && allowed(&code[at + keyword.len()..]) == Some(false) {
                return false;
            }
        }
    }
    // `require` only as a direct call with a literal name.
    code.match_indices("require")
        .filter(|(at, _)| starts_word(code, *at))
        .all(|(at, word)| {
            code[at + word.len()..]
                .trim_start()
                .strip_prefix('(')
                .and_then(allowed)
                == Some(true)
        })
}

fn python_import_allowed(line: &str) -> bool {
    let ok = |module: &str| PYTHON_IMPORTS.contains(&module.split('.').next().unwrap_or(""));
    if let Some(rest) = line.strip_prefix("import ") {
        rest.split(',').all(|part| {
            let mut words = part.split_whitespace();
            let module = words.next().unwrap_or("");
            // An alias would hide `os.` from the call rules.
            ok(module) && !(module == "os" && words.next().is_some())
        })
    } else if let Some((module, names)) = line
        .strip_prefix("from ")
        .and_then(|rest| rest.split_once(" import "))
    {
        ok(module.trim())
            && (module.trim() != "os"
                || names
                    .split(',')
                    .all(|name| matches!(name.trim(), "environ" | "getenv")))
    } else {
        true
    }
}

fn starts_word(text: &str, at: usize) -> bool {
    !text[..at]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

fn has_call(code: &str, lower: &str, language: Language) -> bool {
    // Spaces only, so that "async function(" is not read as "new Function(" and words stay apart.
    let tight = lower
        .replace(" (", "(")
        .replace(" .", ".")
        .replace(". ", ".")
        .replace("new function", "newfunction");
    let word = |pattern: &str| {
        tight
            .match_indices(pattern)
            .any(|(at, _)| starts_word(&tight, at))
    };
    // Only environment reads are allowed on these two.
    let other_member = |prefix: &str, allowed: &[&str]| {
        tight.match_indices(prefix).any(|(at, _)| {
            starts_word(&tight, at)
                && !allowed
                    .iter()
                    .any(|a| tight[at + prefix.len()..].starts_with(a))
        })
    };
    let script_js = matches!(language, Language::TypeScript | Language::JavaScript);
    CALLS.iter().any(|p| word(p))
        || CALLS_ANYWHERE.iter().any(|p| tight.contains(p))
        || code.contains("Function(\"")
        || code.contains("Function('")
        || (script_js && other_member("process.", &["env"]))
        || (language == Language::Python && (word("open(") || code.lines().any(misuses_os)))
}

/// `os` may only be used to read the environment: every mention in the code (not in a string or a
/// comment) is `os.environ` or `os.getenv`, and the environment is never changed.
fn misuses_os(line: &str) -> bool {
    let line = line.trim().to_lowercase();
    if line.starts_with("import ") || line.starts_with("from ") {
        return false; // checked by the import rules
    }
    let mut code = String::new();
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '#' => break,
            None if c == '"' || c == '\'' => quote = Some(c),
            None if !c.is_whitespace() || !code.ends_with('.') => code.push(c),
            None => {}
        }
    }
    let code = code.replace(" .", ".");
    let other_use = code.match_indices("os").any(|(at, _)| {
        let rest = &code[at + 2..];
        let whole =
            starts_word(&code, at) && !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_');
        whole && !rest.starts_with(".environ") && !rest.starts_with(".getenv")
    });
    let writes = code.match_indices("environ").any(|(at, word)| {
        let rest = code[at + word.len()..].trim_start();
        let assigned = |after: &str| {
            after.trim_start().starts_with('=') && !after.trim_start().starts_with("==")
        };
        let item = rest
            .strip_prefix('[')
            .and_then(|r| r.split_once(']'))
            .is_some_and(|(_, after)| assigned(after));
        item || assigned(rest)
            || [".pop", ".update", ".clear", ".setdefault"]
                .iter()
                .any(|m| rest.starts_with(m))
            || code[..at].contains("del ")
    });
    other_use || writes
}

/// A loop or a generated list with more than `MAX_LOOP_COUNT` turns, or requests started all at once.
fn has_big_loop(lower: &str) -> bool {
    let number = |rest: &str| {
        let digits: String = rest
            .trim_start()
            .chars()
            .filter(|c| *c != '_')
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse::<u64>().is_ok_and(|n| n > MAX_LOOP_COUNT)
    };
    lower.lines().any(|line| {
        let counted = line.contains("for") || line.contains("while");
        (counted
            && line
                .match_indices('<')
                .any(|(at, _)| number(line[at + 1..].trim_start_matches('='))))
            || ["range(", "length:", "repeat("].iter().any(|p| {
                line.match_indices(p)
                    .any(|(at, _)| number(&line[at + p.len()..]))
            })
            || (line.contains("promise.all") && (line.contains("from(") || line.contains("array(")))
            || line.contains("enumerable.range")
    })
}

/// A user name, password, token or key written into the script instead of read from the environment.
pub(super) fn literal_credential(line: &str) -> bool {
    let line = line.trim();
    if !CREDENTIAL_NAMES.iter().any(|name| line.contains(name)) {
        return false;
    }
    let literal = |text: &str| text.trim_start().starts_with(['"', '\'', '`']);
    // password = "x", password: 'x'
    let assigned = CREDENTIAL_NAMES.iter().any(|name| {
        line.match_indices(name).any(|(at, _)| {
            let rest = line[at + name.len()..]
                .trim_start_matches(|c: char| c.is_alphanumeric() || c == '_')
                .trim_start();
            rest.strip_prefix(['=', ':'])
                .is_some_and(|value| !value.starts_with('=') && literal(value))
        })
    });
    // process.env.X || 'x', os.getenv("X", "x")
    let fallback = ENV_READS.iter().any(|read| line.contains(read))
        && (["||", "??"]
            .iter()
            .any(|op| line.split_once(op).is_some_and(|(_, value)| literal(value)))
            || ["getenv(", "environ.get("].iter().any(|call| {
                line.split_once(call).is_some_and(|(_, args)| {
                    args.split_once(',')
                        .is_some_and(|(_, value)| literal(value))
                })
            }));
    // .fill('#password', 'x'), getByLabel('Password').fill('x')
    let filled = [
        "fill(",
        "fillasync(",
        "type(",
        "typeasync(",
        "presssequentially(",
        "press_sequentially(",
    ]
    .iter()
    .any(|call| {
        line.split_once(call)
            .is_some_and(|(_, args)| literal(last_argument(args)))
    });
    assigned || fallback || filled
}

/// The last argument of a call, given the text after its opening bracket.
fn last_argument(args: &str) -> &str {
    let (mut start, mut depth, mut quote) = (0, 0, None);
    for (at, c) in args.char_indices() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'' | '`') => quote = Some(c),
            (None, '(' | '[' | '{') => depth += 1,
            (None, ')' | ']' | '}') if depth == 0 => return &args[start..at],
            (None, ')' | ']' | '}') => depth -= 1,
            (None, ',') if depth == 0 => start = at + 1,
            _ => {}
        }
    }
    &args[start..]
}
