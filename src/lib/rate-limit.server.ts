import { require, ensure, ContractViolation, assume } from "./verify";

// In-memory store for rate limiting (for demo; production should use Redis)
const rateLimitStore = new Map<string, {
  count: number;
  windowStart: number;
}>();

// Debug log
console.log("[RateLimit] Module initialized, store size:", rateLimitStore.size);

/**
 * Configuración de límites de tasa.
 *
 * CONTRATOS:
 * - `#[total]`: Estas constantes son puros valores, sin efectos laterales.
 * - `requires`: n/a (son configuraciones estáticas)
 * - `ensures`: Los valores están dentro de rangos esperados
 */

export const RATE_LIMITS = {
  /** Límite de requests para automation-tick por ventana de tiempo. */
  automationTick: { limit: 10, window: 60 }, // 10 requests por minuto
  /** Límite de requests para mining-tick. */
  miningTick: { limit: 5, window: 60 },
  /** Límite de requests para recon-tick. */
  reconTick: { limit: 3, window: 60 },
};

/**
 * Verifica si la solicitud está dentro del límite de tasa.
 *
 * CONTRATOS:
 * - `requires`: clientId debe ser una cadena no vacía, rateLimit debe tener estructura válida
 * - `ensures`: retorno tiene propiedades `allowed`, `remaining`, `reset`
 * - `assume`: el tiempo actual es razonable (no hay protección contra relojes sistémicos mal configurados)
 *
 * @param clientId - Identificador del cliente (IP o ID de usuario)
 * @param rateLimit - Configuración de límite { limit: number, window: number (segundos) }
 * @returns Objeto con `{ allowed: boolean, remaining: number, reset: number (ms) }`
 *
 * @example
 * ```ts
 * const result = checkRateLimit("192.168.1.1", RATE_LIMITS.automationTick);
 * if (!result.allowed) {
 *   // Responder con 429
 * }
 * ```
 */
export function checkRateLimit(
  clientId: string,
  rateLimit: { limit: number; window: number }
) {
  console.log(`[RateLimit] checkRateLimit called with clientId="${clientId}", limit=${rateLimit.limit}, window=${rateLimit.window}`);
  
  // Precondición: clientId debe ser string no vacío
  require(
    typeof clientId === "string" && clientId.length > 0,
    "checkRateLimit: clientId must be a non-empty string",
    `clientId inválido: "${clientId}" (debe ser string no vacío)`,
    { clientId, clientIdLength: clientId.length }
  );

  // Precondición: rateLimit debe tener estructura válida
  ensure(
    rateLimit != null &&
      typeof rateLimit === "object" &&
      "limit" in rateLimit &&
      "window" in rateLimit &&
      typeof rateLimit.limit === "number" &&
      typeof rateLimit.window === "number",
    "checkRateLimit: rateLimit must have limit and window properties",
    `rateLimit estructura inválida: ${JSON.stringify(rateLimit)}`,
    { rateLimitStructure: JSON.stringify(rateLimit) }
  );

  // Verificar que los valores son positivos
  ensure(
    rateLimit.limit > 0,
    "checkRateLimit: rateLimit.limit must be positive",
    `limit debe ser > 0, got: ${rateLimit.limit}`,
    { limit: rateLimit.limit }
  );

  ensure(
    rateLimit.window > 0,
    "checkRateLimit: rateLimit.window must be positive",
    `window debe ser > 0, got: ${rateLimit.window}`,
    { window: rateLimit.window }
  );

  // Assumption: el reloj del sistema es preciso
  // En Rattle, esto sería una assumption - asumimos que Date.now() devuelve un valor
  // razonable. Si el reloj del sistema está mal configurado, la lógica de ventana
  // podría comportarse de manera inesperada.
  assume(
    "Asumimos que Date.now() devuelve un timestamp preciso. " +
    "Si el reloj del sistema está desincronizado, la lógica de ventana podría fallar."
  );

  // Lógica interna: contador en memoria (para demo; en producción usar Redis o similar)
  const now = Date.now();
  const windowMs = rateLimit.window * 1000;
  const key = `rate-limit:${clientId}`;

  // Obtener o crear el entry del store
  let entry = rateLimitStore.get(key);
  if (!entry || now - entry.windowStart >= windowMs) {
    // Nueva ventana
    entry = { count: 0, windowStart: now };
    rateLimitStore.set(key, entry);
    console.log(`[RateLimit] New window for ${key}, count: 0`);
  }

  // Incrementar contador
  entry.count++;

  // Debug: check values before calculation
  const limit = rateLimit.limit;
  const count = entry.count;
  console.log(`[RateLimit Debug] key=${key}, limit=${limit}, count=${count}, limit-count=${limit - count}`);

  // Verificar si está dentro del límite
  const allowed = entry.count <= rateLimit.limit;
  const remaining = Math.max(0, rateLimit.limit - entry.count);
  const reset = entry.windowStart + windowMs;

  console.log(`[RateLimit] ${key}: count=${entry.count}, allowed=${allowed}, remaining=${remaining}, reset=${reset}, windowStart=${entry.windowStart}`);

  // Limpiar entries viejos (garbage collection simple)
  if (now - entry.windowStart >= windowMs * 2) {
    rateLimitStore.delete(key);
  }

  return { allowed, remaining, reset };
}

