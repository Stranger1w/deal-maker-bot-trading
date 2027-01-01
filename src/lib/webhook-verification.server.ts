/**
 * Webhook signature verification utilities.
 * Provides HMAC-SHA256 verification for Binance and other exchange webhooks.
 */

import { createHmac, timingSafeEqual } from "node:crypto";

/**
 * Verify Binance webhook signature.
 * Binance uses HMAC-SHA256 with the API secret as key.
 * The signature is sent in the "X-Binance-Signature" header.
 *
 * @param payload - Raw request body as string
 * @param signature - Signature from X-Binance-Signature header
 * @param secret - Binance API secret (HMAC key)
 * @returns true if signature is valid
 */
export function verifyBinanceSignature(
  payload: string,
  signature: string,
  secret: string,
): boolean {
  if (!payload || !signature || !secret) {
    return false;
  }

  const expectedSignature = createHmac("sha256", secret).update(payload).digest("hex");

  // Use timing-safe comparison to prevent timing attacks
  try {
    return timingSafeEqual(Buffer.from(signature, "hex"), Buffer.from(expectedSignature, "hex"));
  } catch {
    return false;
  }
}

/**
 * Verify generic HMAC-SHA256 signature.
 * Used for webhooks that follow the same pattern as Binance.
 *
 * @param payload - Raw request body as string
 * @param signature - Signature from header
 * @param secret - HMAC secret key
 * @param algorithm - Hash algorithm (default: sha256)
 * @returns true if signature is valid
 */
export function verifyHmacSignature(
  payload: string,
  signature: string,
  secret: string,
  algorithm: string = "sha256",
): boolean {
  if (!payload || !signature || !secret) {
    return false;
  }

  const expectedSignature = createHmac(algorithm, secret).update(payload).digest("hex");

  try {
    return timingSafeEqual(Buffer.from(signature, "hex"), Buffer.from(expectedSignature, "hex"));
  } catch {
    return false;
  }
}

/**
 * Extract and verify webhook signature from request.
 * Handles common header names for different providers.
 */
export interface WebhookVerificationResult {
  valid: boolean;
  error?: string;
}

export async function verifyWebhookRequest(
  request: Request,
  secret: string,
  headerName: string = "x-binance-signature",
): Promise<WebhookVerificationResult> {
  const signature = request.headers.get(headerName);
  if (!signature) {
    return { valid: false, error: `Missing ${headerName} header` };
  }

  // Get raw body as text (important: don't parse as JSON first)
  const payload = await request.text();

  const valid = verifyBinanceSignature(payload, signature, secret);
  if (!valid) {
    return { valid: false, error: "Invalid signature" };
  }

  return { valid: true };
}

/**
 * Middleware factory for protecting webhook endpoints with signature verification.
 * Usage:
 *   const verifyBinanceWebhook = createWebhookMiddleware(
 *     process.env.BINANCE_WEBHOOK_SECRET!,
 *     "x-binance-signature"
 *   );
 *
 *   export const Route = createFileRoute("/api/webhooks/binance")({
 *     server: {
 *       handlers: {
 *         POST: verifyBinanceWebhook(async ({ request }) => {
 *           // Handle verified webhook
 *         }),
 *       },
 *     },
 *   });
 */
export function createWebhookMiddleware(
  secret: string,
  headerName: string = "x-binance-signature",
) {
  return async function webhookMiddleware(
    handler: (request: Request) => Promise<Response>,
    request: Request,
  ): Promise<Response> {
    const verification = await verifyWebhookRequest(request, secret, headerName);
    if (!verification.valid) {
      return Response.json(
        { error: verification.error ?? "Webhook verification failed" },
        { status: 401 },
      );
    }
    return handler(request);
  };
}
