//! Zero-dependency local PII and credential scanner/redactor for outbound review.

/// Scans `input` for common secrets and PII (emails, JWTs, API keys, SSNs,
/// formatted phone numbers) and returns `(redacted_text, finding_count)`.
pub fn scan_and_redact(input: &str) -> (String, usize) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut count = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if let Some((len, tag)) = match_token_at(input, i) {
            out.push_str(tag);
            count += 1;
            i += len;
            continue;
        }
        // Advance by one full UTF-8 char.
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, count)
}

pub fn redact_pii(input: &str) -> String {
    scan_and_redact(input).0
}

pub fn count_pii(input: &str) -> usize {
    scan_and_redact(input).1
}

fn is_boundary_before(bytes: &[u8], pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    let prev = bytes[pos - 1];
    !(prev.is_ascii_alphanumeric() || prev == b'_' || prev == b'-' || prev == b'.')
}

fn is_boundary_after(bytes: &[u8], pos: usize) -> bool {
    if pos >= bytes.len() {
        return true;
    }
    let next = bytes[pos];
    !(next.is_ascii_alphanumeric() || next == b'_' || next == b'-')
}

fn is_b64url(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn match_token_at(input: &str, i: usize) -> Option<(usize, &'static str)> {
    let bytes = input.as_bytes();
    let rest = &input[i..];

    // 1. JWT (three base64url segments starting with eyJ)
    if rest.starts_with("eyJ") && is_boundary_before(bytes, i) {
        if let Some(len) = match_jwt(&bytes[i..]) {
            return Some((len, "[REDACTED_JWT]"));
        }
    }

    // 2. Common API key prefixes
    if is_boundary_before(bytes, i) {
        if let Some(len) = match_api_key(rest) {
            return Some((len, "[REDACTED_API_KEY]"));
        }
    }

    // 3. Email address
    if is_boundary_before(bytes, i) && is_email_local(bytes[i]) {
        if let Some(len) = match_email(&bytes[i..]) {
            return Some((len, "[REDACTED_EMAIL]"));
        }
    }

    // 4. US SSN (###-##-####)
    if is_boundary_before(bytes, i) && bytes[i].is_ascii_digit() {
        if let Some(len) = match_ssn(&bytes[i..]) {
            if is_boundary_after(bytes, i + len) {
                return Some((len, "[REDACTED_SSN]"));
            }
        }
    }

    // 5. Formatted phone number
    if is_boundary_before(bytes, i)
        && (bytes[i] == b'+' || bytes[i] == b'(' || bytes[i].is_ascii_digit())
    {
        if let Some(len) = match_phone(&bytes[i..]) {
            if is_boundary_after(bytes, i + len) {
                return Some((len, "[REDACTED_PHONE]"));
            }
        }
    }

    None
}

fn match_jwt(bytes: &[u8]) -> Option<usize> {
    let mut pos = 0;
    let mut dots = 0;
    let mut seg_len = 0;
    while pos < bytes.len() {
        let b = bytes[pos];
        if b == b'.' {
            if dots == 2 {
                // Trailing sentence punctuation after the 3rd JWT segment.
                break;
            }
            if seg_len < 6 {
                return None;
            }
            dots += 1;
            seg_len = 0;
            pos += 1;
        } else if is_b64url(b) {
            seg_len += 1;
            pos += 1;
        } else {
            break;
        }
    }
    if dots == 2 && seg_len >= 10 && pos >= 36 {
        Some(pos)
    } else {
        None
    }
}

fn match_api_key(rest: &str) -> Option<usize> {
    const PREFIXES: &[(&str, usize)] = &[
        ("sk-ant-", 24),
        ("sk-proj-", 24),
        ("sk-", 20),
        ("AIza", 35),
        ("ghp_", 30),
        ("gho_", 30),
        ("github_pat_", 30),
        ("xoxb-", 24),
        ("xoxp-", 24),
        ("AKIA", 20),
    ];
    for &(prefix, min_len) in PREFIXES {
        if rest.starts_with(prefix) {
            let len = rest
                .bytes()
                .take_while(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                .count();
            if len >= min_len {
                return Some(len);
            }
        }
    }
    None
}

fn is_email_local(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn match_email(bytes: &[u8]) -> Option<usize> {
    let mut pos = 0;
    while pos < bytes.len() && is_email_local(bytes[pos]) && pos < 64 {
        pos += 1;
    }
    if pos == 0 || pos >= bytes.len() || bytes[pos] != b'@' {
        return None;
    }
    let at = pos;
    pos += 1;
    let domain_start = pos;
    let mut last_dot = None;
    while pos < bytes.len()
        && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'-' || bytes[pos] == b'.')
    {
        if bytes[pos] == b'.' {
            if pos == domain_start || bytes[pos - 1] == b'.' {
                break;
            }
            last_dot = Some(pos);
        }
        pos += 1;
    }
    // Strip trailing dot if sentence punctuation.
    while pos > domain_start && bytes[pos - 1] == b'.' {
        pos -= 1;
    }
    let dot = if last_dot.is_some_and(|dot| dot >= pos) {
        bytes[domain_start..pos]
            .iter()
            .rposition(|&b| b == b'.')
            .map(|dot| dot + domain_start)?
    } else {
        last_dot?
    };
    if dot <= domain_start || dot + 2 >= pos {
        return None;
    }
    let tld = &bytes[dot + 1..pos];
    if tld.len() < 2 || tld.len() > 24 || !tld.iter().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    // Reject local parts that start or end with a dot.
    if bytes[0] == b'.' || bytes[at - 1] == b'.' {
        return None;
    }
    Some(pos)
}

fn match_ssn(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 11 {
        return None;
    }
    let d = |idx: usize| bytes[idx].is_ascii_digit();
    if d(0)
        && d(1)
        && d(2)
        && bytes[3] == b'-'
        && d(4)
        && d(5)
        && bytes[6] == b'-'
        && d(7)
        && d(8)
        && d(9)
        && d(10)
    {
        Some(11)
    } else {
        None
    }
}

fn match_phone(bytes: &[u8]) -> Option<usize> {
    // Match formatted phone numbers like (555) 123-4567, 555-123-4567, +1-800-555-0199
    let mut pos = 0;
    let mut digits = 0usize;
    let mut separators = 0usize;
    let mut dots = 0usize;
    let mut has_plus = false;
    let mut paren_open = false;

    if bytes[0] == b'+' {
        has_plus = true;
        pos += 1;
    }
    while pos < bytes.len() && pos < 20 {
        let b = bytes[pos];
        if b.is_ascii_digit() {
            digits += 1;
            pos += 1;
        } else if matches!(b, b'-' | b' ' | b'.') {
            if pos == 0 || matches!(bytes[pos - 1], b'-' | b' ' | b'.' | b'+') {
                break;
            }
            if b == b'.' {
                dots += 1;
            }
            separators += 1;
            pos += 1;
        } else if b == b'(' && !paren_open && digits <= 3 {
            paren_open = true;
            separators += 1;
            pos += 1;
        } else if b == b')' && paren_open {
            paren_open = false;
            separators += 1;
            pos += 1;
        } else {
            break;
        }
    }
    while pos > 0 && matches!(bytes[pos - 1], b'-' | b' ' | b'.') {
        if bytes[pos - 1] == b'.' {
            dots = dots.saturating_sub(1);
        }
        pos -= 1;
        separators = separators.saturating_sub(1);
    }
    if paren_open || dots >= 3 {
        // Reject 4-part dotted version strings / IPv4 addresses (e.g. 159.0.8154.60).
        return None;
    }
    // Require at least 10 digits and at least 2 separators (or leading '+' with 10-15 digits)
    // to avoid matching plain numbers or ISO dates (YYYY-MM-DD has only 8 digits).
    if (10..=15).contains(&digits) && (separators >= 2 || (has_plus && separators >= 1)) {
        Some(pos)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_emails_before_sentence_punctuation() {
        for punctuation in [".", ",", "!", "?", ")", "..."] {
            let input = format!("Contact alice@example.com{punctuation}");
            let (redacted, count) = scan_and_redact(&input);
            assert_eq!(count, 1, "{input}");
            assert_eq!(redacted, format!("Contact [REDACTED_EMAIL]{punctuation}"));
        }
    }

    #[test]
    fn redacts_email_jwt_api_keys_ssn_and_phone() {
        let sample = "Contact alice@example.com or +1-800-555-0199. Key sk-1234567890abcdefghij and SSN 123-45-6789. Token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcDEF1234567890.";
        let (redacted, count) = scan_and_redact(sample);
        assert_eq!(count, 5);
        assert!(redacted.contains("[REDACTED_EMAIL]"));
        assert!(redacted.contains("[REDACTED_PHONE]"));
        assert!(redacted.contains("[REDACTED_API_KEY]"));
        assert!(redacted.contains("[REDACTED_SSN]"));
        assert!(redacted.contains("[REDACTED_JWT]"));
        assert!(!redacted.contains("alice@example.com"));
        assert!(!redacted.contains("sk-1234567890"));
    }

    #[test]
    fn ignores_normal_dates_and_plain_text() {
        let sample = "Published on 2026-12-17. Price is $1299.99 with version 159.0.8154.60.";
        let (redacted, count) = scan_and_redact(sample);
        assert_eq!(count, 0);
        assert_eq!(redacted, sample);
    }
}
