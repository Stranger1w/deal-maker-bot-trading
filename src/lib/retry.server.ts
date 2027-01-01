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
  shouldRetry?: (error: any) => boolean;
};

/**
 * Executes a function with exponential backoff and jitter retry logic.
 *
 * @param fn Async function to execute
 * @param options Retry configuration
 * @returns Result of the function
 * @throws Last error if all retries exhausted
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

  let lastError: any;

  for (let attempt = 1; attempt <= maxAttempts; attempt++) {
    try {
      return await fn();
    } catch (error) {
      lastError = error;

      // If this is the last attempt, don't retry
      if (attempt === maxAttempts) break;

      // Check if we should retry this error
      if (shouldRetry && !shouldRetry(error)) break;

      // Default retry conditions: network errors, rate limits (429), server errors (5xx)
      const isRetryable = shouldRetry
        ? shouldRetry(error)
        : // Network errors (fetch failed, DNS, timeout, etc.)
          (error as any)?.name === "TypeError" ||
          // HTTP 429 Too Many Requests
          (error as any)?.code === "429" ||
          // HTTP 5xx Server errors
          ((error as any)?.code && (error as any)?.code.toString().startsWith("5")) ||
          // Binance specific rate limit codes
          (error as any)?.code === "-1003" || // Too many requests
          (error as any)?.code === "-1021" || // Timestamp rejected
          (error as any)?.code === "-1022"; // Signature invalid

      if (!isRetryable) break;

      // Calculate delay with exponential backoff and jitter
      const baseDelay = Math.min(baseDelayMs * Math.pow(backoffFactor, attempt - 1), maxDelayMs);

      // Add jitter to prevent thundering herd
      const jitter = Math.random() * jitterFactor * baseDelay;
      const delay = baseDelay + jitter;

      // Log retry attempt
      console.warn(`[retry] Attempt ${attempt} failed, retrying in ${Math.round(delay)}ms:`, error);

      // Wait for delay
      await new Promise((resolve) => setTimeout(resolve, delay));
    }
  }

  // All retries exhausted, throw the last error
  throw lastError;
}

/**
 * Specific retry options for Binance API calls.
 * Handles Binance-specific rate limit and error codes.
 */
export const BINANCE_RETRY_OPTIONS: RetryOptions = {
  maxAttempts: 5,
  baseDelayMs: 500,
  maxDelayMs: 15000,
  backoffFactor: 2,
  jitterFactor: 0.1,
  shouldRetry: (error: any) => {
    // Network errors
    if (error.name === "TypeError") return true;

    // HTTP 429 Rate limit
    if (error.code === "429") return true;

    // HTTP 5xx Server errors
    if (error.code && error.code.startsWith("5")) return true;

    // Binance specific rate limit codes
    if (error.code === "-1003") return true; // Too many requests
    if (error.code === "-1021") return true; // Timestamp rejected
    if (error.code === "-1022") return true; // Signature invalid

    // Binance geo restriction (don't retry)
    if (error.code === "451" || error.code === "GEO_RESTRICTED") return false;

    // Return false for other errors (don't retry)
    return false;
  },
};

/**
 * Specific retry options for market data calls (price, klines, exchangeInfo).
 * Less aggressive than order submission retries.
 */
export const MARKET_DATA_RETRY_OPTIONS: RetryOptions = {
  maxAttempts: 3,
  baseDelayMs: 300,
  maxDelayMs: 5000,
  backoffFactor: 2,
  jitterFactor: 0.1,
  shouldRetry: (error: any) => {
    if (error.name === "TypeError") return true;
    if (error.code === "429") return true;
    if (error.code && error.code.startsWith("5")) return true;
    return false;
  },
};
