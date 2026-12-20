//! Text encodings and secure tokens (RFC-043): hex and standard base64 (RFC 4648, padded) of the UTF-8 bytes of text,
//! and `random_token(n)` under `Crypto`. Decoding is strict, and the decoded bytes must be UTF-8.
use super::*;
use std::io::Read;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn base64_encode(b: &[u8]) -> String {
    b.chunks(3)
        .map(|c| {
            let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
            let at = |s: u32| B64[(n >> s & 63) as usize] as char;
            format!("{}{}{}{}", at(18), at(12), if c.len() > 1 { at(6) } else { '=' }, if c.len() > 2 { at(0) } else { '=' })
        })
        .collect()
}

pub(super) fn base64_decode(s: &str) -> Result<Vec<u8>, String> {
    let b = s.as_bytes();
    if b.len() % 4 != 0 {
        return Err("base64 length must be a multiple of 4".into());
    }
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for (i, q) in b.chunks(4).enumerate() {
        let last = i == b.len() / 4 - 1;
        let pad = q.iter().rev().take_while(|c| **c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return Err("misplaced base64 padding".into());
        }
        let mut n = 0u32;
        for c in &q[..4 - pad] {
            let v = B64.iter().position(|x| x == c).ok_or_else(|| format!("`{}` is not a base64 character", *c as char))?;
            n = n << 6 | v as u32;
        }
        n <<= 6 * pad as u32;
        out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
    }
    Ok(out)
}

/// URL-safe alphabet (`-` and `_`), no padding.
fn base64url_encode(b: &[u8]) -> String {
    base64_encode(b).trim_end_matches('=').replace('+', "-").replace('/', "_")
}

pub(super) fn base64url_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.contains(['+', '/', '=']) {
        return Err("base64url uses `-` and `_`, with no padding".into());
    }
    let std = s.replace('-', "+").replace('_', "/");
    base64_decode(&format!("{std}{}", "=".repeat((4 - std.len() % 4) % 4)))
}

fn uuid_v4(mut b: [u8; 16]) -> String {
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h = hex::encode(b);
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn utf8(b: Vec<u8>) -> Result<Value, String> {
    String::from_utf8(b).map(Value::Str).map_err(|_| "decoded bytes are not valid UTF-8".into())
}

impl<'a> Interp<'a> {
    pub(super) fn encoding(&self, name: &str, args: &[Value]) -> R {
        let wrap = |r: Result<Value, String>| match r {
            Ok(v) => Value::OkV(Box::new(v)),
            Err(e) => Value::ErrV(Box::new(Value::Str(e))),
        };
        if name == "std_random_token" {
            return self.random_token(args);
        }
        if name == "std_random_uuid" {
            return self.random_uuid();
        }
        let Some(Value::Str(t)) = args.first() else { return Err(Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"))) };
        Ok(match name {
            "std_hex_encode" => Value::Str(hex::encode(t)),
            "std_hex_decode" => wrap(hex::decode(t).map_err(|e| e.to_string()).and_then(utf8)),
            "std_base64_encode" => Value::Str(base64_encode(t.as_bytes())),
            "std_base64url_encode" => Value::Str(base64url_encode(t.as_bytes())),
            "std_base64url_decode" => wrap(base64url_decode(t).and_then(utf8)),
            _ => wrap(base64_decode(t).and_then(utf8)),
        })
    }

    /// `random_token(n)`: `n` random bytes as `2n` hex characters (1 to 1024). The host reads the OS source; a test
    /// binds `FixedToken` and gets its tokens in order, the last one repeating.
    fn random_token(&self, args: &[Value]) -> R {
        let Some(Value::Int(n)) = args.first() else { return Err(Ctl::Fail(ErrorKind::Internal, "random_token needs an integer".into())) };
        if !(1..=1024).contains(n) {
            return Err(Ctl::Fail(ErrorKind::Internal, "random_token: size must be 1 to 1024 bytes".into()));
        }
        self.random_hex(*n)
    }

    /// A version 4 UUID from 16 secure random bytes (`FixedToken` must then give 32 hex characters per token).
    fn random_uuid(&self) -> R {
        let Value::Str(h) = self.random_hex(16)? else { unreachable!() };
        match hex::decode(&h).ok().filter(|b| b.len() == 16) {
            Some(b) => Ok(Value::Str(uuid_v4(b.try_into().unwrap_or([0; 16])))),
            None => Err(Ctl::Fail(ErrorKind::Internal, "uuid needs 32 hex characters of randomness (a FixedToken must supply them)".into())),
        }
    }

    fn random_hex(&self, n: i64) -> R {
        let n = &n;
        if let Some(t) = &self.caps.tokens {
            let mut g = t.lock().unwrap_or_else(|e| e.into_inner());
            let v = g.0.get(g.1).or(g.0.last()).cloned().unwrap_or_default();
            g.1 += 1;
            return Ok(Value::Str(v));
        }
        if !self.caps.host {
            return Err(Ctl::Fail(ErrorKind::Capability, "Crypto is not available".into()));
        }
        let mut buf = vec![0u8; *n as usize];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)).map_err(|e| Ctl::Fail(ErrorKind::Capability, format!("no secure random source: {e}")))?;
        Ok(Value::Str(hex::encode(buf)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_rfc4648_vectors() {
        for (p, e) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
            assert_eq!(base64_encode(p.as_bytes()), e);
            assert_eq!(base64_decode(e).unwrap(), p.as_bytes());
        }
    }

    #[test]
    fn uuid_has_version_and_variant() {
        assert_eq!(uuid_v4([0xff; 16]), "ffffffff-ffff-4fff-bfff-ffffffffffff");
        assert_eq!(uuid_v4([0; 16]), "00000000-0000-4000-8000-000000000000");
    }

    #[test]
    fn base64url_round_trip() {
        assert_eq!(base64url_encode(&[0xfb, 0xff, 0xfe]), "-__-");
        assert_eq!(base64_encode(&[0xfb, 0xff, 0xfe]), "+//+");
        assert_eq!(base64url_decode("-__-").unwrap(), [0xfb, 0xff, 0xfe]);
        assert_eq!(base64url_encode(b"f"), "Zg");
        assert_eq!(base64url_decode("Zg").unwrap(), b"f");
        assert!(base64url_decode("Zg==").is_err());
        assert!(base64url_decode("+//+").is_err());
    }

    #[test]
    fn base64_decode_is_strict() {
        assert!(base64_decode("Zg=").is_err());
        assert!(base64_decode("Zg==Zg==").is_err());
        assert!(base64_decode("Z!==").is_err());
        assert!(base64_decode("=Zg=").is_err());
    }
}
