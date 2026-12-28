# LESSONS.md

Real defects uncovered in earlier revisions of this repository and how the current code and tests prevent them.

## 1. Signing free-form text with silent `.unwrap_or(10)` fallbacks and an unbound recipient

- **What went wrong:** The original SP1 guest (`2-sp1-coprocessor/program/src/main.rs`) verified a Dilithium signature over a space-split string (`"Transfer 10 USDC - Nonce ..."`), defaulted unparseable amounts to `10` (`unwrap_or(10)`) and nonces to `42`, and hardcoded the recipient address inside the guest binary instead of reading it from the signed payload.
- **Why it mattered:** A malformed message still produced a valid proof for 10 units, and the signature never authorized who received the funds.
- **What changed:** [`2-sp1-coprocessor/verifier/src/lib.rs`](2-sp1-coprocessor/verifier/src/lib.rs) defines a typed `TransferAuthorization`, rejects non-digit or zero `amount_wei` values and malformed/zero EVM addresses without defaults, and signs `"QUANTUM_SAFE_CRE_V1_TRANSFER" || abi.encode(recipient, amount, chainId, vault, nonce)`. Covered by `test_unreadable_or_zero_amount_rejected_without_fallback` and `test_tampered_amount_recipient_chain_vault_or_nonce_rejected`.

## 2. Stub and no-op proof verifiers inside `src/`

- **What went wrong:** `4-base-sepolia-vault/src/QuantumEigenDAVerifier.sol` accepted any call where `blobRoot != 0`, `programVKey != 0`, and `publicValues.length > 0`, and `4-base-sepolia-vault/src/MockSP1Verifier.sol` sat in `src/` with an empty `verifyProof` body that succeeded unconditionally.
- **Why it mattered:** Anyone could call the vault directly on-chain with arbitrary `publicValues` and fabricated bytes, bypassing SP1 completely.
- **What changed:** Both files were deleted from `src/`. [`4-base-sepolia-vault/src/QuantumVault.sol`](4-base-sepolia-vault/src/QuantumVault.sol) calls `ISP1Verifier.verifyProof(programVKey, publicValues, proofBytes)`, and [`4-base-sepolia-vault/test/MockSP1Verifier.sol`](4-base-sepolia-vault/test/MockSP1Verifier.sol) lives strictly under `test/` and reverts on any unregistered `(programVKey, keccak256(publicValues), keccak256(proofBytes))` tuple. Covered by `testForgedOrEmptyProofBytesReverts` and `testWrongProgramVKeyReverts`.

## 3. Public values missing signer identity, chain ID, and vault address

- **What went wrong:** Earlier public values omitted the Dilithium public-key hash, EVM `chainId`, and verifying vault contract address.
- **Why it mattered:** Because `programVKey` identifies only the guest RISC-V binary—not which Dilithium keypair signed—any attacker could sign an authorization with their own Dilithium keypair, generate a valid proof for the same `programVKey`, and withdraw funds. Without `(chainId, vault)`, a valid proof from one chain or vault deployment could also be replayed against another deployment sharing the same signer.
- **What changed:** `sp1-pqc-verifier` commits `keccak256(publicKey)` alongside `(recipient, amount, chainId, vault, nonce)` (192 bytes), and `QuantumVault.executeTransfer` checks `pubKeyHash == signerPubKeyHash`, `chainId == block.chainid`, `vault == address(this)`, and `!usedNonces[nonce]`. Covered by `testWrongSignerPubKeyHashReverts`, `testWrongChainIdReverts`, `testWrongVaultAddressReverts`, and `testReplayedNonceReverts`.

## 4. Fallback `0xdeadbeef` proofs logging false verification success

- **What went wrong:** When cloud proof retrieval failed, the TypeScript relayer substituted `proofBytes: "0xdeadbeef"` and `txHash: "0xsimulated"` while still logging `"Primary Vault mathematically verified FRI-STARK proof"`.
- **Why it mattered:** Error handling that fabricates cryptographic success hides broken infrastructure and misleads operators.
- **What changed:** The simulated relayer and fake fallback paths were removed completely; both `1-client` and `2-sp1-coprocessor/script` exit with an error if verification or proof generation fails.

## 5. Confusing an off-chain STARK with end-to-end post-quantum EVM settlement

- **What went wrong:** Earlier documentation claimed 100% end-to-end post-quantum security on EVM chains while serializing a `.compressed()` STARK with `bincode` (which `ISP1Verifier.sol` cannot verify on-chain).
- **Why it mattered:** Affordable EVM verification through `ISP1Verifier.sol` requires wrapping the SP1 STARK in a BN254 Groth16 or PLONK SNARK (`proof.bytes()`), and BN254 elliptic-curve pairings are broken by Shor's algorithm.
- **What changed:** [`2-sp1-coprocessor/script/src/main.rs`](2-sp1-coprocessor/script/src/main.rs) uses `.groth16()` / `.plonk()` with `proof.bytes()` for EVM artifacts, and `QuantumVault.sol` and `README.md` state plainly that BN254 wrapping offloads Dilithium3 gas costs onto a classical SNARK rather than providing post-quantum on-chain settlement.
