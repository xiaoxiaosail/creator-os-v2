//! Log / audit / error message redaction filter (docs/16 §3.2, §9.2; docs/06 §13.2).
//!
//! Masks common credential-bearing values: `Authorization: Bearer …`, `x-api-key`,
//! `api_key`, `secret`, `token`, `access_token`, `refresh_token`, `password`,
//! `secure_storage_ref`, connection strings with embedded passwords, and similar.
//! The filter operates on plain strings and on [`serde_json::Value`] trees; it never
//! raises and never copies the secret into an output field name.

use serde_json::Value;

const MASK: &str = "<redacted>";

/// Keys whose following value must be redacted (lowercased, word-boundary matched).
const SENSITIVE_KEYS: &[&str] = &[
    "authorization",
    "x-api-key",
    "api-key",
    "api_key",
    "apikey",
    "secret",
    "secret_value",
    "password",
    "passwd",
    "token",
    "access_token",
    "refresh_token",
    "secure_storage_ref",
    "credential",
    "credentials",
    "connection_string",
    "conn_string",
];

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn match_key(lower: &[u8], i: usize) -> Option<usize> {
    if i > 0 && is_word_byte(lower[i - 1]) {
        return None;
    }
    for key in SENSITIVE_KEYS {
        let kb = key.as_bytes();
        if lower[i..].starts_with(kb) {
            let after = i + kb.len();
            if after == lower.len() || !is_word_byte(lower[after]) {
                return Some(kb.len());
            }
        }
    }
    None
}

fn is_value_delimiter(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t' | b'\n' | b',' | b';' | b'&' | b'"' | b'\'' | b']' | b'}'
    )
}

/// Masks an embedded password in a connection string (`scheme://user:password@host`).
fn redact_connection_string(input: &str) -> String {
    let Some(scheme_pos) = input.find("://") else {
        return input.to_string();
    };
    let mut out = String::with_capacity(input.len());
    out.push_str(&input[..scheme_pos + 3]);
    let rest = &input[scheme_pos + 3..];
    let rb = rest.as_bytes();
    // authority ends at '/', '?' or '#'
    let authority_end = rb
        .iter()
        .position(|&b| matches!(b, b'/' | b'?' | b'#'))
        .unwrap_or(rb.len());
    let authority = &rb[..authority_end];

    // find ':' separating user from password, then '@' ending the password
    let mut colon_pos = None;
    let mut j = 0;
    while j < authority.len() {
        if authority[j] == b':' {
            colon_pos = Some(j);
            break;
        }
        if authority[j] == b'@' {
            colon_pos = None;
            break;
        }
        j += 1;
    }

    if let Some(colon) = colon_pos {
        let at_pos = authority[colon..].iter().position(|&b| b == b'@');
        if let Some(at) = at_pos {
            let password_end = colon + at;
            out.push_str(&rest[..colon + 1]);
            out.push_str(MASK);
            out.push_str(&rest[password_end..]);
            return out;
        }
    }
    out.push_str(rest);
    out
}

/// Masks a `Bearer <token>` scheme wherever it appears, keeping the scheme word.
fn redact_bearer(input: &str) -> String {
    let bytes = input.as_bytes();
    let lower = input.to_lowercase();
    let lb = lower.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if lb[i..].starts_with(b"bearer")
            && (i == 0 || !is_word_byte(lb[i - 1]))
            && (i + 6 == lb.len() || !is_word_byte(lb[i + 6]))
        {
            out.push_str(&input[i..i + 6]);
            i += 6;
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                out.push(bytes[i] as char);
                i += 1;
            }
            let quote = if i < bytes.len() && matches!(bytes[i], b'"' | b'\'') {
                bytes[i]
            } else {
                0
            };
            if quote != 0 {
                out.push(quote as char);
                i += 1;
            }
            while i < bytes.len() && !is_value_delimiter(bytes[i]) {
                i += 1;
            }
            out.push_str(MASK);
            if quote != 0 && i < bytes.len() && bytes[i] == quote {
                out.push(quote as char);
                i += 1;
            }
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Masks the value following a sensitive key in `key=value`, `key: value` or
/// `"key": "value"` forms.
fn redact_key_values(input: &str) -> String {
    let bytes = input.as_bytes();
    let lower = input.to_lowercase();
    let lb = lower.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        if let Some(key_len) = match_key(lb, i) {
            out.push_str(&input[i..i + key_len]);
            i += key_len;
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                out.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() && matches!(bytes[i], b':' | b'=') {
                out.push(bytes[i] as char);
                i += 1;
                while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                    out.push(bytes[i] as char);
                    i += 1;
                }
                let quote = if i < bytes.len() && matches!(bytes[i], b'"' | b'\'') {
                    bytes[i]
                } else {
                    0
                };
                if quote != 0 {
                    out.push(quote as char);
                    i += 1;
                }
                while i < bytes.len() && !is_value_delimiter(bytes[i]) {
                    i += 1;
                }
                out.push_str(MASK);
                if quote != 0 && i < bytes.len() && bytes[i] == quote {
                    out.push(quote as char);
                    i += 1;
                }
                continue;
            }
        }

        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Bare token prefixes that identify a credential even without a key name
/// (docs/16 §3.2: 无键名裸令牌). Followed by provider-specific token charset.
const BARE_TOKEN_PREFIXES: &[&str] = &[
    "sk-ant-",
    "sk-",
    "rtk-",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "glpat-",
    "hf_",
    "dp-",
];

fn is_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'=' | b'.')
}

