# Source of the SLH-DSA vectors

NIST ACVP-Server, `https://github.com/usnistgov/ACVP-Server`, directory `gen-val/json-files/`, file `internalProjection.json`, `master` branch at commit `975de31eb83d87039ec88934fdc47d8c312b892d` (2026-08-12). Parameter set SLH-DSA-SHA2-128s only. Converted to the plain-text format of `tests/common/mod.rs`.

| File | Source directory | tgId | tcIds |
|---|---|---|---|
| `keygen.txt` | `SLH-DSA-keyGen-FIPS205` | 1 | 1, 2 |
| `sigver.txt` | `SLH-DSA-sigVer-FIPS205` | 19 (external, pure) | 258 and 266 (pass), 255 and 262 (fail) |

Test case 255 has an empty context, so it also goes through the scheme's empty-context `verify`.
