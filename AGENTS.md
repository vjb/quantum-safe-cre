# AGENTS.md

`quantum-safe-cre` verifies NIST Round-3 CRYSTALS-Dilithium3 transfer authorizations in a `#![no_std]` Rust crate designed for the SP1 RISC-V zkVM and settles domain-bound ETH withdrawals in `QuantumVault.sol` through `ISP1Verifier`.

## Folder map

- `1-client/` — Rust CLI and library that generates Dilithium3 keypairs, signs domain-separated authorizations, and runs offline verification.
- `2-sp1-coprocessor/verifier/` — `#![no_std]` core verification and 192-byte Solidity ABI encoder crate (`sp1-pqc-verifier`), tested natively on `x86_64`.
- `2-sp1-coprocessor/program/` — SP1 RISC-V guest entrypoint (`sp1_zkvm::entrypoint!`) delegating directly to `sp1-pqc-verifier` (excluded from host workspace; built via `cargo prove`).
- `2-sp1-coprocessor/script/` — SP1 host runner for `--execute`, `--prove-groth16`, and `--prove-plonk` (requires `sp1up -v v6.0.2`).
- `4-base-sepolia-vault/src/` — `ISP1Verifier.sol` and `QuantumVault.sol`.
- `4-base-sepolia-vault/test/` — Tuple-registered `MockSP1Verifier.sol` (test-only) and `QuantumVault.t.sol`.
- `.claude/skills/update-payment-format/SKILL.md` — Procedure for updating the signed preimage and ABI public values across Rust and Solidity.

## Commands

```bash
cargo check --workspace --all-targets
cargo test --workspace
cargo run -p client
cd 4-base-sepolia-vault && forge test -vvv
```

## Invariants that must never be broken

1. **No mock verifiers in `src/`:** `MockSP1Verifier.sol` must live strictly under `4-base-sepolia-vault/test/` and reject any `(programVKey, publicValues, proofBytes)` tuple not explicitly registered by a test.
2. **Zero fallback defaults:** Never fall back to default amounts, default nonces, or hardcoded recipients in `1-client` or `2-sp1-coprocessor`. Malformed or zero amounts and addresses must fail closed.
3. **Full six-field domain binding:** Both the signed Dilithium3 preimage and the 192-byte committed `publicValues` must bind `(pubKeyHash, recipient, amount, chainId, vault, nonce)`.
4. **Checks-Effects-Interactions:** `QuantumVault.executeTransfer` must mark `usedNonces[nonce] = true` and run `sp1Verifier.verifyProof(...)` before transferring ETH.
5. **No secrets or fake proof paths:** Never commit private keys, `.env` files, binary tools, or fallback proof strings (`0xdeadbeef`).

## Making changes

If you change `CommittedPublicValues` or `AuthorizationPreimage` in `2-sp1-coprocessor/verifier/src/lib.rs`, follow [`.claude/skills/update-payment-format/SKILL.md`](.claude/skills/update-payment-format/SKILL.md) to update `QuantumVault.sol` in lockstep and regenerate the shared cross-language hex test vector checked by both `test_cross_language_abi_vector_matches_solidity` and `testCrossLanguageRustPublicValuesMatchSolidityAbi`.
