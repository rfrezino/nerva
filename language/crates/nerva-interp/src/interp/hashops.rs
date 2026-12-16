//! SHA-256 and HMAC-SHA-256 as lowercase hex of the UTF-8 bytes (RFC-043 `HashOps`).
use super::*;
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

impl<'a> Interp<'a> {
    pub(super) fn hashops(&self, name: &str, a: &[Value]) -> R {
        let bad = || Ctl::Fail(ErrorKind::Internal, format!("{name} needs text"));
        Ok(match (name, a) {
            ("std_sha256", [Value::Str(t)]) => Value::Str(hex::encode(sha256(t.as_bytes()))),
            ("std_sha512", [Value::Str(t)]) => Value::Str(hex::encode(Sha512::digest(t.as_bytes()))),
            ("std_crc32", [Value::Str(t)]) => Value::Int(i64::from(crc32fast::hash(t.as_bytes()))),
            ("std_hmac_sha256", [Value::Str(k), Value::Str(m)]) => Value::Str(hex::encode(hmac_sha256(k.as_bytes(), m.as_bytes()))),
            // compares every byte, so the time taken does not say where two secrets first differ
            ("std_secure_equals", [Value::Str(x), Value::Str(y)]) => {
                let diff = x.len() ^ y.len() | x.bytes().zip(y.bytes()).fold(0usize, |d, (p, q)| d | usize::from(p ^ q));
                Value::Bool(diff == 0)
            }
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
}
