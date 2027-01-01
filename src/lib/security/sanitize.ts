/**
 * Input sanitization and validation utilities
 * Prevents XSS, injection attacks, and enforces input constraints
 */

// Maximum string length for user inputs
export const MAX_STRING_LENGTH = 10_000;
export const MAX_SHORT_STRING_LENGTH = 256;
export const MAX_DESCRIPTION_LENGTH = 1_000;

/**
 * Sanitizes a string to prevent XSS attacks
 * Removes script tags, event handlers, and dangerous patterns
 */
export function sanitizeString(input: string, maxLength = MAX_STRING_LENGTH): string {
  if (typeof input !== "string") return "";
  
  let sanitized = input
    // Remove null bytes
    .replace(/\0/g, "")
    // Remove script tags and their content
    .replace(/<script\b[^<]*(?:(?!<\/script>)<[^<]*)*<\/script>/gi, "")
    // Remove event handlers (onclick, onload, etc.)
    .replace(/\s*on\w+\s*=\s*["'][^"']*["']/gi, "")
    // Remove javascript: URLs
    .replace(/javascript:/gi, "")
    // Remove data: URLs that could contain scripts
    .replace(/data:text\/html/gi, "")
    // Remove vbscript: URLs
    .replace(/vbscript:/gi, "")
    // Limit length
    .slice(0, maxLength)
    // Trim whitespace
    .trim();
    
  return sanitized;
}

/**
 * Sanitizes a string for use in HTML context
 * Escapes HTML special characters
 */
