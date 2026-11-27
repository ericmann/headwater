# P0-03 spike: the cryptographic crates build together

Toolchain: rustc 1.99.1 (pinned in `rust-toolchain.toml`). All crates build together in `crates/hw-crypto` and every round trip in `crates/hw-crypto/tests/spike_roundtrip.rs` passes.

## Versions

| Crate | Version | Status | Substitution |
|---|---|---|---|
| ml-dsa | 0.1.2 | stable | none |
| slh-dsa | =0.2.0-rc.5 | release candidate (0.1.0 needs `signature` pinned backwards) | none |
| ml-kem | 0.3.4 | stable | none |
| p256 (feature `ecdsa`) | 0.14.0 | stable | none |
| ed25519-dalek | 3.0.0 | stable | none |
| x25519-dalek (feature `static_secrets`) | 3.0.0 | stable | none |
| fn-dsa | 0.4.0 | pre-1.0 (draft FN-DSA, may not interoperate with the final standard) | none |
| chacha20poly1305 | 0.11.0 | stable | none |
| sha3 | 0.12.0 | stable | none |
| getrandom | 0.4.3 | stable | none |

Two `sha3` versions appear in the tree (transitive); harmless.

## API calls used (copy these)

Seeds are fixed-size arrays; `Seed` and `B32` are `hybrid_array::Array`, built with `::from([u8; N])`.

- **ml-dsa** (`MlDsa65`, `MlDsa44`): seeded keygen `SigningKey::<P>::from_seed(&Seed::from([u8;32]))`; `use ml_dsa::Keypair` for `sk.verifying_key()`; deterministic signing `sk.expanded_key().sign_deterministic(msg, ctx) -> Result<Signature<P>, Error>`; verify `vk.verify_with_context(msg, ctx, &sig) -> bool`; encodings `vk.encode()` / `VerifyingKey::<P>::decode(&enc)`, `sig.encode()` / `Signature::<P>::decode(&enc) -> Option<_>`; `sk.to_seed()`.
- **slh-dsa** (`Sha2_128s`): seeded keygen `SigningKey::<Sha2_128s>::slh_keygen_internal(sk_seed, sk_prf, pk_seed)` with three 16-byte slices; `slh_dsa::signature::Keypair` for `verifying_key()`; deterministic signing `sk.try_sign_with_context(msg, ctx, None)`; verify `vk.try_verify_with_context(msg, ctx, &sig) -> Result<(), Error>`; encodings `to_vec()` and `TryFrom<&[u8]>` for key and signature.
- **ml-kem** (`MlKem768`): seeded keygen `DecapsulationKey::<MlKem768>::from_seed(ml_kem::Seed::from([u8;64]))`; `dk.encapsulation_key()`; deterministic encapsulation `ek.encapsulate_deterministic(&ml_kem::B32::from([u8;32])) -> (Ciphertext, SharedKey)`; decapsulation `use ml_kem::kem::Decapsulate; dk.decapsulate(&ct) -> SharedKey` (implicit rejection: a tampered ciphertext yields a different key, not an error).
- **p256**: `p256::ecdsa::{SigningKey, VerifyingKey, Signature}`; seeded `SigningKey::from_bytes(&p256::FieldBytes::from([u8;32])) -> Result`; `VerifyingKey::from(&sk)`; 32-byte digest signing `use p256::ecdsa::signature::hazmat::{PrehashSigner, PrehashVerifier}; sk.sign_prehash(&digest)` (RFC 6979 deterministic) and `vk.verify_prehash(&digest, &sig)`; compressed point `use p256::elliptic_curve::sec1::ToSec1Point; vk.as_affine().to_sec1_point(true)` (`ToEncodedPoint` is deprecated).
- **ed25519-dalek**: `SigningKey::from_bytes(&[u8;32])`, `sk.verifying_key()`, `use ed25519_dalek::{Signer, Verifier}; sk.sign(msg)`, `vk.verify(msg, &sig)`.
- **x25519-dalek**: `StaticSecret::from([u8;32])`, `PublicKey::from(&secret)`, `a.diffie_hellman(&pb).as_bytes()`.
- **fn-dsa** (logn 9 = FN-DSA-512): it has its own `rand_core` 0.6 re-exported as `fn_dsa::{CryptoRng, RngCore, RngError}`. Seeded keygen needs a caller-supplied RNG: implement `RngCore` + `CryptoRng` over `fn_dsa::SHAKE256` (`inject(seed)`, `flip()`, `extract(buf)`), see `SeededRng` in the test. Keygen `KeyPairGeneratorStandard::default().keygen(FN_DSA_LOGN_512, &mut rng, &mut sk_bytes, &mut vk_bytes)` with buffers `[0u8; sign_key_size(FN_DSA_LOGN_512)]` (1345) and `vrfy_key_size` (897); sign `SigningKeyStandard::decode(&sk_bytes)?.sign(&mut rng, &DOMAIN_NONE, &HASH_ID_RAW, msg, &mut sig)` with `sig = vec![0u8; signature_size(logn)]` (666); verify `VerifyingKeyStandard::decode(&vk_bytes)?.verify(&sig, &DOMAIN_NONE, &HASH_ID_RAW, msg) -> bool`. Signing is randomised by the rng passed in; determinism comes from a seeded rng.
- **chacha20poly1305**: `use chacha20poly1305::aead::{Aead, KeyInit, Payload}`; `ChaCha20Poly1305::new(&Key::from([u8;32]))`, `Nonce::from([u8;12])`, `encrypt(&nonce, Payload{msg, aad})`, `decrypt(...)`.

## SLH-DSA-SHA2-128s signing time (this machine)

| Profile | One signature |
|---|---|
| test (`cargo test`, deps at opt-level 3, debug assertions on) | 4.30 s |
| `--release` | 186 ms |

## Question 2 (SPEC 9): does 20 x sign time stay under `demo.max_scenario_secs` = 60 s

Release: 20 x 0.186 s = 3.7 s, yes. Test profile: 20 x 4.3 s = 86 s, no. The demo runs release binaries over compose, so the default stays `slh-dsa-sha2-128s` there. Tests that sign with SLH-DSA must be few; the in-process scenario tests use `ml-dsa-65` roots, which is already the CLAUDE.md rule. Note the test-profile figure is about 23x the preflight 160 ms, so test-profile SLH-DSA is never used outside tests whose point is SLH-DSA.

## Question 4 (SPEC 9): axum / tokio / ureq

In a throwaway copy of the workspace they resolve and build beside these crates: axum 0.8.9, tokio 1.54.1, ureq 3.5.2 (and serde_json 1.0.154). No conflict found. Nothing from the copy is committed.
