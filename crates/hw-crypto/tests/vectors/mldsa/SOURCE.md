# Source of the ML-DSA vectors

NIST ACVP-Server, `https://github.com/usnistgov/ACVP-Server`, directory `gen-val/json-files/`, file `internalProjection.json`, fetched from the `master` branch at commit `975de31eb83d87039ec88934fdc47d8c312b892d` (2026-08-12).

Converted to the plain-text format of `tests/common/mod.rs` (hex values, comments ignored).

| File | Source directory | tgId | tcIds |
|---|---|---|---|
| `mldsa44_keygen.txt` | `ML-DSA-keyGen-FIPS204` | 1 (ML-DSA-44) | 1, 2 |
| `mldsa65_keygen.txt` | `ML-DSA-keyGen-FIPS204` | 2 (ML-DSA-65) | 26, 27 |
| `mldsa44_sigver.txt` | `ML-DSA-sigVer-FIPS204` | 1 (ML-DSA-44, external, pure) | 3 and 11 (pass), 9 and 10 (fail) |
| `mldsa65_sigver.txt` | `ML-DSA-sigVer-FIPS204` | 3 (ML-DSA-65, external, pure) | 33 and 43 (pass), 38 and 39 (fail) |

Test cases 10 and 39 have an empty context, so they also go through the scheme's empty-context `verify`.
