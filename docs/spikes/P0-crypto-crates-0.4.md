# P0-02 spike: crates for P-384, ML-DSA-87, ML-KEM-1024 and AES-256-GCM

Toolchain: rustc 1.99.1 (`rust-toolchain.toml`, copied into the throwaway project). Host: Apple silicon (arm64) macOS. The experiment was a throwaway Cargo project under the git-ignored `out/spike04/`, started from a copy of the workspace `Cargo.lock` so that every crate the workspace already pins kept its pinned version; `cargo build --locked` and `cargo run --locked` pass afterwards. Nothing under `Cargo.toml`, `Cargo.lock` or `crates/` was changed. Every scheme has an acceptable crate: no task blocks on a substitution.

The ⚠️ ASSUMPTION of SPEC 6.1 holds: the 0.1 crate families provide ML-DSA-87 (`ml-dsa` 0.1.2, `MlDsa87`) and ML-KEM-1024 (`ml-kem` 0.3.4, `MlKem1024`), a sibling of `p256` provides P-384 (`p384` 0.14.0), and a sibling of `chacha20poly1305` provides AES-256-GCM (`aes-gcm` 0.11.1).

## Versions

| Crate | Version | Status | Substitution |
|---|---|---|---|
| ml-dsa (`MlDsa87`) | 0.1.2 | stable, already pinned | none |
| ml-kem (`MlKem1024`) | 0.3.4 | stable, already pinned | none |
| p384 (features `ecdsa`, `ecdh`) | 0.14.0 | stable | none |
| aes-gcm | 0.11.1 | stable | none |

