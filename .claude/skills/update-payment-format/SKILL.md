---
name: update-payment-format
description: Update the domain-separated CRYSTALS-Dilithium3 signed transfer preimage and SP1 ABI-encoded public values in Rust (`sp1-pqc-verifier`, `1-client`) and Solidity (`QuantumVault.sol`) in lockstep with a shared byte-exact test vector.
---

# Change the Signed Payment Format in Rust and Solidity Together

Work from the repository root. `2-sp1-coprocessor/verifier` is `#![no_std]` (`extern crate alloc` only) so the exact same crate runs natively on `x86_64` and inside the SP1 RISC-V guest (`2-sp1-coprocessor/program`).

## 1. Update the `#![no_std]` Rust schema (`2-sp1-coprocessor/verifier/src/lib.rs`)

1. **Bump `DOMAIN_SEPARATOR`** (e.g. `b"QUANTUM_SAFE_CRE_V2_TRANSFER"`) so signatures from the old preimage layout cannot verify under the new layout.
2. **Update `sol!` structs and byte length:**
   - `AuthorizationPreimage`: fields signed after `DOMAIN_SEPARATOR` via `abi_encode()`.
   - `CommittedPublicValues`: fields committed by the guest (`pubKeyHash` + every preimage field) via `abi_encode()`.
   - Update `PUBLIC_VALUES_ABI_BYTES` (each static ABI slot is 32 bytes: 6 slots = `192`, 7 slots = `224`).
3. **Validate strictly without defaults (`LESSONS.md` #1, #3):** add the field to `TransferAuthorization` and `ValidatedAuthorization`, rejecting zero/malformed values with a typed `VerifyError` (never `.unwrap_or(...)`). Keep all six domain bindings (`pubKeyHash`, `recipient`, `amount`, `chainId`, `vault`, `nonce`).
4. Update `1-client/src/` CLI/builders and `2-sp1-coprocessor/script/src/main.rs` to populate the new field.

## 2. Update `QuantumVault.sol` in lockstep (`4-base-sepolia-vault/src/QuantumVault.sol`)

1. Set `PUBLIC_VALUES_LENGTH` to the exact new `PUBLIC_VALUES_ABI_BYTES`.
2. Update the `abi.decode(publicValues, (...))` tuple in `executeTransfer` in the **exact same field order and Solidity types** as `CommittedPublicValues`.
3. Enforce the new field check (e.g. `block.timestamp <= deadline`) **before** state mutation, and keep Checks-Effects-Interactions intact: `usedNonces[nonce] = true` and `sp1Verifier.verifyProof(programVKey, publicValues, proofBytes)` must run before `recipient.call{value: amount}("")`.
4. Keep `MockSP1Verifier.sol` strictly inside `4-base-sepolia-vault/test/` (`LESSONS.md` #2).

## 3. Prove byte-for-byte parity with the cross-language vector

1. Add a tamper test in `2-sp1-coprocessor/verifier/src/lib.rs` proving altering the new field invalidates the Dilithium3 signature, and regenerate the expected hex string in `test_cross_language_abi_vector_matches_solidity`.
2. Copy that exact hex vector into `testCrossLanguageRustPublicValuesMatchSolidityAbi` in `4-base-sepolia-vault/test/QuantumVault.t.sol` and add a Solidity revert test for the new field.
3. Verify both sides:
   ```sh
   cargo test --workspace
   cd 4-base-sepolia-vault && forge test -vvv
   ```
