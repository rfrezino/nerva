# RFC-050: An HTTP client capability and RS256 signature checks

Status: Draft. Built; the choices below were made to let the registry accept Google sign-in without a proxy in front of it.

## Summary
Two additions to the standard library (RFC-043). `HttpClientOps`, a contract over a new `HttpClient` capability, makes one HTTP or HTTPS request. `HashOps.rsa_verify_sha256` checks an RSASSA-PKCS1-v1_5 SHA-256 signature, the `RS256` of a JWT.

## Motivation
A Nerva program could serve HTTP (`Http`) but not call out, and could hash but not verify an RSA signature. Signing a user in with Google needs both: fetch Google's public keys and check the signature of the ID token the browser sends. Without them the registry needs an `oauth2-proxy` in front of it, which hides the sign-in rule outside the program.

## Design
- **Capability `HttpClient`**, distinct from `Http` (which serves). A function that reaches a server declares `needs HttpClient`; callers declare `needs HttpClientOps` (RFC-032 shape, like `ProcessOps` over `Process`).
- **`HttpClientOps.get(url)`** and **`post(url, content_type, body)`**, both `Result<text, text>`. `Ok(body)` for a 2xx answer. `Err("<status>: <body>")` for any other status (the body capped at 4 KiB), `Err("<url>: <reason>")` when the server cannot be reached. 30 second limit, redirects followed, body read as UTF-8 and capped at 4 MiB. Errors are values (RFC-010).
- **Test double `FixedHttpClient("url=body\n...")`**: the answer for a url, whichever method; an unlisted url is `Err("<url>: no answer is set for this url")`. A test never reaches the network. Without a binding a test fails with the capability error, like every capability.
- **`HashOps.rsa_verify_sha256(modulus, exponent, message, signature) -> Result<bool, text>`**. Pure, so no `needs`. The key and the signature are base64url without padding, the form a JWK and a JWT use. `Ok(false)` for a signature that does not match; `Err` when an input is not base64url. Keys of 2048 to 8192 bits (the `ring` verifier's range).
- **Implementation**: `ureq` and `ring`, both already linked by the toolchain's CLI crate; the interpreter crate now depends on them, so `nerva run` and a built binary behave the same.

## Examples
```nrv
import std.webclient
import std.hash

class Keys {
  fn fetch(url: text) -> Result<text, text> needs HttpClientOps, HttpClient { HttpClientOps.get(url) }
}
```

## Alternatives considered
- **A proxy in front of the program** (`oauth2-proxy`): needs no language change, but the program trusts a header and cannot be run or tested alone.
- **An `HttpClient` that returns status and headers**: a record type `{ status, body }` is the likely next step; `get` and `post` stay as the simple form. Not needed for key fetching or token verification, so not built.
- **Verifying the JWT in one built-in**: larger surface, and the checks (`iss`, `aud`, `exp`) are the program's rules, so they stay in Nerva over `Json`, `Encoding` and `rsa_verify_sha256`.

## Agent impact
One more capability in the table (`nerva docs effects`) and two std rows (`nerva docs std`). The signature of a function shows `needs HttpClient`, so an agent sees which code reaches a server.

## Security and performance
- An `HttpClient` call follows redirects, so a program that fetches a user-supplied url can be pointed at internal hosts. Fetch only urls the program builds itself; no allow-list is built.
- `rsa_verify_sha256` does not compare in constant time because only public data is involved.
- One TLS connection per call (no pool); the system trust roots only. `NERVA_CA_BUNDLE` and proxy variables, which the package CLI honours, are not read here.

## Acceptance criteria
- `language/crates/nerva-cli/tests/http_client_rsa.rs`: a real request to a local server (200, 404, a POST body), the double, and three signature cases; `nerva run`, `nerva test` and a built binary agree.
- A unit test of `rsa_verify_sha256` with a key and signature made by `openssl dgst -sha256 -sign`.

## Unresolved
- Response status and headers as a value; request headers (`Authorization`, `Accept`).
- Private CA bundles and proxies.
- A `std.jwt` helper over these primitives.
