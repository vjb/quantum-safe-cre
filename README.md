# Quantum-Safe Vault

This project lets a wallet sign a payment with a quantum-resistant key, checks that signature off-chain, and unlocks funds in a smart contract only when the proof matches.

Quantum-resistant keys and signatures are thousands of bytes long, so checking one directly on Ethereum costs far too much in transaction fees. Moving the signature check into an off-chain proof program lets the smart contract check a small receipt instead of running the heavy signature math itself.

## Try it

You need [Rust](https://rustup.rs). No wallet keys, accounts, or paid services are used.

```sh
git clone https://github.com/vjb/quantum-safe-cre.git
cd quantum-safe-cre
cargo run -p client
```

The first build took 54 seconds when tested on Windows (and under a second once built). The client creates a fresh keypair, signs a sample payment request (`0.25 ETH` to a sample address), and runs the same signature and rule checks that run inside the proof program.

## How it works

```mermaid
sequenceDiagram
    participant W as Wallet client
    participant P as Proof program (SP1)
    participant V as On-chain verifier
    participant C as Vault contract
    W->>P: Signed payment request, public key, signature
    Note over P: Check signature and payment fields
    P->>C: Signed payment details and proof
    Note over C: Check key, chain, vault, recipient, amount, nonce
    C->>V: Does this proof match this program and these payment details?
    alt Proof and every payment rule match
        V-->>C: Valid
        C-->>W: Send ETH to recipient
    else Forged proof, wrong signer, wrong chain or vault, or reused number
        V-->>C: Invalid (or blocked by vault rule)
        C-->>W: Refused
    end
```

The wallet client signs every detail of a withdrawal together: who gets paid, the exact amount, which blockchain, which vault contract, and a one-time number so the same request cannot be used twice. It uses NIST Round-3 CRYSTALS-Dilithium Mode 3 (`pqc_dilithium` 0.2), a lattice-based signature scheme built to resist quantum computers.

Inside the off-chain proof program ([Succinct SP1](https://docs.succinct.xyz)), the verifier checks that signature and locks the payment details and a fingerprint of the public key into the proof's public output. On the blockchain, the vault contract checks that the fingerprint belongs to its owner, that the chain, vault address, and one-time number match, and that the official SP1 verifier accepts the proof before releasing any ETH.

## What's real and what's simulated

Generating the Dilithium keypair, signing the payment, checking the signature, rejecting malformed or zero amounts, and running the vault contract's rules are all real code. Generating a full zero-knowledge proof was not run locally because of its memory cost, so the contract tests use a strict test stand-in (`MockSP1Verifier`) that accepts only test cases registered ahead of time and rejects everything else.

## Tests

With Rust and Foundry installed:

```sh
cargo test --workspace && cd 4-base-sepolia-vault && forge test
```

The tests check valid payments, forged signatures, altered recipients and amounts, wrong signer keys, cross-chain and cross-vault replay attempts, reused one-time numbers, reentrancy, and byte-for-byte agreement between the Rust output and the Solidity contract.

## Limits

- **The final on-chain proof check is not quantum-safe.** SP1 shrinks its proof for Ethereum using classic elliptic-curve math (BN254), which a large quantum computer could break, so today this cuts Dilithium gas costs rather than giving end-to-end quantum safety on-chain.
- **No real zero-knowledge proof was generated here.** Local proving needs Linux or Docker with at least 16 GB of RAM ([SP1 hardware docs](https://docs.succinct.xyz/docs/sp1/getting-started/hardware-requirements)), and an unmeasured estimate on a single cloud L4 GPU puts one proof at roughly 45 to 90 seconds and 1 to 3 cents ([Google Cloud GPU pricing](https://cloud.google.com/compute/gpus-pricing)). Because we used `MockSP1Verifier`, the tests prove the vault's rules, not the proof math.
- **Round-3 Dilithium, not final ML-DSA.** It uses NIST's Round-3 CRYSTALS-Dilithium draft (`pqc_dilithium` 0.2) rather than the finalized August 2024 FIPS 204 standard.
- **Prototype only.** It has had no outside security review and includes no live deployment or wallet keys; do not store real funds in it.

## More

[Proof for the claims here](docs/PROOF.md) · [Lessons learned](LESSONS.md) · [Guide for coding agents](AGENTS.md) · [Agent skill](.claude/skills/update-payment-format/SKILL.md)

## Credits and licence

Built by vjb using [Succinct SP1](https://github.com/succinctlabs/sp1), [`pqc_dilithium`](https://crates.io/crates/pqc_dilithium), [Alloy](https://github.com/alloy-rs/core), and [Foundry](https://github.com/foundry-rs/foundry).

[MIT](LICENSE)
