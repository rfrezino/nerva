# google_identity

## Context

Sign-in with Google ID tokens for a service whose callers authenticate with Google. It is not for other identity providers or for sessions issued by the service.

## Decisions

- The token is verified in `google_sign_in` (RS256 against Google's published keys, then the claims). Refused: sessions issued by this blueprint, because the app owns its accounts.

## Layers

It adds no layer code: `composition/main.nrv` holds the `bind` lines (merged into the app's composition when adopted) and the packages hold the contracts and their implementations. Dependencies point inward: composition to infra to domain.

## Parts

- `google_sign_in` (package): `GoogleConfig` -> `AppGoogleConfig`, `IdentityVerifier` -> `GoogleIdTokens`.

## You own / the blueprint owns

You own everything the app has, and your store or usecases that use these contracts. The blueprint owns no files: it adds bind lines to your composition and its packages' wiring. Configuration keys belong to your host's `schema()` (see GUIDANCE.md).

## Extension points

It has no slots: you write classes that use its contracts, for example a usecase that calls `IdentityVerifier`.

## Operations

Settings: `GOOGLE_CLIENT_ID` (required), `GOOGLE_ALLOWED_DOMAIN`. A token that does not verify answers a `401` failure.

## Replacing a part

Change one `bind` line in the app's composition, for example `bind IdentityVerifier to FixedIdentityVerifier` for an offline run. The new class must satisfy the same contract.
