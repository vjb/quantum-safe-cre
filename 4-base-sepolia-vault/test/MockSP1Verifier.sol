// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {ISP1Verifier} from "../src/ISP1Verifier.sol";

/// @title MockSP1Verifier
/// @notice Test-only `ISP1Verifier` double that accepts ONLY explicitly registered
///         `(programVKey, keccak256(publicValues), keccak256(proofBytes))` tuples.
/// @dev Strictly located under `test/`. Proves contract domain-binding, authorization, and replay logic;
///      does NOT verify zero-knowledge cryptography.
contract MockSP1Verifier is ISP1Verifier {
    error MockProofRejected();

    mapping(bytes32 => bool) public registeredTuples;

    function computeTupleId(
        bytes32 programVKey,
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) public pure returns (bytes32) {
        return
            keccak256(
                abi.encode(
                    programVKey,
                    keccak256(publicValues),
                    keccak256(proofBytes)
                )
            );
    }

    function registerValidProof(
        bytes32 programVKey,
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) external {
        bytes32 tupleId = computeTupleId(programVKey, publicValues, proofBytes);
        registeredTuples[tupleId] = true;
    }

    function verifyProof(
        bytes32 programVKey,
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) external view override {
        bytes32 tupleId = computeTupleId(programVKey, publicValues, proofBytes);
        if (!registeredTuples[tupleId]) {
            revert MockProofRejected();
        }
    }
}
