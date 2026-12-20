//! Bounded JSON reader shared by the commands that consume JSON input.
//!
//! `verify` reads a claims ledger and `roles` reads the JSON indexes embedded in
//! the Lunar area maps; both go through this one parser so a document reads the
//! same way everywhere. The parser is strict (no trailing garbage, no comments,
//! no single quotes), bounded in nesting depth so a hostile document cannot
//! exhaust the stack, and decodes strings as UTF-8 rather than byte-per-char.

/// Deepest array/object nesting accepted; deeper input fails instead of recursing.
pub const MAX_JSON_DEPTH: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// The string (or number text) under `key`, when this value is an object.
    pub fn get_str(&self, key: &str) -> Option<String> {
        if let Json::Obj(entries) = self {
            for (k, v) in entries {
                if k == key {
                    match v {
                        Json::Str(s) => return Some(s.clone()),
                        Json::Number(n) => return Some(n.clone()),
                        Json::Bool(b) => return Some(b.to_string()),
                        _ => return None,
                    }
                }
            }
        }
        None
    }

    /// The array under `key` by reference, when this value is an object.
    pub fn get_array_ref(&self, key: &str) -> Option<&[Json]> {
        if let Json::Obj(entries) = self {
            for (k, v) in entries {
                if k == key {
                    if let Json::Array(arr) = v {
                        return Some(arr);
                    }
                }
            }
        }
        None
    }

    /// Every element of the array under `key`, when this value is an object.
    pub fn get_array(&self, key: &str) -> Vec<Json> {
        if let Json::Obj(entries) = self {
            for (k, v) in entries {
                if k == key {
                    if let Json::Array(arr) = v {
                        return arr.clone();
                    }
                }
            }
        }
        Vec::new()
    }

    /// The array's elements when this value is itself an array.
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            bytes: text.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn parse(&mut self) -> Result<Json, String> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(format!("trailing garbage at byte {}", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return Err("unexpected end of input".to_string());
        }
        match self.bytes[self.pos] {
            b'{' => self.nested(Self::parse_object),
            b'[' => self.nested(Self::parse_array),
            b'"' => self.parse_string().map(Json::Str),
            b't' | b'f' => self.parse_bool(),
            b'n' => self.parse_null(),
            c if c == b'-' || c.is_ascii_digit() => self.parse_number(),
            _ => Err(format!(
                "unexpected byte {} at {}",
                self.bytes[self.pos], self.pos
            )),
        }
    }

    fn nested(&mut self, parse: fn(&mut Self) -> Result<Json, String>) -> Result<Json, String> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(format!("nesting deeper than {MAX_JSON_DEPTH} at {}", self.pos));
        }
        self.depth += 1;
        let value = parse(self);
        self.depth -= 1;
        value
    }

    fn parse_object(&mut self) -> Result<Json, String> {
        self.expect(b'{')?;
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("expected , or }} at {}", self.pos)),
            }
        }
        Ok(Json::Obj(entries))
    }

    fn parse_array(&mut self) -> Result<Json, String> {
        self.expect(b'[')?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("expected , or ] at {}", self.pos)),
            }
        }
        Ok(Json::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        while self.pos < self.bytes.len() {
            let c = self.bytes[self.pos];
            self.pos += 1;
            if c == b'"' {
                return String::from_utf8(out).map_err(|_| "invalid UTF-8 in string".to_string());
            }
            if c == b'\\' {
                if self.pos >= self.bytes.len() {
                    return Err("unterminated escape".to_string());
                }
                let e = self.bytes[self.pos];
                self.pos += 1;
                match e {
                    b'"' => out.push(b'"'),
                    b'\\' => out.push(b'\\'),
                    b'/' => out.push(b'/'),
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'b' => out.push(0x08),
                    b'f' => out.push(0x0c),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err("short unicode escape".to_string());
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| "bad unicode escape".to_string())?;
                        let cp = u32::from_str_radix(hex, 16)
                            .map_err(|_| "bad unicode escape".to_string())?;
                        let ch = char::from_u32(cp).ok_or_else(|| "invalid code point".to_string())?;
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        self.pos += 4;
                    }
                    _ => return Err(format!("unknown escape \\{}", e as char)),
                }
            } else if c < 0x20 {
                return Err("control char in string".to_string());
            } else {
                // UTF-8 continuation bytes are copied verbatim and validated at the closing quote.
                out.push(c);
            }
        }
        Err("unterminated string".to_string())
    }

    fn parse_bool(&mut self) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(Json::Bool(true))
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(Json::Bool(false))
        } else {
            Err(format!("invalid literal at {}", self.pos))
        }
    }

    fn parse_null(&mut self) -> Result<Json, String> {
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            Ok(Json::Null)
        } else {
            Err(format!("invalid literal at {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        let text =
            std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| "bad number".to_string())?;
        if text.is_empty() || text == "-" {
            return Err(format!("bad number at {start}"));
        }
        Ok(Json::Number(text.to_string()))
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("expected {} at {}", b as char, self.pos))
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos] == b' '
                || self.bytes[self.pos] == b'\t'
                || self.bytes[self.pos] == b'\n'
                || self.bytes[self.pos] == b'\r')
        {
            self.pos += 1;
        }
    }
}

/// Parses one complete JSON document; anything after the value is an error.
pub fn parse_json(text: &str) -> Result<Json, String> {
    let mut parser = JsonParser::new(text);
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_objects_arrays_and_scalars() {
        let value = parse_json(r#"{"a":[1,2.5,-3e2],"b":{"c":true,"d":null,"e":"x"}}"#).unwrap();
        assert_eq!(value.get_str("b"), None); // b is an object, not a scalar
        let array = value.get_array("a");
        assert_eq!(array.len(), 3);
        assert_eq!(array[0], Json::Number("1".to_string()));
        assert_eq!(array[2], Json::Number("-3e2".to_string()));
    }

    #[test]
    fn decodes_multibyte_utf8_and_escapes() {
        let value = parse_json("\"caf\u{e9} \\u00e9 \\n\"").unwrap();
        assert_eq!(value.as_str(), Some("caf\u{e9} \u{e9} \n"));
    }

    #[test]
    fn rejects_trailing_garbage_and_deep_nesting() {
        assert!(parse_json("[] x").is_err());
        let deep = "[".repeat(MAX_JSON_DEPTH + 1) + &"]".repeat(MAX_JSON_DEPTH + 1);
        assert!(parse_json(&deep).is_err());
        let ok = "[".repeat(MAX_JSON_DEPTH) + &"]".repeat(MAX_JSON_DEPTH);
        assert!(parse_json(&ok).is_ok());
    }
}
