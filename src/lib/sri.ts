/**
 * Subresource Integrity (SRI) utilities.
 * Generates and validates SRI hashes for CDN resources.
 */

import { createHash } from "node:crypto";

/**
 * Generate SRI hash for a given resource content.
 * Uses SHA-384 as recommended by W3C for SRI.
 *
 * @param content - Resource content as string or Buffer
 * @param algorithm - Hash algorithm (sha256, sha384, sha512)
 * @returns SRI hash string (e.g., "sha384-<base64>")
 */
export function generateSriHash(
  content: string | Buffer,
  algorithm: "sha256" | "sha384" | "sha512" = "sha384",
): string {
  const hash = createHash(algorithm).update(content).digest("base64");
  return `${algorithm}-${hash}`;
}

/**
 * Generate SRI hashes for multiple algorithms (for broader browser support).
 *
 * @param content - Resource content
 * @returns Object with hashes for each algorithm
 */
export function generateSriHashes(content: string | Buffer): {
  sha256: string;
  sha384: string;
  sha512: string;
} {
  return {
    sha256: generateSriHash(content, "sha256"),
    sha384: generateSriHash(content, "sha384"),
    sha512: generateSriHash(content, "sha512"),
  };
}

/**
 * Verify that a resource matches its expected SRI hash.
 * Used at build time or runtime to validate CDN resources.
 *
 * @param content - Actual resource content
 * @param expectedHash - Expected SRI hash (e.g., "sha384-<base64>")
 * @returns true if hash matches
 */
export function verifySriHash(
  content: string | Buffer,
  expectedHash: string,
): boolean {
  const [algorithm, expectedBase64] = expectedHash.split("-");
  if (!algorithm || !expectedBase64) {
    return false;
  }

  const actualHash = generateSriHash(content, algorithm as "sha256" | "sha384" | "sha512");
  return actualHash === expectedHash;
}

/**
 * Pre-computed SRI hashes for known CDN resources used in the app.
 * These should be updated when dependencies are upgraded.
 * Format: { url: "sha384-<hash>" }
 */
export const KNOWN_CDN_SRI: Record<string, string> = {
  // Tailwind CSS (if loaded from CDN)
  // "https://cdn.tailwindcss.com": "sha384-...",
  // React/ReactDOM (if loaded from CDN)
  // "https://unpkg.com/react@18/umd/react.production.min.js": "sha384-...",
  // "https://unpkg.com/react-dom@18/umd/react-dom.production.min.js": "sha384-...",
  // Lucide icons (if loaded from CDN)
  // "https://unpkg.com/lucide@latest/dist/umd/lucide.js": "sha384-...",
};

/**
 * Build-time script to fetch and compute SRI hashes for CDN resources.
 * Run with: `npx tsx scripts/compute-sri.ts`
 */
export async function fetchAndComputeSri(
  urls: string[],
): Promise<Record<string, string>> {
  const results: Record<string, string> = {};

  for (const url of urls) {
    try {
      const response = await fetch(url);
      if (!response.ok) {
        console.warn(`Failed to fetch ${url}: ${response.status}`);
        continue;
      }
      const content = await response.arrayBuffer();
      results[url] = generateSriHash(Buffer.from(content), "sha384");
    } catch (error) {
      console.error(`Error computing SRI for ${url}:`, error);
    }
  }

  return results;
}
