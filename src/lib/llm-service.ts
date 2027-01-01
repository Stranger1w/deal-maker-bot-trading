/**
 * LLM SERVICE — FreeLLMAPI local gateway (http://127.0.0.1:31415)
 *
 * Que hace:
 * - Envía prompts al gateway FreeLLMAPI corriendo localmente (gratis, sin coste)
 * - Usa formato OpenAI-compatible (chat completions)
 * - Fallback automático a Gemini si el gateway local no está disponible
 * - Cachea respuestas por clave para evitar llamadas duplicadas
 *
 * CONFIGURACIÓN:
 * 1. Inicia el gateway: npx freellmapi launch
 * 2. (Opcional) modelo por defecto en .env: FREELLMAPI_MODEL=claude-3-5-sonnet-20241022
 *
 * Fallback Gemini (si el gateway local está caído):
 * - Obtén tu API key gratis en: https://aistudio.google.com/apikey
 * - Añade al .env: GEMINI_API_KEY=AIza...
 */
import type { CoachInforme } from "./coach";
import { resumenPor, type OperacionMedida } from "./metricas";

// Cache simple en memoria — evita llamar al mismo LLM dos veces con el mismo prompt
const cache = new Map<string, string>();

// ── FreeLLMAPI local gateway ──────────────────────────────────────────────────
const FREELLMAPI_URL =
  (process.env["FREELLMAPI_URL"] as string | undefined) ?? "http://127.0.0.1:31415";
const FREELLMAPI_MODEL =
  (process.env["FREELLMAPI_MODEL"] as string | undefined) ?? "claude-3-5-sonnet-20241022";
const FREELLMAPI_API_KEY =
  (process.env["FREELLMAPI_API_KEY"] as string | undefined) ?? "freellmapi";

// ── Gemini fallback ───────────────────────────────────────────────────────────
const GEMINI_MODEL = (process.env["GEMINI_MODEL"] as string | undefined) ?? "gemini-2.0-flash-exp";
const GEMINI_API_BASE = "https://generativelanguage.googleapis.com/v1beta/models";

/**
 * Llama al gateway FreeLLMAPI local (OpenAI-compatible).
 * Requiere que `npx freellmapi launch` esté corriendo.
 */
