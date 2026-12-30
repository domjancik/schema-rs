//! Mask common pasted credentials on outgoing copies only. This is not a
//! general secret detector. The sender still needs to review shared text.
use serde_json::Value;

pub(super) fn mask(value: &mut Value) {
    match value {
        Value::String(text) => mask_text(text),
        Value::Array(items) => items.iter_mut().for_each(mask),
        Value::Object(fields) => fields.values_mut().for_each(mask),
        _ => {}
    }
}

pub(crate) fn mask_text(text: &mut String) {
    let bytes = text.as_bytes();
    let mut output = String::new();
    let mut copied = 0;
    let mut i = 0;
    // Each candidate is an ASCII run. Copy untouched UTF-8 by slice so
    // adjacent punctuation and non-Latin characters round-trip exactly.
    while i < bytes.len() {
        let start = i;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'-'))
        {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let token = &text[start..i];
        let credential = token.len() >= 23 && token.starts_with("sk-");
        let link = token.len() >= 32
            && ["project=", "classic=", "edit=", "invite=", "token="]
                .iter()
                .any(|key| {
                    let Some(pos) = start.checked_sub(key.len()) else {
                        return false;
                    };
                    (pos == 0
                        || !(bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_'))
                        && bytes[pos..start].eq_ignore_ascii_case(key.as_bytes())
                });
        if credential || link {
            output.push_str(&text[copied..start]);
            output.push_str("[hidden]");
            copied = i;
        }
    }
    if copied != 0 {
        output.push_str(&text[copied..]);
        *text = output;
    }
}
