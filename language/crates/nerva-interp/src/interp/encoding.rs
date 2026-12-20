//! `random_token(n)` and `random_uuid()` under `Crypto`: the OS source on the host, or a test's `FixedToken`. The pure
//! encodings (hex, base64) are in `nerva-runtime`.
use super::*;
use std::io::Read;

impl<'a> Interp<'a> {
    pub(super) fn encoding(&self, name: &str, args: &[Value]) -> R {
        match name {
            "std_random_token" => self.random_token(args),
            "std_random_uuid" => self.random_uuid(),
            _ => nerva_runtime::encoding::call(name, args).map_err(Ctl::from),
        }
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
            Some(b) => Ok(Value::Str(nerva_runtime::encoding::uuid_v4(b.try_into().unwrap_or([0; 16])))),
            None => Err(Ctl::Fail(ErrorKind::Internal, "uuid needs 32 hex characters of randomness (a FixedToken must supply them)".into())),
        }
    }

    fn random_hex(&self, n: i64) -> R {
        if let Some(t) = &self.caps.tokens {
            let mut g = t.lock().unwrap_or_else(|e| e.into_inner());
            let v = g.0.get(g.1).or(g.0.last()).cloned().unwrap_or_default();
            g.1 += 1;
            return Ok(Value::Str(v));
        }
        if !self.caps.host {
            return Err(Ctl::Fail(ErrorKind::Capability, "Crypto is not available".into()));
        }
        let mut buf = vec![0u8; n as usize];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut buf)).map_err(|e| Ctl::Fail(ErrorKind::Capability, format!("no secure random source: {e}")))?;
        Ok(Value::Str(hex::encode(buf)))
    }
}