New transitive crates the lock gains when `p384` (feature `ecdh`) and `aes-gcm` are added to a lock that already holds the 0.3 set (seven in all): `aes` 0.9.4, `ctr` 0.10.1, `ghash` 0.6.0, `polyval` 0.7.3, `hkdf` 0.13.0 (from `p384`'s `ecdh` feature), plus `p384` and `aes-gcm`. `ecdsa` 0.17.0, `elliptic-curve` 0.14.3, `primeorder` 0.14.0 and `sha2` 0.11.2 are already in the lock. A fresh `cargo generate-lockfile` in the same project resolves `ml-kem` to 0.3.7; the workspace pins 0.3.4 and keeps it, and the API calls below are the same in both.

## Crate facts

Per crate, in the project with the workspace lock:

| Crate | Builds with `--locked` beside the workspace pins | `unsafe` in its own source | `forbid(unsafe_code)` | License | Accepted by `check-deps.sh` license rule |
|---|---|---|---|---|---|
| ml-dsa 0.1.2 | yes | none (0 occurrences) | not declared | Apache-2.0 OR MIT | the script has no license rule; it checks only that cryptographic crates are named in `crates/hw-crypto/Cargo.toml` alone, so P1-01 adds `p384` and `aes-gcm` to its `crypto_crates` list |
| ml-kem 0.3.4 | yes | none | not declared | Apache-2.0 OR MIT | same |
| p384 0.14.0 | yes | none | declared (`#![forbid(unsafe_code)]`) | Apache-2.0 OR MIT | same |
| aes-gcm 0.11.1 | yes | none | not declared | Apache-2.0 OR MIT | same |
| aes 0.9.4 (dependency of aes-gcm) | yes | 60 occurrences (intrinsics for AES-NI and ARMv8 AES) | not declared | MIT OR Apache-2.0 | same |
| polyval 0.7.3 (dependency of ghash) | yes | 24 occurrences (carry-less multiply intrinsics) | not declared | Apache-2.0 OR MIT | same |
| ctr 0.10.1, ghash 0.6.0 | yes | none | `ctr` declares it | MIT OR Apache-2.0 / Apache-2.0 OR MIT | same |

The workspace rule `no-unsafe` binds workspace crates only; these facts are recorded, not a constraint on the dependencies. The `unsafe` in `aes` and `polyval` is what the crates need for hardware AES and carry-less multiply; both also ship portable software fallbacks.

## Constant-time behavior

One row per implementation, quoted or cited from the crate's own text. The guide uses this table verbatim.

| Implementation | What the crate says |
|---|---|
| `p384` 0.14.0 (ECDSA and ECDH over P-384) | README: "operations are performed in constant time (using the `subtle` crate and constant-time formulas). However, it has not been thoroughly assessed to ensure that generated assembly is constant time on common CPU architectures." The generic `ecdsa` 0.17.0 README adds: "It's possible timing variability can exist in concrete curve implementations", and "has never been independently audited for security". |
| `aes-gcm` 0.11.1 (AES-256-GCM) | README: "All implementations contained in the crate are designed to execute in constant time, either by relying on hardware intrinsics (i.e. AES-NI and CLMUL on x86/x86_64), or using a portable implementation which is only constant time on processors which implement constant-time multiplication." It cites one security audit by NCC Group with no significant findings (an audit of the crate at an earlier version; not repeated for 0.11.1). |
| `ml-dsa` 0.1.2 (ML-DSA-87) | The crate's README and `lib.rs` make no constant-time statement. Recorded as: no documented constant-time behavior. |
| `ml-kem` 0.3.4 (ML-KEM-1024) | The crate's README and `lib.rs` make no constant-time statement. Recorded as: no documented constant-time behavior. |

The `p256` row of 0.1 carries the same sentence as `p384`, because both are generated from the same `primeorder` code.

## Vector sources

Published vectors, each pinned. ACVP files are from the ACVP-Server commit 0.2 pinned, `975de31eb83d87039ec88934fdc47d8c312b892d`, under `https://raw.githubusercontent.com/usnistgov/ACVP-Server/975de31eb83d87039ec88934fdc47d8c312b892d/gen-val/json-files/`, file `internalProjection.json` of the named directory. The upstream SHA-256 values below are the same as the ones in `crates/hw-crypto/tests/vectors/*/SOURCE.toml`, so the same files serve for 87 and 1024.

| Scheme | Source | Group and cases to extract | Passed in this spike |
|---|---|---|---|
| ML-DSA-87 keygen | `ML-DSA-keyGen-FIPS204/internalProjection.json` (sha256 `e67ee6540d40e11506c3c4e3b1f79fc1cefcd49820db99fc61f87cc8ba463baf`) | `tgId` 3 (`ML-DSA-87`), `tcId` 51 and 52 (fields `seed`, `pk`) | both: the public key from the seed matches |
| ML-DSA-87 sigVer | `ML-DSA-sigVer-FIPS204/internalProjection.json` (sha256 `47cdd6314c7f746d02421ffcba89d4dbc7bb875ac49e07a029fdfc26fba55437`) | `tgId` 5 (`external`, `pure`), `tcId` 63 (valid), 61 (modified message), 64 (modified signature, commitment), plus one more `testPassed: false` case such as the first hint case of the group (fields `pk`, `message`, `context`, `signature`, `testPassed`) | 61, 63, 64 give the expected verdicts |
| ML-KEM-1024 keygen | `ML-KEM-keyGen-FIPS203/internalProjection.json` (sha256 `d7a62a2c3476957f56dd8d24f9004ea6776ccfe995ffe71a65bb9506dc9c7b1b`) | `tgId` 3 (`ML-KEM-1024`), `tcId` 51 and 52 (fields `d`, `z`, `ek`) | both: the encapsulation key from `d || z` matches |
| ML-KEM-1024 decapsulation | `ML-KEM-encapDecap-FIPS203/internalProjection.json` (sha256 `a556952ce869bb89c3a3196a701dad89647c193a34c86eafb61a9d710d5b810f`) | `tgId` 6 (`ML-KEM-1024`, `decapsulation`), `tcId` 96 and 98 (fields `dk` expanded 3168 B, `c`, `k`) | both: the shared key matches, using `from_expanded_bytes` as the 768 test does |
| ECDSA P-384 with SHA-384 | RFC 6979 Appendix A.2.6, `https://www.rfc-editor.org/rfc/rfc6979.txt` (sha256 of the file as fetched on 2026-12-08: `456e8f17558fdbd206f968b96fc6f1b4a71ea331ab30ad17f711ab3adaa7d701`) | A.2.6 key pair (`x`, `Ux`, `Uy`), "With SHA-384, message = "sample"" and "test" (`r`, `s`) | "sample": `r` and `s` match byte for byte and the signature verifies; the published `s` is a high-S value |
| ECDH P-384 | RFC 5903 section 8.2 "384-Bit Random ECP Group", `https://www.rfc-editor.org/rfc/rfc5903.txt` (sha256 `939fab548a6e6bb49a5b3c4dd24a3c5df54a46645447b2d6f4df4fd88ff2d69f`) | `i`, `gr` (`grx`, `gry`), shared secret `girx` | the shared secret x-coordinate matches (48 bytes) |
| AES-256-GCM | Project Wycheproof, `https://raw.githubusercontent.com/C2SP/wycheproof/c0cfeee0654850a5f407628a00381e6e685227cd/testvectors_v1/aes_gcm_test.json` (sha256 `985e5ecc172e181eaf49e89508b9470dcf478002eb7e8559c707eb42dc97dfe7`) | groups with `keySize` 256, `ivSize` 96, `tagSize` 128; for example `tcId` 91 (valid, 10 B message, 8 B AAD), 100 and 117, and one `invalid` case (fields `key`, `iv`, `aad`, `msg`, `ct`, `tag`, `result`) | all 66 cases of the groups: valid ones encrypt and decrypt to the published values, invalid ones are rejected |

The ACVP AES-GCM file at the same commit holds only 128-bit keys (checked: its four test groups have `keyLen` 128), so it is not used for AES-256-GCM; Wycheproof is the source. Wycheproof is a published, pinned test set (C2SP, commit above), and its provenance needs a new `format` value in `extract.py` (P0-06). The RFC texts have no JSON; they are extracted by hand into `name = hex` files, which `SOURCE.toml` records with the RFC's URL and its file hash.

## API calls used

Seeds are fixed-size arrays; `Seed` and `B32` are `hybrid_array::Array` and are built with `::from([u8; N])`. `Array::from_slice` is deprecated: build field bytes with `TryFrom<&[u8]>`.

- **ml-dsa** (`MlDsa87`): the 0.1 calls with the type changed. Keygen `SigningKey::<MlDsa87>::from_seed(&Seed::from([u8;32]))`; signing `sk.expanded_key().sign_deterministic(msg, b"")`; verify `VerifyingKey::<MlDsa87>::decode(&enc).verify_with_context(msg, b"", &sig)`. Measured sizes: public key 2592 B, signature 4627 B. A round trip verifies.
- **ml-kem** (`MlKem1024`): seeded keygen `DecapsulationKey::<MlKem1024>::from_seed(ml_kem::Seed::from([u8;64]))`; `dk.encapsulation_key().to_bytes()` (use `ml_kem::kem::KeyExport`) is 1568 B; `EncapsulationKey::<MlKem1024>::new(&Key)`; `ek.encapsulate_deterministic(&B32::from([u8;32]))` gives a 1568 B ciphertext and the shared key; `use ml_kem::kem::Decapsulate; dk.decapsulate(&ct)`. Round trip agrees. For the expanded-key vector: `use ml_kem::ExpandedKeyEncoding; DecapsulationKey::<MlKem1024>::from_expanded_bytes(&ExpandedDecapsulationKey::<MlKem1024>::try_from(&[u8])?)` under `#[allow(deprecated)]` in the test.
- **p384** (feature `ecdsa`): `p384::ecdsa::{SigningKey, VerifyingKey, Signature}`; `SigningKey::from_bytes(&p384::FieldBytes)` returns `Err` for zero and for a value at or above the group order; `p384::FieldBytes` is built from a 48-byte array with `FieldBytes::try_from(&[u8])` or `::from([u8; 48])`. Signing is `use p384::ecdsa::signature::{Signer, Verifier}; sk.sign(msg)`: it hashes `msg` with SHA-384 and derives `k` by RFC 6979 with SHA-384, which is what the RFC 6979 A.2.6 SHA-384 vector checks. Signature is 96 B (`sig.to_bytes()`, `r || s`), verification `vk.verify(msg, &sig)`. Compressed public key: `use p384::elliptic_curve::sec1::ToSec1Point; vk.as_affine().to_sec1_point(true)` is 49 B with first byte 02 or 03; parse with `VerifyingKey::from_sec1_bytes`. The lane code normalizes `s` after signing (`sig.normalize_s()` returns the low-S signature itself in this version) and rejects a signature where `normalize_s() != sig`, as `P256Lane` does.
- **ECDH P-384** (feature `ecdh`): `p384::SecretKey::from_bytes`, `p384::PublicKey::from_sec1_bytes(&[04 || x || y])` (or compressed), `p384::ecdh::diffie_hellman(sk.to_nonzero_scalar(), pk.as_affine())`, `shared.raw_secret_bytes()` is the 48-byte x coordinate.
- **aes-gcm**: `use aes_gcm::aead::{Aead, KeyInit, Payload}; Aes256Gcm::new(&Key::<Aes256Gcm>::from(...))`, `Nonce::try_from(&[u8; 12])`, `encrypt(&nonce, Payload { msg, aad })` returns `ct || 16 B tag`, `decrypt` returns `Err` on a bad tag.

## Question 3

Does the P-384 signer produce low-S signatures, and does the verifier accept high-S ones? Measured over 1,000 signatures (distinct keys and messages, `Signer::sign`): the signer produced a low-S signature 476 times and a high-S signature 524 times, so it does not normalize. For each of the 1,000 signatures the high-S twin `(r, n - s)` was built and the verifier accepted it 1,000 times out of 1,000. Conclusion: exactly as for `p256`, the lane scheme must call `normalize_s()` after signing and reject any signature with `normalize_s() != sig` when verifying, because the PROTO §3 row for `p384` says "low-S" and so that a signature has one encoding. The RFC 6979 A.2.6 SHA-384 "sample" signature is itself a high-S signature, so the known-answer test must normalize `s` before comparing, as the 0.2 P-256 test does.

## Question 4

Can the PROTO §4.5 48-byte expansion be fed to the crate as a big-endian scalar with a range check? Yes. `SigningKey::from_bytes(&FieldBytes)` takes 48 big-endian bytes and returns `Err` for the all-zero value and for any value at or above the group order `n` (checked at `n - 1`: accepted; `n`: rejected; `n + 1`: rejected; zero: rejected; `[1; 48]`: accepted). So `to_scalar` for `p384` is: build the 48-byte value, call `SigningKey::from_bytes`, and increment `counter` on `Err`, which is the rule of PROTO §4.5. The 48-byte value is not reduced modulo `n`; the rejection loop is the whole range check. Also measured: a P-384 compressed public key is 49 bytes, a signature 96 bytes, a 48-byte ECDH shared value, an ML-DSA-87 key 2592 B and signature 4627 B, an ML-KEM-1024 encapsulation key 1568 B and ciphertext 1568 B.