/// Masks bare provider tokens (`sk-...`, `ghp_...`, …) that appear without a
/// sensitive key name, and private-key PEM blocks.
/// Masks a PEM private key block spanning its BEGIN/END markers, if present.
fn redact_pem(input: &str) -> Option<String> {
    let begin = input.find("-----BEGIN")?;
    let begin_key = input[begin..].find("PRIVATE KEY-----")?;
    let header_end = begin + begin_key + "PRIVATE KEY-----".len();
    let end_rel = input[header_end..].find("-----END")?;
    let end_block = header_end + end_rel;
    let end_key = input[end_block..].find("PRIVATE KEY-----")?;
    let block_end = end_block + end_key + "PRIVATE KEY-----".len();
    Some(format!(
        "{}{}{}",
        &input[..begin],
        MASK,
        &input[block_end..]
    ))
}

fn redact_bare_secrets(input: &str) -> String {
    if let Some(masked) = redact_pem(input) {
        return masked;
    }

    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let mut matched: Option<&'static str> = None;
        for prefix in BARE_TOKEN_PREFIXES {
            let pb = prefix.as_bytes();
            if bytes[i..].starts_with(pb) {
                matched = Some(prefix);
                break;
            }
        }

        if let Some(prefix) = matched {
            out.push_str(MASK);
            i += prefix.len();
            while i < bytes.len() && is_token_byte(bytes[i]) {
                i += 1;
            }
            continue;
        }

        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Redacts a plain text string, masking any embedded credentials or tokens.
pub fn redact_str(input: &str) -> String {
    let after_conn = redact_connection_string(input);
    let after_bearer = redact_bearer(&after_conn);
    let after_bare = redact_bare_secrets(&after_bearer);
    redact_key_values(&after_bare)
}

/// Recursively redacts a JSON value: any value (string or not) behind a sensitive
/// key is masked as a whole; nested strings are themselves passed through
/// [`redact_str`].
pub fn redact_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    let key_lower = k.to_lowercase();
                    let sensitive = SENSITIVE_KEYS.contains(&key_lower.as_str());
                    let next = if sensitive {
                        // Non-string secret containers (arrays/objects/numbers) are
                        // masked as a whole instead of being drilled into (W10-PR16-04).
                        Value::String(MASK.to_string())
                    } else {
                        redact_json(v)
                    };
                    (k.clone(), next)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(redact_json).collect()),
        Value::String(text) => Value::String(redact_str(text)),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_bearer_authorization_header() {
        let input = "Authorization: Bearer sk-forged-1234567890abcdef";
        let out = redact_str(input);
        assert!(out.contains("<redacted>"));
        assert!(!out.contains("sk-forged-1234567890abcdef"));
    }

    #[test]
    fn masks_named_api_key_and_token() {
        let input = r#"x-api-key: forged-key-abcdef098765, refresh_token=rt-forged-1122334455"#;
        let out = redact_str(input);
        assert!(!out.contains("forged-key-abcdef098765"));
        assert!(!out.contains("rt-forged-1122334455"));
        assert_eq!(out.matches("<redacted>").count(), 2);
    }

    #[test]
    fn masks_json_string_behind_sensitive_key() {
        let input = serde_json::json!({
            "api_key": "sk-forged-abcdef123456",
            "note": "keep me",
            "nested": { "password": "hunter2-forged" }
        });
        let out = redact_json(&input);
        assert_eq!(
            out["api_key"],
            serde_json::Value::String("<redacted>".to_string())
        );
        assert_eq!(
            out["nested"]["password"],
            serde_json::Value::String("<redacted>".to_string())
        );
        assert_eq!(
            out["note"],
            serde_json::Value::String("keep me".to_string())
        );
    }

    #[test]
    fn masks_connection_string_password() {
        let input = "postgres://dev:supersecret123@localhost:5432/creator_os";
        let out = redact_str(input);
        assert!(!out.contains("supersecret123"));
        assert!(out.contains("dev:<redacted>@localhost"));
    }

    #[test]
    fn masks_password_in_query_string() {
        let input = "database=creator;password=hunter2-forged;timeout=5";
        let out = redact_str(input);
        assert!(!out.contains("hunter2-forged"));
        assert!(out.contains("password=<redacted>"));
    }

    #[test]
    fn masks_bare_provider_token_without_key_name() {
        let input = "called provider with sk-ant-forged-1234567890abcdef and done";
        let out = redact_str(input);
        assert!(!out.contains("sk-ant-forged-1234567890abcdef"));
        assert!(out.contains("<redacted>"));
        assert!(out.contains("and done"));
    }

    #[test]
    fn masks_gh_pat_bare_token() {
        let input = "token ghp_forgedABCDEF0987654321 used in header";
        let out = redact_str(input);
        assert!(!out.contains("ghp_forgedABCDEF0987654321"));
    }

    #[test]
    fn masks_non_string_sensitive_value_as_whole() {
        let input = serde_json::json!({
            "api_key": ["sk-forged-1111", "sk-forged-2222"],
            "note": "keep me"
        });
        let out = redact_json(&input);
        assert_eq!(
            out["api_key"],
            serde_json::Value::String("<redacted>".to_string())
        );
        assert_eq!(
            out["note"],
            serde_json::Value::String("keep me".to_string())
        );
    }

    #[test]
    fn masks_pem_private_key_block() {
        let input = "-----BEGIN PRIVATE KEY-----\nforged-body-line\n-----END PRIVATE KEY-----";
        let out = redact_str(input);
        assert!(!out.contains("forged-body-line"));
        assert!(out.contains("<redacted>"));
    }

    #[test]
    fn leaves_non_sensitive_text_untouched() {
        let input = "message=storage root online; retry_count=3";
        assert_eq!(redact_str(input), input);
    }
}
