/**
 * Retry utility with exponential backoff and jitter.
 * Used for external API calls (Binance, etc.) to handle transient failures.
 */

export type RetryOptions = {
  /** Maximum number of retry attempts (default: 3) */
  maxAttempts?: number;
  /** Base delay in milliseconds (default: 1000) */
  baseDelayMs?: number;
  /** Maximum delay in milliseconds (default: 30000) */
  maxDelayMs?: number;
  /** Exponential backoff factor (default: 2) */
  backoffFactor?: number;
  /** Jitter factor (0-1, default: 0.1) */
  jitterFactor?: number;
  /** Whether to retry on specific error codes (default: network errors, 429, 5xx) */
  shouldRetry?: (error: unknown) => boolean;
};

function getErrorMeta(error: unknown): { name?: string | undefined; code?: string | undefined } {
  if (typeof error !== "object" || error === null) return {};
  const rec = error as Record<string, unknown>;
  return {
    name: typeof rec["name"] === "string" ? rec["name"] : undefined,
    code:
      typeof rec["code"] === "string" || typeof rec["code"] === "number"
        ? String(rec["code"])
        : undefined,
  };
}

/**
 * Executes a function with exponential backoff and jitter retry logic.
 */
export async function retryWithBackoff<T>(
  fn: () => Promise<T>,
  options: RetryOptions = {},
): Promise<T> {
  const {
    maxAttempts = 3,
    baseDelayMs = 1000,
    maxDelayMs = 30000,
    backoffFactor = 2,
    jitterFactor = 0.1,
    shouldRetry,
  } = options;

  let lastError: unknown;

  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    try {
      return await fn();
    } catch (error) {
      lastError = error;

      if (attempt === maxAttempts) break;

      const meta = getErrorMeta(error);
      const isRetryable = shouldRetry
        ? shouldRetry(error)
        : meta.name === "TypeError" ||
          meta.code === "429" ||
          Boolean(meta.code?.startsWith("5")) ||
          meta.code === "-1003" ||
          meta.code === "-1021";

      if (!isRetryable) break;

      const baseDelay = Math.min(baseDelayMs * Math.pow(backoffFactor, attempt - 1), maxDelayMs);
      const jitter = Math.random() * jitterFactor * baseDelay;
      const delay = baseDelay + jitter;

      console.warn(`[retry] Attempt ${attempt} failed, retrying in ${Math.round(delay)}ms:`, error);

      await new Promise((resolve) => setTimeout(resolve, delay));
    }
  }

  throw lastError;
}

/**
 * Specific retry options for Binance API calls.
 */
export const BINANCE_RETRY_OPTIONS: RetryOptions = {
  maxAttempts: 5,
  baseDelayMs: 500,
  maxDelayMs: 15000,
  backoffFactor: 2,
  jitterFactor: 0.1,
  shouldRetry: (error: unknown) => {
    const meta = getErrorMeta(error);
    if (meta.code === "451" || meta.code === "GEO_RESTRICTED") return false;
    if (meta.name === "TypeError") return true;
    if (meta.code === "429") return true;
    if (meta.code?.startsWith("5")) return true;
    if (meta.code === "-1003" || meta.code === "-1021") return true;
    return false;
  },
};

/**
 * Specific retry options for market data calls (price, klines, exchangeInfo).
 */
export const MARKET_DATA_RETRY_OPTIONS: RetryOptions = {
  maxAttempts: 3,
  baseDelayMs: 300,
  maxDelayMs: 5000,
  backoffFactor: 2,
  jitterFactor: 0.1,
  shouldRetry: (error: unknown) => {
    const meta = getErrorMeta(error);
    if (meta.name === "TypeError") return true;
    if (meta.code === "429") return true;
    if (meta.code?.startsWith("5")) return true;
    return false;
  },
};
