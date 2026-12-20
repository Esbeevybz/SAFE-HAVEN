/**
 * ============================================================
 * Merkle Allowlist Client Library
 * TypeScript/JavaScript utilities for client-side merkle tree
 * management and proof generation
 * ============================================================
 */

import { createHash } from "crypto";

/**
 * Configuration for a merkle tree
 */
export interface MerkleTreeConfig {
  root: string;
  totalLeaves: number;
  name: string;
  timestamp?: number;
}

/**
 * A merkle leaf in the tree
 */
export interface MerkleLeaf {
  address: string;
  extraData?: string; // hex encoded, optional
}

/**
 * A merkle proof for verification
 */
export interface MerkleProof {
  path: string[]; // array of hash strings (hex)
  leafIndex: number;
}

/**
 * Complete allowlist with proofs
 */
export interface AllowlistData {
  config: MerkleTreeConfig;
  leaves: MerkleLeaf[];
  proofs: Record<string, MerkleProof>;
}

/**
 * Node in the merkle tree during construction
 */
interface TreeNode {
  hash: string;
  left?: TreeNode;
  right?: TreeNode;
}

/**
 * Merkle Tree implementation for client-side operations
 */
export class MerkleTree {
  private leaves: string[];
  private tree: TreeNode;
  private leafMap: Map<string, number>; // address -> index

  /**
   * Create a new merkle tree from addresses and optional extra data
   */
  constructor(public data: MerkleLeaf[]) {
    this.leaves = data.map((leaf) => this.hashLeaf(leaf));
    this.leafMap = new Map(data.map((leaf, idx) => [leaf.address, idx]));
    this.tree = this.buildTree(this.leaves);
  }

  /**
   * Hash a leaf using Keccak-256
   * Matches on-chain implementation
   */
  private hashLeaf(leaf: MerkleLeaf): string {
    const addressHex = leaf.address.startsWith("0x")
      ? leaf.address
      : "0x" + leaf.address;

    const extraDataHex = leaf.extraData || "0x";

    const combined = addressHex.slice(2) + extraDataHex.slice(2);
    return this.keccak256(combined);
  }

  /**
   * Keccak-256 hash function
   */
  private keccak256(data: string): string {
    // For Node.js environment
    if (typeof require !== "undefined") {
      const hash = require("js-sha3").keccak256(Buffer.from(data, "hex"));
      return "0x" + hash;
    }

    // For browser environments, use external library
    // Requires: npm install js-sha3
    throw new Error(
      "Keccak256 requires js-sha3 library. Install with: npm install js-sha3"
    );
  }

  /**
   * Build the merkle tree bottom-up
   */
  private buildTree(leaves: string[]): TreeNode {
    if (leaves.length === 0) {
      return {
        hash: this.keccak256(""),
      };
    }

    if (leaves.length === 1) {
      return {
        hash: leaves[0],
      };
    }

    // Create leaf nodes
    let currentLevel = leaves.map((hash) => ({
      hash,
    }));

    // Build tree bottom-up
    while (currentLevel.length > 1) {
      const nextLevel: TreeNode[] = [];

      for (let i = 0; i < currentLevel.length; i += 2) {
        const left = currentLevel[i];
        const right =
          i + 1 < currentLevel.length ? currentLevel[i + 1] : left;

        const parentHash = this.hashPair(left.hash, right.hash);
        nextLevel.push({
          hash: parentHash,
          left,
          right,
        });
      }

      currentLevel = nextLevel;
    }

    return currentLevel[0];
  }

  /**
   * Hash a pair of hashes
   * Matches on-chain ordering for consistency
   */
  private hashPair(left: string, right: string): string {
    // Sort hashes for consistent tree structure
    const [smaller, larger] =
      left.localeCompare(right) < 0 ? [left, right] : [right, left];

    const combined = smaller.slice(2) + larger.slice(2);
    return this.keccak256(combined);
  }

  /**
   * Get the merkle root
   */
  getRoot(): string {
    return this.tree.hash;
  }

