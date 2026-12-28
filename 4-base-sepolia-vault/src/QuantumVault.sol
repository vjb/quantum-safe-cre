// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {ISP1Verifier} from "./ISP1Verifier.sol";

/// @title QuantumVault
/// @notice Holds ETH controlled by an off-chain CRYSTALS-Dilithium3 keypair verified inside an SP1 guest program.
/// @dev Each withdrawal requires an SP1 proof verified by `sp1Verifier` committing 192 bytes of ABI-encoded
///      public values: `(bytes32 pubKeyHash, address recipient, uint256 amount, uint256 chainId, address vault, uint256 nonce)`.
///      Note: While the guest verifies a post-quantum Dilithium3 signature, standard EVM SP1 verifiers check a
///      BN254 Groth16 or PLONK wrapper proof, which is NOT itself post-quantum against Shor's algorithm.
contract QuantumVault {
    /// @notice Exact byte length of ABI-encoded `(bytes32, address, uint256, uint256, address, uint256)`.
    uint256 public constant PUBLIC_VALUES_LENGTH = 192;

    /// @notice Official SP1 verifier contract (`ISP1Verifier`).
    ISP1Verifier public immutable sp1Verifier;

    /// @notice SP1 RISC-V guest program verification key (`vk.bytes32()`).
    bytes32 public immutable programVKey;

    /// @notice `keccak256` hash of the authorized 1,952-byte CRYSTALS-Dilithium3 public key.
    bytes32 public immutable signerPubKeyHash;

    /// @notice Tracks consumed one-time authorization nonces to prevent replay.
    mapping(uint256 => bool) public usedNonces;

    error ZeroVerifierAddress();
    error ZeroProgramVKey();
    error ZeroSignerPubKeyHash();
    error InvalidPublicValuesLength(uint256 length);
    error InvalidSignerPubKeyHash(bytes32 provided, bytes32 expected);
    error InvalidChainId(uint256 provided, uint256 expected);
    error InvalidVaultAddress(address provided, address expected);
    error ZeroRecipient();
    error ZeroAmount();
    error NonceAlreadyUsed(uint256 nonce);
    error InsufficientVaultBalance(uint256 available, uint256 required);
    error EthTransferFailed();

    event Deposited(address indexed sender, uint256 amount);
    event TransferExecuted(
        uint256 indexed nonce,
        address indexed recipient,
        uint256 amount,
        bytes32 indexed signerPubKeyHash
    );

    constructor(
        ISP1Verifier _sp1Verifier,
        bytes32 _programVKey,
        bytes32 _signerPubKeyHash
    ) {
        if (address(_sp1Verifier) == address(0)) revert ZeroVerifierAddress();
        if (_programVKey == bytes32(0)) revert ZeroProgramVKey();
        if (_signerPubKeyHash == bytes32(0)) revert ZeroSignerPubKeyHash();

        sp1Verifier = _sp1Verifier;
        programVKey = _programVKey;
        signerPubKeyHash = _signerPubKeyHash;
    }

    receive() external payable {
        emit Deposited(msg.sender, msg.value);
    }

    /// @notice Verifies a domain-bound SP1 proof and transfers `amount` wei to `recipient`.
    /// @param publicValues 192-byte ABI-encoded `(pubKeyHash, recipient, amount, chainId, vault, nonce)`.
    /// @param proofBytes   EVM proof bytes verified by `sp1Verifier.verifyProof`.
    function executeTransfer(
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) external {
        if (publicValues.length != PUBLIC_VALUES_LENGTH) {
            revert InvalidPublicValuesLength(publicValues.length);
        }

        (
            bytes32 pubKeyHash,
            address recipient,
            uint256 amount,
            uint256 chainId,
            address vault,
            uint256 nonce
        ) = abi.decode(
                publicValues,
                (bytes32, address, uint256, uint256, address, uint256)
            );

        if (pubKeyHash != signerPubKeyHash) {
            revert InvalidSignerPubKeyHash(pubKeyHash, signerPubKeyHash);
        }
        if (chainId != block.chainid) {
            revert InvalidChainId(chainId, block.chainid);
        }
        if (vault != address(this)) {
            revert InvalidVaultAddress(vault, address(this));
        }
        if (recipient == address(0)) {
            revert ZeroRecipient();
        }
        if (amount == 0) {
            revert ZeroAmount();
        }
        if (usedNonces[nonce]) {
            revert NonceAlreadyUsed(nonce);
        }
        if (address(this).balance < amount) {
            revert InsufficientVaultBalance(address(this).balance, amount);
        }

        // Effects before external interactions (CEI)
        usedNonces[nonce] = true;

        // Reverts if the SP1 proof is invalid for (programVKey, publicValues)
        sp1Verifier.verifyProof(programVKey, publicValues, proofBytes);

        (bool ok, ) = recipient.call{value: amount}("");
        if (!ok) {
            revert EthTransferFailed();
        }

        emit TransferExecuted(nonce, recipient, amount, pubKeyHash);
    }
}
