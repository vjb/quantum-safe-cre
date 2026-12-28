# Proof and Evidence

Every claim in [README.md](../README.md) mapped to the source code, automated test, and command that verifies it.

## Claims and evidence

| Claim | Source and test evidence | How to check it yourself |
|---|---|---|
| Uses `pqc_dilithium` 0.2.0 implementing NIST Round-3 CRYSTALS-Dilithium Mode 3 (`PUBLICKEYBYTES = 1952`, `SIGNBYTES = 3293`, `SECRETKEYBYTES = 4000`, distinct from final FIPS 204 ML-DSA-65's 3,309-byte signature) | [`2-sp1-coprocessor/verifier/Cargo.toml`](../2-sp1-coprocessor/verifier/Cargo.toml) line 6; [`Cargo.lock`](../Cargo.lock) (`pqc_dilithium 0.2.0`); [`2-sp1-coprocessor/verifier/src/lib.rs`](../2-sp1-coprocessor/verifier/src/lib.rs) lines 11–20 and `test_dilithium_round3_mode3_parameter_constants` (lines 285–291) | `cargo test -p sp1-pqc-verifier test_dilithium_round3_mode3_parameter_constants` |
| Signed payload binds `recipient`, exact integer `amount_wei`, `chain_id`, `vault`, and `nonce` behind `"QUANTUM_SAFE_CRE_V1_TRANSFER"`, and rejects tampered fields or forged signatures | [`2-sp1-coprocessor/verifier/src/lib.rs`](../2-sp1-coprocessor/verifier/src/lib.rs) lines 25–35, 176–192, 231–249; `test_forged_signature_and_wrong_public_key_rejected` (lines 341–363) and `test_tampered_amount_recipient_chain_vault_or_nonce_rejected` (lines 366–416) | `cargo test -p sp1-pqc-verifier` |
| Unreadable or zero amounts and malformed or zero addresses fail closed with no fallback defaults | [`2-sp1-coprocessor/verifier/src/lib.rs`](../2-sp1-coprocessor/verifier/src/lib.rs) lines 132–174; `test_unreadable_or_zero_amount_rejected_without_fallback` (lines 419–456), `test_malformed_addresses_zero_addresses_and_invalid_lengths_rejected` (lines 459–517), and `test_client_refuses_to_sign_invalid_or_zero_amount` ([`1-client/src/crypto.rs`](../1-client/src/crypto.rs) lines 95–106) | `cargo test --workspace` |
| SP1 RISC-V guest entrypoint delegates directly to `sp1_pqc_verifier::verify_and_encode_intent` and commits 192 ABI bytes `(pubKeyHash, recipient, amount, chainId, vault, nonce)` | [`2-sp1-coprocessor/program/src/main.rs`](../2-sp1-coprocessor/program/src/main.rs) lines 1–11; [`2-sp1-coprocessor/verifier/src/lib.rs`](../2-sp1-coprocessor/verifier/src/lib.rs) lines 39–47, 202–215; `test_valid_signature_verifies_and_commits_bound_public_values` (lines 316–338) | `cargo test -p sp1-pqc-verifier test_valid_signature_verifies_and_commits_bound_public_values` |
| Rust 192-byte `publicValues` output matches Solidity `abi.encode(pubKeyHash, recipient, amount, chainId, vault, nonce)` byte-for-byte | [`2-sp1-coprocessor/verifier/src/lib.rs`](../2-sp1-coprocessor/verifier/src/lib.rs) lines 293–313 (`test_cross_language_abi_vector_matches_solidity`) and [`4-base-sepolia-vault/test/QuantumVault.t.sol`](../4-base-sepolia-vault/test/QuantumVault.t.sol) lines 422–468 (`testCrossLanguageRustPublicValuesMatchSolidityAbi`) | `cargo test --workspace && cd 4-base-sepolia-vault && forge test --match-test testCrossLanguage -vv` |
| `QuantumVault.sol` verifies proofs via `ISP1Verifier.verifyProof`, binds `signerPubKeyHash`, `block.chainid`, and `address(this)`, prevents nonce replay and reentrancy (CEI), and transfers ETH to `recipient` | [`4-base-sepolia-vault/src/ISP1Verifier.sol`](../4-base-sepolia-vault/src/ISP1Verifier.sol) lines 6–13; [`4-base-sepolia-vault/src/QuantumVault.sol`](../4-base-sepolia-vault/src/QuantumVault.sol) lines 68–127; tested across 13 cases in [`4-base-sepolia-vault/test/QuantumVault.t.sol`](../4-base-sepolia-vault/test/QuantumVault.t.sol) | `cd 4-base-sepolia-vault && forge test -vvv` |
| `MockSP1Verifier` is isolated to `test/` (absent from `src/`) and rejects any unregistered `(programVKey, publicValues, proofBytes)` tuple | [`4-base-sepolia-vault/test/MockSP1Verifier.sol`](../4-base-sepolia-vault/test/MockSP1Verifier.sol) lines 11–50; `testForgedOrEmptyProofBytesReverts` and `testWrongProgramVKeyReverts` in [`QuantumVault.t.sol`](../4-base-sepolia-vault/test/QuantumVault.t.sol) lines 133–172 | `cd 4-base-sepolia-vault && forge test -vvv` |
| Real SP1 BN254 Groth16/PLONK proof generation is NOT run locally (`MockSP1Verifier` proves contract logic, not ZK proof soundness) | Stated in [`README.md`](../README.md) (`What's real and what's simulated` and `Limits`) and [`4-base-sepolia-vault/test/MockSP1Verifier.sol`](../4-base-sepolia-vault/test/MockSP1Verifier.sol) lines 8–10 | Inspect `4-base-sepolia-vault/test/MockSP1Verifier.sol` |

## Limits detail and unmeasured proof-cost estimate

- **Why the on-chain wrapper is not quantum-safe:** SP1 executes RISC-V guest code inside a hash-based STARK, then wraps that STARK inside a BN254 Groth16 or PLONK proof so EVM verification fits in roughly 270,000–300,000 gas ([SP1 On-Chain Verification docs](https://docs.succinct.xyz/docs/sp1/verification/onchain/contract-addresses)). BN254 elliptic-curve pairings rely on discrete-logarithm hardness and are broken by Shor's algorithm on a fault-tolerant quantum computer.
- **Local memory requirements and unmeasured cloud-cost estimate:** No real SP1 Groth16/PLONK proof was generated on the build laptop (3 GB job cap). Per [Succinct's SP1 Hardware Requirements](https://docs.succinct.xyz/docs/sp1/generating-proofs/hardware-requirements), local Groth16 proving requires Linux/Docker (`sp1up`) and at least 16 GB of RAM (roughly 14 GB is consumed by the `gnark` Groth16 wrapper alone; 32 GB+ is recommended for CPU proving and 64 GB+ for PLONK, or a 24 GB VRAM CUDA GPU such as an NVIDIA L4).
  - **Basis for the unmeasured 45–90s / \$0.01–\$0.03 estimate:** A single pure-Rust CRYSTALS-Dilithium Mode 3 verification (`SHAKE-256` + NTT polynomial arithmetic) spans roughly 1–3 million RISC-V cycles. Based on [SP1 GPU proving documentation](https://docs.succinct.xyz/docs/sp1/generating-proofs/hardware-requirements) for million-cycle programs + Groth16 wrapping (~45–90 seconds on a warm 1× NVIDIA L4 instance with 24 GB VRAM and 32 GB system RAM, such as GCE `g2-standard-8`) and published [Google Cloud GPU & VM pricing](https://cloud.google.com/compute/gpus-pricing) (roughly \$0.70–\$1.10/hour on-demand or \$0.25–\$0.45/hour Spot depending on region), `45–90s / 3600s × $0.70–$1.10/hr ≈ $0.009–$0.028` (~1 to 3 cents) in raw VM compute per proof (excluding cold boot), or dynamic auction fees on the [Succinct Prover Network](https://docs.succinct.xyz/docs/sp1/generating-proofs/prover-network). These timings and costs are **estimates from published specs and pricing, not measurements from this repo**.
- **Round-3 CRYSTALS-Dilithium vs. FIPS 204 ML-DSA:** `pqc_dilithium` `0.2.0` implements NIST Round-3 CRYSTALS-Dilithium Mode 3 (`PUBLICKEYBYTES = 1952`, `SIGNBYTES = 3293`), whereas NIST's finalized August 2024 [FIPS 204 ML-DSA-65](https://csrc.nist.gov/pubs/fips/204/final) uses a 48-byte commitment hash (`SIGNBYTES = 3309`) and prepends a domain-separation header `[0x00, ctx_len, ...ctx]` before `SHAKE-256`.

## Raw saved test outputs

Recorded on **2026-12-28** at source state `d7e136b` (rebased onto `Cargo.lock` as `75768ae` with zero changes to any `.rs` or `.sol` file).

### 1. Rust test suite (`cargo test --workspace`)

Command: `cargo test --workspace` (date: `2026-12-28`, commit: `d7e136b` / source identical at `75768ae`)

```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 53.44s
     Running unittests src\main.rs (target\debug\deps\client-b2aac91aace0fffa.exe)

running 3 tests
test crypto::tests::test_client_refuses_to_sign_invalid_or_zero_amount ... ok
test crypto::tests::test_client_sign_and_guest_verify_roundtrip ... ok
test storage::tests::test_intent_export_import_and_verify ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

     Running unittests src\lib.rs (target\debug\deps\sp1_pqc_verifier-866fd5a200010598.exe)

running 7 tests
test tests::test_dilithium_round3_mode3_parameter_constants ... ok
test tests::test_cross_language_abi_vector_matches_solidity ... ok
test tests::test_unreadable_or_zero_amount_rejected_without_fallback ... ok
test tests::test_malformed_addresses_zero_addresses_and_invalid_lengths_rejected ... ok
test tests::test_forged_signature_and_wrong_public_key_rejected ... ok
test tests::test_valid_signature_verifies_and_commits_bound_public_values ... ok
test tests::test_tampered_amount_recipient_chain_vault_or_nonce_rejected ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

   Doc-tests sp1_pqc_verifier

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 2. Offline signing client (`cargo run -p client`)

Command: `cargo run -p client` (date: `2026-12-28`, commit: `d7e136b` / source identical at `75768ae`)

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.01s
     Running `target\debug\client.exe`
Algorithm:        NIST Round-3 CRYSTALS-Dilithium Mode 3 (pqc_dilithium 0.2)
Key / Sig Sizes:  public_key=1952 bytes, signature=3293 bytes
SignerPubKeyHash: 0x9eb26bc0f1fdeca8cdd68b9ccfd1509d0cc0c12e7bea5b2dacecbbada9b73754
Recipient:        0x2222222222222222222222222222222222222222
Amount (wei):     250000000000000000
Chain ID:         84532
Vault Address:    0x1111111111111111111111111111111111111111
Nonce:            1
PublicValues (192 bytes ABI):
0x9eb26bc0f1fdeca8cdd68b9ccfd1509d0cc0c12e7bea5b2dacecbbada9b73754000000000000000000000000222222222222222222222222222222222222222200000000000000000000000000000000000000000000000003782dace9d900000000000000000000000000000000000000000000000000000000000000014a3400000000000000000000000011111111111111111111111111111111111111110000000000000000000000000000000000000000000000000000000000000001
```

### 3. Solidity contract build and test suite (`forge build --sizes && forge test -vvv`)

Command: `forge build --sizes; forge test -vvv` in `4-base-sepolia-vault/` (date: `2026-12-28`, commit: `d7e136b` / source identical at `75768ae`)

```text
Warning: This is a nightly build of Foundry. It is recommended to use the latest stable version. To mute this warning set `FOUNDRY_DISABLE_NIGHTLY_WARNING` in your environment. 

Compiling 23 files with Solc 0.8.28
Solc 0.8.28 finished in 2.11s
Compiler run successful!

╭--------------------+------------------+-------------------+--------------------+---------------------╮
| Contract           | Runtime Size (B) | Initcode Size (B) | Runtime Margin (B) | Initcode Margin (B) |
+======================================================================================================+
| MockSP1Verifier    | 1,156            | 1,184             | 23,420             | 47,968              |
|--------------------+------------------+-------------------+--------------------+---------------------|
| QuantumVault       | 3,080            | 3,736             | 21,496             | 45,416              |
|--------------------+------------------+-------------------+--------------------+---------------------|
| ReentrantRecipient | 2,259            | 2,550             | 22,317             | 46,602              |
╰--------------------+------------------+-------------------+--------------------+---------------------╯

Warning: This is a nightly build of Foundry. It is recommended to use the latest stable version. To mute this warning set `FOUNDRY_DISABLE_NIGHTLY_WARNING` in your environment. 

No files changed, compilation skipped

Ran 13 tests for test/QuantumVault.t.sol:QuantumVaultTest
[PASS] testAlteredAmountOrZeroAmountReverts() (gas: 136458)
[PASS] testAlteredRecipientOrZeroRecipientReverts() (gas: 104902)
[PASS] testConstructorRejectsZeroParameters() (gas: 109418)
[PASS] testCrossLanguageRustPublicValuesMatchSolidityAbi() (gas: 111075)
[PASS] testForgedOrEmptyProofBytesReverts() (gas: 108368)
[PASS] testMalformedPublicValuesLengthReverts() (gas: 14136)
[PASS] testReentrancyDuringTransferReverts() (gas: 773666)
[PASS] testReplayedNonceReverts() (gas: 110219)
[PASS] testValidRegisteredProofExecutesTransfer() (gas: 111283)
[PASS] testWrongChainIdReverts() (gas: 43343)
[PASS] testWrongProgramVKeyReverts() (gas: 70502)
[PASS] testWrongSignerPubKeyHashReverts() (gas: 43307)
[PASS] testWrongVaultAddressReverts() (gas: 43571)
Suite result: ok. 13 passed; 0 failed; 0 skipped; finished in 26.32ms (34.69ms CPU time)

Ran 1 test suite in 62.06ms (26.32ms CPU time): 13 tests passed, 0 failed, 0 skipped (13 total tests)
```