  /**
   * Get merkle proof for an address
   */
  getProof(address: string): MerkleProof | null {
    const index = this.leafMap.get(address);
    if (index === undefined) {
      return null;
    }

    const path: string[] = [];
    let currentIndex = index;
    let currentLevel = this.leaves;

    // Build proof by traversing from leaf to root
    while (currentLevel.length > 1) {
      const siblingIndex =
        currentIndex % 2 === 0 ? currentIndex + 1 : currentIndex - 1;

      if (siblingIndex < currentLevel.length) {
        path.push(currentLevel[siblingIndex]);
      } else if (currentIndex % 2 === 0) {
        // No right sibling: duplicate left
        path.push(currentLevel[currentIndex]);
      }

      // Move to parent level
      const nextLevel: string[] = [];
      for (let i = 0; i < currentLevel.length; i += 2) {
        const left = currentLevel[i];
        const right =
          i + 1 < currentLevel.length ? currentLevel[i + 1] : left;
        nextLevel.push(this.hashPair(left, right));
      }

      currentLevel = nextLevel;
      currentIndex = Math.floor(currentIndex / 2);
    }

    return {
      path,
      leafIndex: index,
    };
  }

  /**
   * Get proofs for all addresses
   */
  getAllProofs(): Record<string, MerkleProof> {
    const proofs: Record<string, MerkleProof> = {};

    for (const leaf of this.data) {
      const proof = this.getProof(leaf.address);
      if (proof) {
        proofs[leaf.address] = proof;
      }
    }

    return proofs;
  }

  /**
   * Verify a proof locally (for testing/validation)
   */
  verifyProof(address: string, proof: MerkleProof): boolean {
    const index = this.leafMap.get(address);
    if (index === undefined || index !== proof.leafIndex) {
      return false;
    }

    const leaf = this.data[index];
    const leafHash = this.hashLeaf(leaf);

    let currentHash = leafHash;
    let currentIndex = proof.leafIndex;

    // Traverse from leaf to root
    for (const sibling of proof.path) {
      const isLeft = currentIndex % 2 === 0;
      currentHash = this.hashPair(
        isLeft ? currentHash : sibling,
        isLeft ? sibling : currentHash
      );
      currentIndex = Math.floor(currentIndex / 2);
    }

    return currentHash === this.getRoot();
  }

  /**
   * Check if address exists in allowlist
   */
  hasAddress(address: string): boolean {
    return this.leafMap.has(address);
  }

  /**
   * Get address at specific index
   */
  getAddressAt(index: number): string | null {
    if (index >= 0 && index < this.data.length) {
      return this.data[index].address;
    }
    return null;
  }

  /**
   * Get total number of leaves
   */
  getLeafCount(): number {
    return this.leaves.length;
  }

  /**
   * Export tree as JSON for distribution
   */
  exportAsJSON(name: string): AllowlistData {
    return {
      config: {
        root: this.getRoot(),
        totalLeaves: this.getLeafCount(),
        name,
        timestamp: Date.now(),
      },
      leaves: this.data,
      proofs: this.getAllProofs(),
    };
  }
}

/**
 * Client for interacting with on-chain allowlist
 */
export class AllowlistClient {
  constructor(
    private allowlistData: AllowlistData,
    private contractId: string
  ) {}

  /**
   * Load allowlist from JSON
   */
  static async loadFromJSON(
    jsonPath: string,
    contractId: string
  ): Promise<AllowlistClient> {
    const response = await fetch(jsonPath);
    const data = await response.json();
    return new AllowlistClient(data, contractId);
  }

  /**
   * Load allowlist from JSON object
   */
  static fromObject(data: AllowlistData, contractId: string): AllowlistClient {
    return new AllowlistClient(data, contractId);
  }

  /**
   * Get configuration
   */
  getConfig(): MerkleTreeConfig {
    return this.allowlistData.config;
  }

  /**
   * Get proof for address
   */
  getProof(address: string): MerkleProof | null {
    return this.allowlistData.proofs[address] || null;
  }

  /**
   * Check if address is in allowlist
   */
  hasAddress(address: string): boolean {
    return address in this.allowlistData.proofs;
  }

  /**
   * Get all addresses
   */
  getAddresses(): string[] {
    return this.allowlistData.leaves.map((leaf) => leaf.address);
  }

  /**
   * Verify address eligibility locally
   */
  verifyLocally(address: string): boolean {
    const proof = this.getProof(address);
    if (!proof) {
      return false;
    }

    // Create temporary tree to verify
    const tree = new MerkleTree(this.allowlistData.leaves);
    return tree.verifyProof(address, proof);
  }

  /**
   * Get extra data for an address (if present)
   */
  getExtraData(address: string): string | undefined {
    const leaf = this.allowlistData.leaves.find(
      (leaf) => leaf.address === address
    );
    return leaf?.extraData;
  }

