//! file: crates/infrastructure/src/masks.rs
//! importable: inside the crate
//!
//! description: Hides secret values in a settings file and puts them back before it is saved.

// NOTE: A hidden value is replaced by its place in the file, such as [hidden env.API_KEY]. The
// value itself is read again from the disk when the text is saved, so it never leaves this module.
//
// XXX: Values are recognized by the name of their setting or by the usual form of a key. A secret
// with an ordinary name and form stays visible, and so does one inside a comment.

use application::Failure;
use serde_json::Value;
use std::path::Path;

const NAMES: [&str; 9] = ["token", "key", "secret", "password", "passwd", "credential", "authorization", "bearer", "cookie"];
const FORMS: [&str; 9] = ["sk-", "ghp_", "gho_", "github_pat_", "glpat-", "xoxb-", "xoxp-", "AIza", "Bearer "];
// Everything in these groups is handed to another program, short secrets are likely here.
const GROUPS: [&str; 5] = ["env", "headers", "http_headers", "environment", "variables"];
const LONG: usize = 16;
const SHORT: usize = 4;

/// Reads a settings file by the form its name promises. Other files have no structure.
pub(crate) fn parse(path: &Path, text: &str) -> Result<Option<Value>, Failure> {
    // The detail of the library would repeat the line and with it a possible secret.
    let broken = |line: usize| Failure::safe("setup_unreadable", format!("line {line} is not valid"));
    match path.extension().and_then(|e| e.to_str()) {
        Some("json") if text.trim().is_empty() => Ok(Some(Value::Object(Default::default()))),
        Some("json") => serde_json::from_str(text).map(Some).map_err(|e| broken(e.line())),
        Some("toml") => {
            let line = |e: toml_edit::de::Error| e.span().map_or(1, |s| text[..s.start.min(text.len())].lines().count().max(1));
            toml_edit::de::from_str(text).map(Some).map_err(|e| broken(line(e)))
        }
        _ => Ok(None),
    }
}

/// Returns the text without its secrets.
pub(crate) fn hide(path: &Path, text: &str) -> Result<String, Failure> {
    let Some(tree) = parse(path, text)? else { return Ok(text.into()) };
    let mut hidden = text.to_owned();
    for (place, value) in secrets(&tree) {
        for form in forms(&value) {
            hidden = hidden.replace(&form, &format!("\"{}\"", mark(&place)));
        }
    }
    // A value written in an unusual way would be missed above. Such a file is not shown at all.
    let left = parse(path, &hidden)?.map(|tree| secrets(&tree)).unwrap_or_default();
    if left.is_empty() { Ok(hidden) } else { Err(Failure::safe("setup_not_hidden", "a secret value in this file cannot be hidden")) }
}

/// Returns the text with the secrets of the file on disk in their places.
pub(crate) fn reveal(path: &Path, text: &str, disk: &str) -> Result<String, Failure> {
    let known = parse(path, disk)?.map(|tree| secrets(&tree)).unwrap_or_default();
    let mut whole = text.to_owned();
    for (place, value) in known {
        whole = whole.replace(&format!("\"{}\"", mark(&place)), &serde_json::to_string(&value).unwrap_or_default());
    }
    if whole.contains("\"[hidden ") {
        return Err(Failure::safe("setup_secret_gone", "the text refers to a hidden value that the file no longer has"));
    }
    parse(path, &whole)?;
    Ok(whole)
}

fn mark(place: &str) -> String {
    format!("[hidden {place}]")
}

fn forms(value: &str) -> [String; 2] {
    [serde_json::to_string(value).unwrap_or_default(), format!("'{value}'")]
}

fn secrets(tree: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk(tree, &mut Vec::new(), &mut found);
    found
}