export function escapeHtml(input: string): string {
  if (typeof input !== "string") return "";
  
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#x27;")
    .replace(/\//g, "&#x2F;");
}

/**
 * Validates and sanitizes a name/label input
 * Allows alphanumeric, spaces, and common punctuation
 */
export function sanitizeName(input: string): string {
  if (typeof input !== "string") return "";
  
  return input
    .replace(/[<>\"'&]/g, "") // Remove dangerous chars
    .replace(/\s+/g, " ")     // Normalize whitespace
    .slice(0, 128)            // Reasonable limit for names
    .trim();
}

/**
 * Validates and sanitizes a trading pair symbol
 * Format: BASEQUOTE (e.g., BTCUSDT, ETHUSDT)
 */
export function sanitizePair(input: string): string {
  if (typeof input !== "string") return "";
  
  return input
    .toUpperCase()
    .replace(/[^A-Z0-9]/g, "") // Only alphanumeric
    .slice(0, 20)              // Max pair length
    .trim();
}

/**
 * Validates and sanitizes a strategy identifier
 */
export function sanitizeStrategy(input: string): string {
  if (typeof input !== "string") return "";
  
  return input
    .replace(/[^a-zA-Z0-9_-]/g, "") // Allow alphanumeric, underscore, hyphen
    .slice(0, 64)
    .trim();
}

/**
 * Validates a positive number with optional maximum
 */
export function validatePositiveNumber(
  value: unknown,
  max?: number,
  fieldName = "value"
): number {
  const num = Number(value);
  
  if (!Number.isFinite(num)) {
    throw new Error(`${fieldName} debe ser un número válido`);
  }
  
  if (num <= 0) {
    throw new Error(`${fieldName} debe ser mayor que cero`);
  }
  
  if (max !== undefined && num > max) {
    throw new Error(`${fieldName} no puede exceder ${max}`);
  }
  
  return num;
}

/**
 * Validates a non-negative number with optional maximum
 */
export function validateNonNegativeNumber(
  value: unknown,
  max?: number,
  fieldName = "value"
): number {
  const num = Number(value);
  
  if (!Number.isFinite(num)) {
    throw new Error(`${fieldName} debe ser un número válido`);
  }
  
  if (num < 0) {
    throw new Error(`${fieldName} no puede ser negativo`);
  }
  
  if (max !== undefined && num > max) {
    throw new Error(`${fieldName} no puede exceder ${max}`);
  }
  
  return num;
}

/**
 * Validates a percentage value (0-100)
 */
export function validatePercentage(value: unknown, fieldName = "porcentaje"): number {
  const num = Number(value);
  
  if (!Number.isFinite(num)) {
    throw new Error(`${fieldName} debe ser un número válido`);
  }
  
  if (num < 0 || num > 100) {
    throw new Error(`${fieldName} debe estar entre 0 y 100`);
  }
  
  return num;
}

/**
 * Validates an integer within range
 */
export function validateInteger(
  value: unknown,
  min: number,
  max: number,
  fieldName = "valor"
): number {
  const num = Number(value);
  
  if (!Number.isInteger(num)) {
    throw new Error(`${fieldName} debe ser un número entero`);
  }
  
  if (num < min || num > max) {
    throw new Error(`${fieldName} debe estar entre ${min} y ${max}`);
  }
  
  return num;
}

/**
 * Validates a UUID string
 */
export function validateUuid(value: unknown, fieldName = "ID"): string {
  const str = String(value ?? "").trim();
  
  const uuidRegex = /^[0-9a-f]{8}-[0-9a-f]{4}-[1-5][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
  
  if (!uuidRegex.test(str)) {
    throw new Error(`${fieldName} debe ser un UUID válido`);
  }
  
  return str;
}

/**
 * Validates an email address
 */
export function validateEmail(value: unknown): string {
  const str = String(value ?? "").trim().toLowerCase();
  
  if (!str) return ""; // Allow empty for optional emails
  
  const emailRegex = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
  
  if (!emailRegex.test(str)) {
    throw new Error("Email inválido");
  }
  
  if (str.length > 254) {
    throw new Error("Email demasiado largo");
  }
  
  return str;
}

/**
 * Validates a date string (ISO 8601)
 */
export function validateDateString(value: unknown, fieldName = "fecha"): string {
  const str = String(value ?? "").trim();
  
  if (!str) {
    throw new Error(`${fieldName} es requerida`);
  }
  
  const date = new Date(str);
  
  if (isNaN(date.getTime())) {
    throw new Error(`${fieldName} debe ser una fecha válida (formato ISO 8601)`);
  }
  
  // Check it's not too far in the past or future (reasonable bounds)
  const now = new Date();
  const minDate = new Date("2020-01-01");
  const maxDate = new Date(now.getFullYear() + 10, 11, 31);
  
  if (date < minDate || date > maxDate) {
    throw new Error(`${fieldName} fuera de rango permitido`);
  }
  
  return date.toISOString();
}

/**
 * Validates a date range (from <= to)
 */
export function validateDateRange(
  from: unknown,
  to: unknown,
  fromField = "fecha desde",
  toField = "fecha hasta"
): { from: string; to: string } {
  const fromDate = validateDateString(from, fromField);
  const toDate = validateDateString(to, toField);
  
  if (new Date(fromDate) > new Date(toDate)) {
    throw new Error(`${fromField} debe ser anterior o igual a ${toField}`);
  }
  
  return { from: fromDate, to: toDate };
}

/**
 * Sanitizes an array of strings (e.g., trading pairs)
 */
export function sanitizeStringArray(
  input: unknown[],
  sanitizer: (s: string) => string = sanitizePair,
  maxItems = 50
): string[] {
  if (!Array.isArray(input)) return [];
  
  return input
    .filter((item): item is string => typeof item === "string")
    .map(sanitizer)
    .filter(Boolean)
    .slice(0, maxItems);
}

/**
 * Creates a Zod refinement for string length
 */
export function stringLengthRefinement(
  min = 1,
  max = MAX_STRING_LENGTH,
  fieldName = "campo"
) {
  return (value: string) => {
    if (value.length < min) {
      return `${fieldName} debe tener al menos ${min} caracteres`;
    }
    if (value.length > max) {
      return `${fieldName} no puede exceder ${max} caracteres`;
    }
    return true;
  };
}

/**
 * Creates a Zod refinement for positive numbers
 */
export function positiveNumberRefinement(max?: number, fieldName = "valor") {
  return (value: number) => {
    if (value <= 0) {
      return `${fieldName} debe ser mayor que cero`;
    }
    if (max !== undefined && value > max) {
      return `${fieldName} no puede exceder ${max}`;
    }
    return true;
  };
}

/**
 * Creates a Zod refinement for non-negative numbers
 */
export function nonNegativeNumberRefinement(max?: number, fieldName = "valor") {
  return (value: number) => {
    if (value < 0) {
      return `${fieldName} no puede ser negativo`;
    }
    if (max !== undefined && value > max) {
      return `${fieldName} no puede exceder ${max}`;
    }
    return true;
  };
}

/**
 * Rate limit key generator for idempotency
 */
export function generateIdempotencyKey(
  userId: string,
  action: string,
  entityId?: string
): string {
  const parts = [userId, action];
  if (entityId) parts.push(entityId);
  return parts.join(":");
}

/**
 * Validates that a string contains no SQL injection patterns
 * Basic detection - real protection comes from parameterized queries
 */
export function validateNoSqlInjection(input: string): boolean {
  const sqlPatterns = [
    /(\b(SELECT|INSERT|UPDATE|DELETE|DROP|UNION|ALTER|CREATE|EXEC|EXECUTE)\b)/i,
    /(--|\/\*|\*\/|;)/,
    /(\bOR\b\s+\d+\s*=\s*\d+)/i,
    /(\bAND\b\s+\d+\s*=\s*\d+)/i,
  ];
  
  return !sqlPatterns.some((pattern) => pattern.test(input));
}

/**
 * Validates that a string contains no XSS patterns
 */
export function validateNoXss(input: string): boolean {
  const xssPatterns = [
    /<script/i,
    /javascript:/i,
    /on\w+\s*=/i,
    /<iframe/i,
    /<object/i,
    /<embed/i,
    /<form/i,
    /<input/i,
    /expression\s*\(/i,
    /vbscript:/i,
    /data:text\/html/i,
  ];
  
  return !xssPatterns.some((pattern) => pattern.test(input));
}
