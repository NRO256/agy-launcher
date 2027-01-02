pub(crate) fn extract_json_string_field(json: &str, key: &str) -> Option<String> {
    let obj_start = json.find('{')?;
    let bytes = json.as_bytes();
    let mut pos = obj_start + 1;

    while pos < bytes.len() {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() || bytes[pos] == b'}' {
            break;
        }
        if bytes[pos] != b'"' {
            // 不正または予期しないトークン時は安全に抜ける
            break;
        }

        let (parsed_key, after_key) = decode_json_string_with_len(&json[pos + 1..])?;
        pos = pos + 1 + after_key;
        pos = skip_ws(bytes, pos);
        if pos >= bytes.len() || bytes[pos] != b':' {
            break;
        }
        pos += 1;
        pos = skip_ws(bytes, pos);
        if pos >= bytes.len() {
            break;
        }

        if parsed_key == key {
            if bytes[pos] == b'"' {
                let (val, _) = decode_json_string_with_len(&json[pos + 1..])?;
                return Some(val);
            }
            return None;
        }

        pos = skip_json_value(bytes, pos)?;
    }
    None
}

pub(crate) fn skip_ws(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

pub(crate) fn skip_ws_and_commas(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b',') {
        pos += 1;
    }
    pos
}

pub(crate) fn skip_json_string(bytes: &[u8], mut pos: usize) -> Option<usize> {
    if bytes.get(pos) != Some(&b'"') {
        return None;
    }
    pos += 1;
    while pos < bytes.len() {
        match bytes[pos] {
            b'"' => return Some(pos + 1),
            b'\\' => {
                pos += 1;
                if pos >= bytes.len() {
                    return None;
                }
                pos += 1;
            }
            _ => pos += 1,
        }
    }
    None
}

pub(crate) fn skip_json_value(bytes: &[u8], pos: usize) -> Option<usize> {
    let first = *bytes.get(pos)?;
    if first == b'"' {
        return skip_json_string(bytes, pos);
    }
    if first == b'{' || first == b'[' {
        let mut depth = 0usize;
        let mut i = pos;
        while i < bytes.len() {
            match bytes[i] {
                b'"' => {
                    i = skip_json_string(bytes, i)?;
                }
                b'{' | b'[' => {
                    depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    depth = depth.saturating_sub(1);
                    i += 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => i += 1,
            }
        }
        return None;
    }
    let mut i = pos;
    while i < bytes.len()
        && !matches!(bytes[i], b',' | b'}' | b']')
        && !bytes[i].is_ascii_whitespace()
    {
        i += 1;
    }
    if i == pos {
        return None;
    }
    Some(i)
}

fn parse_hex4(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    let mut code: u32 = 0;
    for _ in 0..4 {
        let digit = chars.next()?.to_digit(16)?;
        code = (code << 4) | digit;
    }
    Some(code)
}

pub(crate) fn decode_json_string_with_len(input: &str) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut iter = input.char_indices().peekable();
    while let Some((idx, c)) = iter.next() {
        match c {
            '"' => return Some((out, idx + 1)),
            '\\' => {
                let (_, esc) = iter.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' => {
                        let start_rest = idx + 2;
                        let mut hex_chars = input.get(start_rest..)?.chars();
                        let code = parse_hex4(&mut hex_chars)?;
                        // 4文字分のイテレータを進める
                        for _ in 0..4 {
                            iter.next();
                        }
                        if (0xD800..=0xDBFF).contains(&code) {
                            let after_hi = start_rest + 4;
                            if let Some(rest_after_u) =
                                input.get(after_hi..).and_then(|s| s.strip_prefix("\\u"))
                            {
                                let mut low_chars = rest_after_u.chars();
                                if let Some(low) = parse_hex4(&mut low_chars)
                                    && (0xDC00..=0xDFFF).contains(&low)
                                {
                                    for _ in 0..6 {
                                        iter.next();
                                    }
                                    let combined =
                                        0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00));
                                    if let Some(ch) = char::from_u32(combined) {
                                        out.push(ch);
                                    }
                                    continue;
                                }
                            }
                            out.push('\u{FFFD}');
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            out.push('\u{FFFD}');
                        } else if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    _ => return None,
                }
            }
            other => out.push(other),
        }
    }
    None
}

pub(crate) fn parse_json_string_at(json: &str, pos: usize) -> Option<(String, usize)> {
    let bytes = json.as_bytes();
    if bytes.get(pos) != Some(&b'"') {
        return None;
    }
    let (decoded, len) = decode_json_string_with_len(&json[pos + 1..])?;
    Some((decoded, pos + 1 + len))
}

pub(crate) fn parse_json_bool_at(bytes: &[u8], pos: usize) -> Option<(bool, usize)> {
    if bytes.get(pos..)?.starts_with(b"true") {
        let next = pos + 4;
        if next >= bytes.len()
            || matches!(bytes[next], b',' | b'}' | b']')
            || bytes[next].is_ascii_whitespace()
        {
            return Some((true, next));
        }
    } else if bytes.get(pos..)?.starts_with(b"false") {
        let next = pos + 5;
        if next >= bytes.len()
            || matches!(bytes[next], b',' | b'}' | b']')
            || bytes[next].is_ascii_whitespace()
        {
            return Some((false, next));
        }
    }
    None
}

pub(crate) fn parse_json_u32_at(bytes: &[u8], pos: usize) -> Option<(u32, usize)> {
    let mut i = pos;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == pos {
        return None;
    }
    let s = std::str::from_utf8(&bytes[pos..i]).ok()?;
    let val = s.parse::<u32>().ok()?;
    Some((val, i))
}

pub(crate) fn parse_json_string_array_at(json: &str, pos: usize) -> Option<(Vec<String>, usize)> {
    let bytes = json.as_bytes();
    if bytes.get(pos) != Some(&b'[') {
        return None;
    }
    let mut items = Vec::new();
    let mut i = pos + 1;
    while i < bytes.len() {
        i = skip_ws_and_commas(bytes, i);
        if i >= bytes.len() {
            return None;
        }
        if bytes[i] == b']' {
            return Some((items, i + 1));
        }
        if bytes[i] == b'"' {
            let (s, next) = parse_json_string_at(json, i)?;
            items.push(s);
            i = next;
        } else {
            i = skip_json_value(bytes, i)?;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_unicode_and_unknown_escapes() {
        assert_eq!(decode_json_string_with_len(r#"\u12""#), None);
        assert_eq!(decode_json_string_with_len(r#"\uZZZZ""#), None);
        assert_eq!(decode_json_string_with_len(r#"\uD83D\uZZZZ""#), None);
        assert_eq!(decode_json_string_with_len(r#"\x41""#), None);
        assert_eq!(decode_json_string_with_len(r#"\a""#), None);
    }

    #[test]
    fn preserves_surrogate_pair_and_lone_surrogate_handling() {
        let (emoji, _) = decode_json_string_with_len(r#"\uD83D\uDE00""#).expect("surrogate pair");
        assert_eq!(emoji, "😀");
        let (hi, _) = decode_json_string_with_len(r#"\uD800""#).expect("lone high");
        assert_eq!(hi, "\u{FFFD}");
        let (lo, _) = decode_json_string_with_len(r#"\uDC00""#).expect("lone low");
        assert_eq!(lo, "\u{FFFD}");
        let (ok, _) = decode_json_string_with_len(r#"a\"\\\/\b\f\n\r\t\u0041""#).expect("valid");
        assert_eq!(ok, "a\"\\/\u{0008}\u{000C}\n\r\tA");
    }
}
