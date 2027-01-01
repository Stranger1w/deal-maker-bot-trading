/**
 * @file Verificación de contratos estilo Rattle.
 *
 * Rattle (https://github.com/anthropics/rattle) usa contratos `requires`/`ensures`
 * que se verifican al compilar. Aquí aplicamos el mismo estilo a TypeScript:
 *
 * - **`#[total]`** → funciones puras que siempre terminan, sin efectos laterales.
 * - **`requires`** → precondiciones: el llamador debe garantizar.
 * - **`ensures`** → postcondiciones: la función garantiza.
 * - **Asumptions** → lo que la función asume del entorno (no verificado).
 *
 * En modo desarrollo (`NODE_ENV !== "production"`), los contratos se evalúan
 * al runtime y fallan con un error descriptivo. En producción, se optimizan
 * fuera (los `assert` son no-ops bajo `NODE_ENV === "production"`).
 *
 * USO:
 *
 * ```ts
 * #[total]
 * fn at(&self, index: usize) -> &T
 *     requires { index < self.length }
 *     ensures  { result == self.data[index] }
 * ```
 *
 * Equivalente en TypeScript:
 *
 * ```ts
 * @total
 * @requires index >= 0 && index < data.length
 * @ensures result === data[index]
 * function at(data: readonly number[], index: number): number {
 *   require(index >= 0 && index < data.length, "at: index out of bounds");
 *   const result = data[index]!;
 *   ensure(result === data[index], "at: postcondition violated");
 *   return result;
 * }
 * ```
 */

// ─── Configuración ──────────────────────────────────────────────────────────────

/**
 * Si los contratos se evalúan al runtime.
 * `true` en desarrollo, `false` en producción (para evitar overhead).
 */
const VERIFY_ENABLED =
  typeof process === "undefined" || process.env?.["NODE_ENV"] !== "production";

// ─── Excepción de contrato ─────────────────────────────────────────────────────

export class ContractViolation extends Error {
  readonly contract: string;
  override readonly message: string;
  readonly context: Record<string, unknown>;

  constructor(contract: string, message: string, context: Record<string, unknown> = {}) {
    super(`[CONTRACT VIOLATION] ${contract}: ${message}`);
    this.name = "ContractViolation";
    this.contract = contract;
    this.message = message;
    this.context = context;
  }
}

// ─── Primitivas de verificación ────────────────────────────────────────────────

/**
 * Precondición (análogo de `requires` en Rattle).
 *
 * @param condition - Expresión booleana que debe ser `true`.
 * @param contract  - Nombre del contrato (ej. `"at: index in bounds"`).
 * @param message   - Descripción legible del fallo.
 * @param context   - Valores relevantes para depuración.
 */
export function require(
  condition: boolean,
  contract: string,
  message: string,
  context: Record<string, unknown> = {},
): asserts condition {
  if (VERIFY_ENABLED && !condition) {
    throw new ContractViolation(contract, message, context);
  }
}

/**
 * Postcondición (análogo de `ensures` en Rattle).
 *
 * @param condition - Expresión booleana que debe ser `true` al terminar.
 * @param contract  - Nombre del contrato (ej. `"rsi: result in [0,100]"`).
 * @param message   - Descripción legible del fallo.
 * @param context   - Valores relevantes para depuración.
 */
export function ensure(
  condition: boolean,
  contract: string,
  message: string,
  context: Record<string, unknown> = {},
): void {
  if (VERIFY_ENABLED && !condition) {
    throw new ContractViolation(contract, message, context);
  }
}

/**
 * Asunción del entorno (análogo de las "assumptions" en Rattle).
 *
 * No se verifica: documenta lo que la función asume del mundo exterior.
 * En Rattle, las asunciones se declaran explícitamente y no se prueban.
 *
 * @param assumption - Descripción de la asunción.
 */
export function assume(assumption: string): void {
  if (VERIFY_ENABLED) {
    // Solo se loguea en desarrollo para visibilidad.
    // No lanza: las asunciones no se violan, se declaran.
    // console.debug(`[ASSUME] ${assumption}`);
  }
}

// ─── Contratos compuestos ──────────────────────────────────────────────────────

/**
 * Contrato de rango: garantiza que `value` está en `[min, max]`.
 *
 * @requires min <= max
 * @ensures min <= value && value <= max
 */
export function requireInRange(
  value: number,
  min: number,
  max: number,
  contract: string,
): void {
  require(
    Number.isFinite(value) && value >= min && value <= max,
    contract,
    `value ${value} fuera de rango [${min}, ${max}]`,
    { value, min, max },
  );
}

/**
 * Contrato de serie no vacía: garantiza que la serie tiene al menos `n` elementos.
 *
 * @ensures series.length >= n
 */
export function requireMinLength(
  series: readonly unknown[],
  n: number,
  contract: string,
): void {
  require(
    series.length >= n,
    contract,
    `serie tiene ${series.length} elementos, se necesitan al menos ${n}`,
    { length: series.length, required: n },
  );
}

/**
 * Contrato de finitud: garantiza que todos los valores son finitos.
 *
 * @ensures forall i in [0, series.length): Number.isFinite(series[i])
 */
export function requireAllFinite(
  series: readonly number[],
  contract: string,
): void {
  for (let i = 0; i < series.length; i++) {
    if (!Number.isFinite(series[i]!)) {
      throw new ContractViolation(
        contract,
        `valor no finito en índice ${i}: ${series[i]}`,
        { index: i, value: series[i] },
      );
    }
  }
}

// ─── Anotaciones de pureza ─────────────────────────────────────────────────────

/**
 * Anotación `#[total]` de Rattle: función pura que siempre termina.
 *
 * En TypeScript no se puede forzar esto en el tipo, pero se documenta:
 * - Sin efectos laterales (no muta, no hace I/O, no lanza).
 * - Siempre termina (no hay loops infinitos).
 * - Determinista: misma entrada → mismo resultado.
 *
 * @example
 * ```ts
 * @total
 * function suma(a: number, b: number): number {
 *   require(Number.isFinite(a) && Number.isFinite(b), "suma: inputs finite");
 *   return a + b;
 * }
 * ```
 */
export function total<T extends (...args: never[]) => unknown>(fn: T): T {
  // No-op en runtime; solo tiene valor como documentación.
  // En el futuro, se podría usar para instrumentar verificación de pureza.
  return fn;
}

// ─── Bloques de verificación ───────────────────────────────────────────────────

/**
 * Ejecuta una función verificando pre y postcondiciones.
 *
 * @param contract  - Nombre del contrato.
 * @param pre       - Precondición (se evalúa antes).
 * @param fn        - Función a ejecutar.
 * @param post      - Postcondición (se evalúa después, recibe el resultado).
 * @param context   - Contexto para depuración.
 */
export function verified<T, C extends Record<string, unknown>>(
  contract: string,
  pre: (ctx: C) => boolean,
  fn: (ctx: C) => T,
  post: (result: T, ctx: C) => boolean,
  ctx: C,
): T {
  if (VERIFY_ENABLED) {
    require(pre(ctx), contract, "precondition violated", ctx);
  }
  const result = fn(ctx);
  if (VERIFY_ENABLED) {
    ensure(post(result, ctx), contract, "postcondition violated", ctx);
  }
  return result;
}