async function llamarFreeLLMAPI(
  prompt: string,
  temperature: number,
  maxTokens: number,
): Promise<string> {
  const url = `${FREELLMAPI_URL}/v1/chat/completions`;

  const res = await fetch(url, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${FREELLMAPI_API_KEY}`,
    },
    body: JSON.stringify({
      model: FREELLMAPI_MODEL,
      messages: [{ role: "user", content: prompt }],
      temperature,
      max_tokens: maxTokens,
      stream: false,
    }),
    signal: AbortSignal.timeout(30_000),
  });

  if (!res.ok) {
    const errText = await res.text();
    throw new Error(`FreeLLMAPI error ${res.status}: ${errText}`);
  }

  const json = (await res.json()) as {
    choices?: { message?: { content?: string } }[];
  };

  return json.choices?.[0]?.message?.content ?? "";
}

/**
 * Fallback: llama a Gemini si el gateway local no está disponible.
 */
async function llamarGeminiFallback(
  prompt: string,
  temperature: number,
  maxTokens: number,
): Promise<string> {
  const apiKey = process.env["GEMINI_API_KEY"];
  if (!apiKey) {
    console.warn(
      "[LLM] Fallback Gemini: GEMINI_API_KEY no configurada. Obtén una en https://aistudio.google.com/apikey",
    );
    return "";
  }

  const url = `${GEMINI_API_BASE}/${GEMINI_MODEL}:generateContent?key=${apiKey}`;
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      contents: [{ parts: [{ text: prompt }] }],
      generationConfig: { temperature, maxOutputTokens: maxTokens },
    }),
    signal: AbortSignal.timeout(30_000),
  });

  if (!res.ok) {
    const errText = await res.text();
    throw new Error(`Gemini fallback error ${res.status}: ${errText}`);
  }

  const json = (await res.json()) as {
    candidates?: { content?: { parts?: { text?: string }[] } }[];
  };

  return json.candidates?.[0]?.content?.parts?.[0]?.text ?? "";
}

/**
 * Llama al LLM con un prompt estructurado.
 * Intenta FreeLLMAPI local primero; si falla, usa Gemini como fallback.
 *
 * @param prompt   Prompt en formato instrucción + contexto
 * @param _provider Ignorado (compatibilidad con versiones anteriores)
 * @param temperature 0.0–1.0
 * @param maxTokens límite de tokens de salida
 */
export async function llamarLLM(
  prompt: string,
  _provider = "freellmapi",
  temperature = 0.2,
  maxTokens = 1000,
): Promise<string> {
  if (!prompt || prompt.trim() === "") {
    throw new Error("Prompt cannot be empty");
  }

  const cacheKey = `local:${prompt}`;
  const cached = cache.get(cacheKey);
  if (cached) return cached;

  // En modo test devolvemos un stub para no bloquear tests
  if (process.env["NODE_ENV"] === "test") {
    const stub = `[LLM stub] Prompt length: ${prompt.length}`;
    cache.set(cacheKey, stub);
    return stub;
  }

  // 1️⃣ Intentar FreeLLMAPI local (127.0.0.1:31415)
  try {
    const text = await llamarFreeLLMAPI(prompt, temperature, maxTokens);
    if (text.trim()) {
      cache.set(cacheKey, text);
      return text;
    }
  } catch (err) {
    console.warn(
      "[LLM] FreeLLMAPI local no disponible, usando Gemini como fallback:",
      (err as Error).message,
    );
  }

  // 2️⃣ Fallback: Gemini API
  try {
    const text = await llamarGeminiFallback(prompt, temperature, maxTokens);
    if (text.trim()) {
      cache.set(cacheKey, text);
      return text;
    }
  } catch (err) {
    console.error("[LLM] Gemini fallback también falló:", err);
  }

  return "";
}

// ── Funciones de alto nivel (sin cambios de interfaz) ─────────────────────────

/**
 * Genera explicación en lenguaje natural del diagnóstico del coach.
 */
export async function explicarDiagnosticoCoach(informe: CoachInforme): Promise<string> {
  const { veredicto, titular, hallazgos, acciones, muestra } = informe;

  const prompt = `
Eres un coach de trading honesto y directo. Explica en español, con tono profesional pero accesible, el diagnóstico del historial de operaciones de un bot de trading.

DATOS DEL DIAGNÓSTICO:
- Veredicto: ${veredicto}
- Muestra: ${muestra.operaciones} operaciones (${muestra.suficiente ? "suficiente" : "INSUFICIENTE"})
- Titular: ${titular}

HALLAZGOS DETALLADOS:
${hallazgos.map((h) => `- ${h.titulo}: ${h.detalle} (tono: ${h.tono})`).join("\n")}

ACCIONES RECOMENDADAS:
${acciones.map((a) => `- ${a}`).join("\n")}

INSTRUCCIONES:
1. Explica el veredicto en 2-3 frases claras
2. Si la muestra es insuficiente, di que el ruido estadístico es alto
3. Si hay ventaja (profit factor > 1.2), explica por qué es real y qué riesgos hay
4. Si pierde, explica qué está fallando (costes, win rate bajo, drawdown alto)
5. Da las 3 acciones más importantes en orden de prioridad
6. NO inventes datos, NO prometas el futuro, NO des consejos financieros
7. Mantén tono humano, empático, directo

Responde en español, máximo 400 palabras.
`;

  return (await llamarLLM(prompt, "freellmapi", 0.3, 800)).trim();
}

/**
 * Genera explicación de una señal específica (recon, indicador, etc.)
 */
export async function explicarSenal(
  simbolo: string,
  indicador: string,
  direccion: "alcista" | "bajista",
  confianza: number,
  contexto: {
    hora: string;
    horizonte: number;
    fuerza: number;
    winRateHistorico: number | null;
    baseRate: number | null;
  },
): Promise<string> {
  const prompt = `
Explica en español, como un trader senior, por qué esta señal merece atención:

SÍMBOLO: ${simbolo}
INDICADOR: ${indicador}
DIRECCIÓN: ${direccion}
CONFIANZA: ${Math.round(confianza * 100)}%
HORA: ${contexto.hora} UTC
HORIZONTE: ${contexto.horizonte} velas
FUERZA DEL DETECTOR: ${contexto.fuerza}
WIN RATE HISTÓRICO: ${contexto.winRateHistorico?.toFixed(1) ?? "sin datos"}%
BASE RATE (azar): ${contexto.baseRate?.toFixed(1) ?? "sin datos"}%

Estructura la respuesta:
1. QUÉ PASÓ: Descripción breve del patrón detectado
2. POR QUÉ IMPORTA: Contexto de mercado, hora del día, historial del indicador
3. RIESGOS: Qué puede fallar (volatilidad, news, regime change)
4. ACCIÓN: Qué hacer (entrar, esperar confirmación, skip)
5. PROBABILIDAD REAL: "Tiene X% de probabilidad de funcionar (basado en histórico + base rate)"

Máximo 200 palabras. Tono profesional, directo, sin florituras.
`;

  return await llamarLLM(prompt, "freellmapi", 0.2, 500);
}

/**
 * Genera reporte semanal de performance
 */
export async function generarReporteSemanal(
  operaciones: OperacionMedida[],
  resumenPorPar: ReturnType<typeof resumenPor>,
  resumenPorHora: ReturnType<typeof resumenPor>,
): Promise<string> {
  const textoOperaciones = operaciones
    .map(
      (o) => `${o.simbolo} ${o.lado} ${o.pnl > 0 ? "+" : ""}${o.pnl.toFixed(2)} ${o.motivo ?? ""}`,
    )
    .slice(0, 20)
    .join("\n");

  const prompt = `
Eres un analista de trading. Genera un reporte semanal en español, estilo newsletter profesional.

OPERACIONES SEMANA (últimas 20):
${textoOperaciones}

RESUMEN POR PAR:
${resumenPorPar.map((r) => `${r.clave}: ${r.operaciones} ops, ${r.pnlNeto.toFixed(2)} P&L, ${r.winRatePct}% win rate, ${r.profitFactor.toFixed(2)} PF`).join("\n")}

RESUMEN POR HORA (UTC):
${resumenPorHora.map((r) => `${r.clave}:00 - ${r.operaciones} ops, ${r.pnlNeto.toFixed(2)} P&L, ${r.winRatePct}% win rate`).join("\n")}

Incluye:
1. Resumen ejecutivo (2 frases)
2. Análisis por par (qué funcionó, qué no)
3. Análisis por hora (mejores/peores ventanas)
4. Top 3 aprendizajes de la semana
5. Próximos pasos (qué cambiar, qué mantener)

Máximo 500 palabras. Tono: analista senior, directo, sin hype.
`;

  return (await llamarLLM(prompt, "freellmapi", 0.3, 800)).trim();
}

/**
 * Genera explicación de una oportunidad de inversión detectada por recon
 */
export async function explicarOportunidad(
  simbolo: string,
  oportunidad: {
    kind: string;
    direction: "alcista" | "bajista";
    entry: number;
    target: number;
    stop: number;
    confidence: number;
    riskReward: number;
    fuerza: number;
    reason: string;
    tiempo: string;
  },
): Promise<string> {
  const riesgoPct = Math.abs((oportunidad.entry - oportunidad.stop) / oportunidad.entry) * 100;
  const beneficioPct = Math.abs((oportunidad.target - oportunidad.entry) / oportunidad.entry) * 100;

  const prompt = `
Eres un analista de trading senior. Explica en español, con tono profesional y directo, por qué esta es una oportunidad de inversión realista con gestión de riesgo.

OPORTUNIDAD DETECTADA:
- Símbolo: ${simbolo}
- Tipo: ${oportunidad.kind}
- Dirección: ${oportunidad.direction}
- Entrada: ${oportunidad.entry}
- Target: ${oportunidad.target} (+${beneficioPct.toFixed(1)}%)
- Stop: ${oportunidad.stop} (-${riesgoPct.toFixed(1)}%)
- Confianza: ${Math.round(oportunidad.confidence * 100)}%
- Riesgo/Beneficio: 1:${oportunidad.riskReward}
- Fuerza de señal: ${Math.round(oportunidad.fuerza * 100)}%
- Razón técnica: ${oportunidad.reason}
- Tiempo de detección: ${oportunidad.tiempo}

Estructura la explicación:
1. QUÉ ES: Descripción clara del patrón y por qué merece atención
2. CONTEXTO: Hora del día, volatilidad, régimen de mercado, alineación con tendencia
3. GESTIÓN DE RIESGO: Por qué el stop y target están donde están
4. PROBABILIDAD REAL: "Con base en histórico + base rate, tiene X% de probabilidad de éxito"
5. FACTORES DE RIESGO: Qué puede fallar (news, volatilidad, regime change, liquidez)
6. ACCIÓN RECOMENDADA: Entrar ahora, esperar confirmación, skip, o reducir tamaño
7. HORARIO DE SALIDA: Sugerencia de tiempo máximo en posición

Máximo 300 palabras. Tono: analista senior, honesto, sin hype. No prometas ganancias.
  `;

  return (await llamarLLM(prompt, "freellmapi", 0.2, 700)).trim();
}