  /**
   * Parse extra data as number (for tier/nonce)
   */
  parseExtraDataAsNumber(address: string): number | null {
    const extraData = this.getExtraData(address);
    if (!extraData) {
      return null;
    }

    // Convert hex string to number
    return parseInt(extraData.slice(2), 16);
  }
}

/**
 * Utility functions
 */
export class MerkleUtil {
  /**
   * Generate allowlist from list of addresses
   */
  static generateFromAddresses(
    addresses: string[],
    name: string,
    extraDataMap?: Map<string, string>
  ): AllowlistData {
    const leaves: MerkleLeaf[] = addresses.map((address) => ({
      address,
      extraData: extraDataMap?.get(address),
    }));

    const tree = new MerkleTree(leaves);
    return tree.exportAsJSON(name);
  }

  /**
   * Generate allowlist with tiered access
   */
  static generateTieredAllowlist(
    tiers: Map<string, number>,
    name: string
  ): AllowlistData {
    const leaves: MerkleLeaf[] = Array.from(tiers.entries()).map(
      ([address, tier]) => ({
        address,
        extraData: "0x" + tier.toString(16).padStart(2, "0"),
      })
    );

    const tree = new MerkleTree(leaves);
    return tree.exportAsJSON(name);
  }

  /**
   * Generate allowlist with nonces
   */
  static generateNoncedAllowlist(
    addresses: string[],
    name: string,
    nonce: number = 0
  ): AllowlistData {
    const nonceHex = nonce.toString(16).padStart(8, "0");

    const leaves: MerkleLeaf[] = addresses.map((address) => ({
      address,
      extraData: "0x" + nonceHex,
    }));

    const tree = new MerkleTree(leaves);
    return tree.exportAsJSON(name);
  }

  /**
   * Merge multiple allowlists
   */
  static mergeAllowlists(...allowlists: AllowlistData[]): AllowlistData {
    const seenAddresses = new Set<string>();
    const mergedLeaves: MerkleLeaf[] = [];

    for (const allowlist of allowlists) {
      for (const leaf of allowlist.leaves) {
        if (!seenAddresses.has(leaf.address)) {
          mergedLeaves.push(leaf);
          seenAddresses.add(leaf.address);
        }
      }
    }

    const tree = new MerkleTree(mergedLeaves);
    return tree.exportAsJSON("merged");
  }

  /**
   * Diff two allowlists
   */
  static diffAllowlists(
    before: AllowlistData,
    after: AllowlistData
  ): {
    added: string[];
    removed: string[];
    unchanged: string[];
  } {
    const beforeAddrs = new Set(
      before.leaves.map((leaf) => leaf.address)
    );
    const afterAddrs = new Set(after.leaves.map((leaf) => leaf.address));

    const added = Array.from(afterAddrs).filter((addr) =>
      !beforeAddrs.has(addr)
    );
    const removed = Array.from(beforeAddrs).filter((addr) =>
      !afterAddrs.has(addr)
    );
    const unchanged = Array.from(beforeAddrs).filter((addr) =>
      afterAddrs.has(addr)
    );

    return { added, removed, unchanged };
  }

  /**
   * Calculate tree depth (useful for gas estimation)
   */
  static calculateTreeDepth(leafCount: number): number {
    return Math.ceil(Math.log2(leafCount));
  }

  /**
   * Estimate gas cost for verification
   */
  static estimateVerificationGas(leafCount: number): number {
    const depth = this.calculateTreeDepth(leafCount);
    // Rough estimate: 15k gas base + 2k per tree level
    return 15000 + depth * 2000;
  }
}

/**
 * Example usage:
 *
 * // 1. Generate allowlist
 * const allowlist = MerkleUtil.generateFromAddresses(
 *   ["0xAAA...", "0xBBB...", ...],
 *   "early-access"
 * );
 *
 * // 2. Create client
 * const client = AllowlistClient.fromObject(allowlist, contractId);
 *
 * // 3. Get proof for user
 * const proof = client.getProof(userAddress);
 * if (!proof) {
 *   console.log("Address not in allowlist");
 *   return;
 * }
 *
 * // 4. Verify locally (optional)
 * if (client.verifyLocally(userAddress)) {
 *   console.log("Verified locally");
 * }
 *
 * // 5. Submit proof to contract
 * const tx = await contract.verifyAccess(
 *   allowlistId,
 *   { address: userAddress, extraData: "0x" },
 *   proof
 * );
 */
