//! SHA-256 and HMAC-SHA-256 as lowercase hex of the UTF-8 bytes (RFC-043 `HashOps`).
use super::*;
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use sha2::{Digest, Sha256, Sha512};

fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = if key.len() > 64 { sha256(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let (ipad, opad): (Vec<u8>, Vec<u8>) = k.iter().map(|b| (b ^ 0x36, b ^ 0x5c)).unzip();
    sha256(&[opad, sha256(&[ipad, msg.to_vec()].concat()).to_vec()].concat())
}

fn b64url(what: &str, s: &str) -> Result<Vec<u8>, String> {
    super::encoding::base64url_decode(s).map_err(|e| format!("{what}: {e}"))
}

/// RS256 check: `Ok(false)` when the signature does not match, `Err` when an input is not base64url.
fn rsa_verify_sha256(n: &str, e: &str, msg: &str, sig: &str) -> Result<bool, String> {
    let (n, e, sig) = (b64url("modulus", n)?, b64url("exponent", e)?, b64url("signature", sig)?);
    Ok(RsaPublicKeyComponents { n: &n[..], e: &e[..] }.verify(&RSA_PKCS1_2048_8192_SHA256, msg.as_bytes(), &sig).is_ok())
}

impl<'a> Interp<'a> {
    pub(super) fn hashops(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"));
        Ok(match (name, a) {
            ("std_sha256_bytes", [Value::Bytes(b)]) => Value::Str(hex::encode(sha256(b))),
            ("std_sha512_bytes", [Value::Bytes(b)]) => Value::Str(hex::encode(Sha512::digest(b.as_slice()))),
            ("std_crc32_bytes", [Value::Bytes(b)]) => Value::Int(i64::from(crc32fast::hash(b))),
            ("std_hmac_sha256_bytes", [Value::Bytes(k), Value::Bytes(m)]) => Value::Str(hex::encode(hmac_sha256(k, m))),
            ("std_sha256", [Value::Str(t)]) => Value::Str(hex::encode(sha256(t.as_bytes()))),
            ("std_sha512", [Value::Str(t)]) => Value::Str(hex::encode(Sha512::digest(t.as_bytes()))),
            ("std_crc32", [Value::Str(t)]) => Value::Int(i64::from(crc32fast::hash(t.as_bytes()))),
            ("std_hmac_sha256", [Value::Str(k), Value::Str(m)]) => Value::Str(hex::encode(hmac_sha256(k.as_bytes(), m.as_bytes()))),
            // compares every byte, so the time taken does not say where two secrets first differ
            ("std_secure_equals", [Value::Str(x), Value::Str(y)]) => {
                let diff = x.len() ^ y.len() | x.bytes().zip(y.bytes()).fold(0usize, |d, (p, q)| d | usize::from(p ^ q));
                Value::Bool(diff == 0)
            }
            ("std_rsa_verify_sha256", [Value::Str(n), Value::Str(e), Value::Str(m), Value::Str(s)]) => match rsa_verify_sha256(n, e, m, s) {
                Ok(ok) => Value::OkV(Box::new(Value::Bool(ok))),
                Err(why) => Value::ErrV(Box::new(Value::Str(why))),
            },
            _ => return Err(bad()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        assert_eq!(hex::encode(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        // RFC 4231 test case 2, and case 6 (a key longer than the block)
        assert_eq!(hex::encode(hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert_eq!(hex::encode(hmac_sha256(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
    }

    // A 2048-bit key and a signature made with `openssl dgst -sha256 -sign` over "hello.world".
    const N: &str = "0gPwjHExH04DXVpYuYypPKAT-Kj2ds1BPJcyGVl78Ipa94BLmTFNgxPLKsLKCEFOZ02q1og1fQAZf7mPF8plBwjvL56J3_vx2LXBSQHbu68Jp9_THJwZ7LrIzrSbjCnsUxJs76lAE_s6OlsnMWSh1Z_Zjk5ErEfkWgR22blzHhbaEykzGXxjxq_8PSs4i7ApGQqfvGQMjpENDTFda7fgcIdNjg0b8CpZS5xDIIHzJ54w7ywPK-cGYXv_42UBD7az0uYvE9fJjVHKiNXVoJKRyWqKc_XFjEPq8JZhQBqrT3H8OZSHGbIDXNLYunt1tNMhLdbuj6LKV0ijkGiYmNEPOQ";
    const SIG: &str = "0LOtWW3wVcHeRzldxEYZv_dkPTYHyLUtUttpsDZ9YsBNomYwEKS2XQfw9R56aZ7BXk05YCa7PL0yQjS-cu8V9Fhr8QUwl40Y0d4evh2KbQwXSfG0GKC6PAg6gcdL5-K5fQQzkaUWKXoGGjGJalZjEefAgCSle5qk7-lCXkmiVhdTUWHKflWWLE9Sf-8ROf_8ngpHeYn1tv8VYx8MH-RgrU1N05GrgWFLhpZ5-jruajC4JfIHZ0YbV5Rsuqs5IwVS7s5f313U6pI_DzOdU0rZvnl_rOdo2ISh3k4e9RvxFx0UvqIJET2KtYr3b0crg0krAaxm7GRdBXgEF0nJYYIqxw";

    #[test]
    fn rsa_verify() {
        assert_eq!(rsa_verify_sha256(N, "AQAB", "hello.world", SIG), Ok(true));
        assert_eq!(rsa_verify_sha256(N, "AQAB", "hello.worle", SIG), Ok(false));
        assert!(rsa_verify_sha256(N, "AQAB", "hello.world", "not base64url!").is_err());
    }
}