/**
 * Crea headers HTTP para rate limiting.
 *
 * CONTRATOS:
 * - `requires`: result debe tener propiedades `allowed`, `remaining`, `reset`
 * - `ensures`: retorno tiene headers HTTP válidos `X-RateLimit-Limit`, `X-RateLimit-Remaining`, `X-RateLimit-Reset`
 *
 * @param result - Resultado de checkRateLimit
 * @param rateLimit - Configuración original de límite
 * @returns Objeto con headers HTTP para añadir a la respuesta
 *
 * @example
 * ```ts
 * const headers = createRateLimitHeaders(result, RATE_LIMITS.automationTick);
 * response.headers.set("X-RateLimit-Remaining", headers["X-RateLimit-Remaining"]);
 * ```
 */
export function createRateLimitHeaders(
  result: { allowed: boolean; remaining: number; reset: number },
  rateLimit: { limit: number; window: number }
): Record<string, string> {
  console.log(`[RateLimit] createRateLimitHeaders called with result=${JSON.stringify(result)}, rateLimit=${JSON.stringify(rateLimit)}`);
  
  // Precondición: result debe tener las propiedades esperadas
  require(
    result != null &&
      typeof result === "object" &&
      "allowed" in result &&
      "remaining" in result &&
      "reset" in result,
    "createRateLimitHeaders: result must have allowed, remaining, reset properties",
    `result estructura inválida: ${JSON.stringify(result)}`,
    { resultStructure: JSON.stringify(result) }
  );

  // Precondición: rateLimit debe tener limit
  ensure(
    rateLimit.limit > 0,
    "createRateLimitHeaders: rateLimit.limit must be positive",
    `limit debe ser > 0`,
    { limit: rateLimit.limit }
  );

  const headers: Record<string, string> = {
    "X-RateLimit-Limit": rateLimit.limit.toString(),
    "X-RateLimit-Remaining": result.remaining.toString(),
    "X-RateLimit-Reset": result.reset.toString(),
  };

  // Postcondición: headers deben tener las 3 claves esperadas
  ensure(
    headers["X-RateLimit-Limit"] != null &&
      headers["X-RateLimit-Remaining"] != null &&
      headers["X-RateLimit-Reset"] != null,
    "createRateLimitHeaders: must produce all three rate limit headers",
    "Faltan headers de límite de tasa",
    { headersKeys: Object.keys(headers) }
  );

  return headers;
}

/**
 * Obtiene identificador del cliente de la request.
 *
 * CONTRATOS:
 * - `requires`: request debe tener headers con x-forwarded-for o similar
 * - `ensures`: retorno es una string (puede ser "unknown" si no se detecta)
 * - `assume`: el header x-forwarded-for es confiable (en desarrollo detrás de proxy confiable)
 *
 * @param request - Web Request o Node.js Request
 * @returns String identificador del cliente (IP o "unknown")
 *
 * @example
 * ```ts
 * const clientId = getClientIdentifier(request);
 * const result = checkRateLimit(clientId, RATE_LIMITS.automationTick);
 * ```
 */
export function getClientIdentifier(request: Request): string {
  console.log(`[RateLimit] getClientIdentifier called with request.headers=${JSON.stringify(Object.fromEntries(request.headers.entries()))}`);
  
  // Precondición: request debe tener headers
  require(
    request != null && request.headers != null,
    "getClientIdentifier: request with headers required",
    "El objeto request no puede ser nulo y debe tener headers",
    { requestHasHeaders: request != null && request.headers != null }
  );

  // Intentar obtener x-forwarded-for (standard en proxies/load balancers)
  let ip: string;
  if (typeof request.headers.get === "function") {
    ip = request.headers.get("x-forwarded-for") ?? "";
  } else {
    ip = request.headers["x-forwarded-for"] ?? "";
  }

  // Si tiene x-forwarded-for, tomar la primera IP (el cliente original)
  if (ip && ip.trim() !== "") {
    // Puede venir con múltiples IPs separadas por comas (proxy chain)
    const firstIp = ip.split(",")[0].trim();
    ensure(
      firstIp !== "",
      "getClientIdentifier: extracted IP must not be empty",
      "No se pudo extraer una IP válida de x-forwarded-for",
      { originalIp: ip, extractedIp: firstIp }
    );
    return firstIp;
  }

  // Fallback: usar hostname o "unknown"
  const fallback = request.headers.has
    ? request.headers.get("host") ?? "unknown"
    : (request.headers["host"] ?? "unknown");

  return fallback !== "" ? fallback : "unknown";
}