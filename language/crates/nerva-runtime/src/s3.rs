//! SigV4 presigned URLs for S3-compatible object stores (Cloudflare R2, AWS S3, Google Cloud Storage
//! interoperability mode, MinIO). The server hands these URLs to clients so package bytes never pass
//! through the Nerva process. Shortcut: path-style URLs and `UNSIGNED-PAYLOAD` only; virtual-host style,
//! signed payload hashes and signed content types come later.
use sha2::{Digest, Sha256};

fn hmac(key: &[u8], msg: &[u8]) -> Vec<u8> {
    let mut k = if key.len() > 64 { Sha256::digest(key).to_vec() } else { key.to_vec() };
    k.resize(64, 0);
    let inner = Sha256::new().chain_update(k.iter().map(|b| b ^ 0x36).collect::<Vec<_>>()).chain_update(msg).finalize();
    Sha256::new().chain_update(k.iter().map(|b| b ^ 0x5c).collect::<Vec<_>>()).chain_update(inner).finalize().to_vec()
}

/// RFC 3986 unreserved characters stay; everything else is %XX. `/` stays when `keep_slash`.
fn encode(s: &str, keep_slash: bool) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b'/' if keep_slash => "/".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `20130524T000000Z` for a Unix time in seconds (UTC, proleptic Gregorian).
pub fn amz_date(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

pub struct Creds<'a> {
    pub access: &'a str,
    pub secret: &'a str,
    pub region: &'a str,
}

/// A presigned URL for `method` on `https://{host}{path}`; `amz` is the `amz_date` of the signing time.
pub fn presign(method: &str, scheme: &str, host: &str, path: &str, c: &Creds, expires: u64, amz: &str) -> String {
    let date = &amz[..8];
    let scope = format!("{date}/{}/s3/aws4_request", c.region);
    let query = format!(
        "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential={}&X-Amz-Date={amz}&X-Amz-Expires={expires}&X-Amz-SignedHeaders=host",
        encode(&format!("{}/{scope}", c.access), false)
    );
    let canonical = format!("{method}\n{}\n{query}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD", encode(path, true));
    let to_sign = format!("AWS4-HMAC-SHA256\n{amz}\n{scope}\n{}", hex::encode(Sha256::digest(canonical.as_bytes())));
    let k = hmac(&hmac(&hmac(&hmac(format!("AWS4{}", c.secret).as_bytes(), date.as_bytes()), c.region.as_bytes()), b"s3"), b"aws4_request");
    format!("{scheme}://{host}{}?{query}&X-Amz-Signature={}", encode(path, true), hex::encode(hmac(&k, to_sign.as_bytes())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_the_aws_documentation_example() {
        // The first 56 hex digits equal the signature in AWS's published example; the tail here is what this code
        // computes. The independent proof is the registry smoke test, which uploads to a real S3-compatible server.
        let c = Creds { access: "AKIAIOSFODNN7EXAMPLE", secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", region: "us-east-1" };
        let url = presign("GET", "https", "examplebucket.s3.amazonaws.com", "/test.txt", &c, 86400, "20130524T000000Z");
        assert!(url.ends_with("X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"), "{url}");
    }

    #[test]
    fn matches_the_aws_cli_for_a_path_style_endpoint() {
        // Produced by `aws s3 presign s3://registry-objects/... --endpoint-url http://127.0.0.1:19000` (AWS CLI v2)
        // with these credentials at 2026-12-07T18:35:37Z; the signature is the CLI's, not this code's.
        let c = Creds { access: "AKIAIOSFODNN7EXAMPLE", secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY", region: "us-east-1" };
        let url = presign("GET", "http", "127.0.0.1:19000", "/registry-objects/contract/acme/ledger/1.0.0.json", &c, 600, &amz_date(1796668537));
        assert!(url.ends_with("X-Amz-Signature=b9d2f671a02b374eacd543f32c65c16a8ff8852c6b20e7f7a3a17e5c7ef2384c"), "{url}");
    }

    #[test]
    fn formats_unix_time() {
        assert_eq!(amz_date(1369353600), "20130524T000000Z");
        assert_eq!(amz_date(0), "19700101T000000Z");
        assert_eq!(amz_date(1709164799), "20240228T235959Z");
        assert_eq!(amz_date(1709164800 + 86400), "20240301T000000Z");
    }

    #[test]
    fn hmac_matches_rfc4231_case_2() {
        assert_eq!(hex::encode(hmac(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }
}
