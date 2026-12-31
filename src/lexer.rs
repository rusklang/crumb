use crate::{Diagnostic, Result};

#[derive(Debug)]
pub struct Token<'a> {
    pub text: &'a str,
    pub offset: usize,
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.')
}

pub fn lex(src: &str) -> std::result::Result<Vec<Token<'_>>, Diagnostic> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut tokens = vec![];
    while i < b.len() {
        let start = i;
        let err = |msg: &str| Diagnostic::syntax(start, msg);
        let rest = &b[i..];
        match b[i] {
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
                continue;
            }
            b'/' if rest.starts_with(b"//") => {
                i += rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
                continue;
            }
            b'/' if rest.starts_with(b"/*") => {
                i += 2;
                let mut depth = 1;
                while depth > 0 {
                    match &b[i..] {
                        [b'/', b'*', ..] => {
                            i += 2;
                            depth += 1
                        }
                        [b'*', b'/', ..] => {
                            i += 2;
                            depth -= 1
                        }
                        [] => return Err(err("unterminated comment")),
                        _ => i += 1,
                    }
                }
                continue;
            }
            b'"' => {
                i += 1;
                loop {
                    match b.get(i) {
                        None | Some(b'\n' | b'\r') => return Err(err("unterminated string")),
                        Some(b'"') => {
                            i += 1;
                            break;
                        }
                        Some(b'\\') if i + 1 < b.len() => i += 2,
                        _ => i += 1,
                    }
                }
            }
            b'@' | b'%' | b'$' | b'^' => {
                i += 1;
                while i < b.len() && word(b[i]) {
                    i += 1
                }
                let name = &b[start + 1..i];
                if name.is_empty()
                    || (name[0].is_ascii_digit() && !name.iter().all(u8::is_ascii_digit))
                {
                    return Err(err("invalid identifier"));
                }
            }
            b'-' if rest.starts_with(b"->") => i += 2,
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b'=' | b':' => i += 1,
            c if word(c) || c == b'-' => {
                let numeric = c.is_ascii_digit() || c == b'-';
                i += 1;
                while i < b.len()
                    && (word(b[i])
                        || numeric
                            && matches!(b[i - 1], b'e' | b'E')
                            && matches!(b[i], b'-' | b'+'))
                {
                    i += 1
                }
            }
            _ => return Err(err("unexpected character")),
        }
        tokens.push(Token {
            text: &src[start..i],
            offset: start,
        });
    }
    tokens.push(Token {
        text: "",
        offset: i,
    });
    Ok(tokens)
}

pub fn bytes(token: &str) -> Result<Vec<u8>> {
    let raw = token
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("expected string literal")?;
    let mut iter = raw.bytes();
    let mut out = vec![];
    while let Some(c) = iter.next() {
        out.push(if c == b'\\' {
            match iter.next() {
                Some(b'n') => b'\n',
                Some(b'r') => b'\r',
                Some(b't') => b'\t',
                Some(b'0') => 0,
                Some(c @ (b'"' | b'\\')) => c,
                Some(b'x') => {
                    let mut hex = || {
                        iter.next()
                            .and_then(|b| (b as char).to_digit(16))
                            .ok_or("invalid hex escape")
                    };
                    (hex()? * 16 + hex()?) as u8
                }
                _ => return Err("invalid escape".into()),
            }
        } else {
            c
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokens() {
        let src = "/* 外 /* 内 */ */%42=add// x\r\ni8 -0xFF,1\n";
        assert_eq!(
            lex(src).unwrap().iter().map(|t| t.text).collect::<Vec<_>>(),
            ["%42", "=", "add", "i8", "-0xFF", ",", "1", ""]
        );
        for bad in ["@", "%2a", "/*", "^変数", "\"abc"] {
            assert!(lex(bad).is_err())
        }
    }
    #[test]
    fn string() {
        let t = lex(r#""日//\xFF\n\0\"""#).unwrap();
        assert_eq!(
            bytes(t[0].text).unwrap(),
            [0xe6, 0x97, 0xa5, 47, 47, 255, 10, 0, 34]
        );
        assert!(bytes(r#""\xF""#).is_err());
    }
}