fn walk(value: &Value, place: &mut Vec<String>, found: &mut Vec<(String, String)>) {
    match value {
        Value::Object(fields) => {
            for (name, field) in fields {
                place.push(name.clone());
                walk(field, place, found);
                place.pop();
            }
        }
        Value::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                let before = at.checked_sub(1).and_then(|n| items[n].as_str()).unwrap_or_default();
                place.push(at.to_string());
                if let Some(text) = item
                    .as_str()
                    .filter(|text| !text.starts_with("[hidden ") && (is_option(text) || before.starts_with("--") && named(before) && !text.starts_with("--")))
                {
                    found.push((place.join("."), text.into()));
                } else {
                    walk(item, place, found);
                }
                place.pop();
            }
        }
        Value::String(text) if !text.starts_with("[hidden ") && is_secret(place, text) => found.push((place.join("."), text.clone())),
        _ => {}
    }
}

fn named(name: &str) -> bool {
    let name = name.to_lowercase();
    NAMES.iter().any(|n| name.contains(n))
}

// An option that carries its value, such as --api-key=1234.
fn is_option(text: &str) -> bool {
    text.starts_with("--") && text.split_once('=').is_some_and(|(name, value)| named(name) && value.len() >= SHORT)
}

fn is_secret(place: &[String], text: &str) -> bool {
    if FORMS.iter().any(|form| text.contains(form)) {
        return text.len() >= LONG;
    }
    if text.split(['?', '&']).skip(1).any(|part| part.split_once('=').is_some_and(|(name, value)| named(name) && value.len() >= SHORT)) {
        return true;
    }
    let Some((name, above)) = place.split_last() else { return false };
    if !named(name) {
        return false;
    }
    // Settings such as env_key only name a variable or point to a file.
    let points = text.contains(['/', ' ', '$']) || text.chars().all(|c| c.is_ascii_uppercase() || c == '_');
    let inside = above.last().is_some_and(|group| GROUPS.contains(&group.as_str()));
    if inside { text.len() >= SHORT && !text.starts_with('$') } else { text.len() >= LONG && !points }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_hidden_and_return_unchanged() {
        let json = r#"{ "env": {"API_KEY": "abcd\"12", "CHECK": "off"}, "a": "off", "args": ["--token", "qwerty", "--api-key=zz12", "--port", "80"], "url": "https://x.y/?token=1234" }"#;
        let toml = "# note\n[mcp_servers.a]\nenv_key = \"OPENAI_API_KEY_NAME\"\ncli_auth_credentials_store = \"file\"\nenv = { TOKEN = 'plain-1' }\nhttp_headers = { Authorization = \"Bearer 123456789012\" }\n";
        for (path, text, gone, kept) in [
            ("a.json", json, vec!["12\"", "qwerty", "zz12", "1234"], vec!["\"off\"", "\"80\"", "[hidden env.API_KEY]"]),
            ("a.toml", toml, vec!["plain-1", "123456789012"], vec!["OPENAI_API_KEY_NAME", "\"file\"", "# note"]),
        ] {
            let path = Path::new(path);
            let hidden = hide(path, text).unwrap();
            assert!(gone.iter().all(|g| !hidden.contains(g)) && kept.iter().all(|k| hidden.contains(k)), "{hidden}");
            let back = reveal(path, &hidden, text).unwrap();
            assert_eq!(parse(path, &back).unwrap(), parse(path, text).unwrap());
        }
    }

    #[test]
    fn a_broken_or_unknown_text_is_refused_without_repeating_it() {
        let failure = hide(Path::new("a.json"), "{\n\"key\": \"sk-abcdefghijklmnop\"\"").unwrap_err();
        assert_eq!((failure.code, failure.detail.as_str()), ("setup_unreadable", "line 2 is not valid"));
        assert_eq!(reveal(Path::new("a.json"), r#"{"a":"[hidden b]"}"#, "{}").unwrap_err().code, "setup_secret_gone");
        assert_eq!(reveal(Path::new("a.toml"), "a = ", "").unwrap_err().code, "setup_unreadable");
    }
}
