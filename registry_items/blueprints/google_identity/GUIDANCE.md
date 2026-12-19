# Guidance: google_identity

Uses the `google_sign_in` package (the version in `nerva.toml`): `GoogleConfig` and `IdentityVerifier -> GoogleIdTokens`.

How an agent uses it:

- Call `IdentityVerifier` from your usecases with the bearer token; it returns the verified claims or a failure.
- Add these keys to the host's `schema()` (the shell's `host/server.nrv`): `GOOGLE_CLIENT_ID` (required) and `GOOGLE_ALLOWED_DOMAIN` (empty allows any domain).
- For an offline run replace the bind with a fixed verifier: `bind IdentityVerifier to FixedIdentityVerifier` in `composition/main.nrv`.
