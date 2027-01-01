/**
 * PREDICTIVE SIGNAL CONFIDENCE SCORING
 *
 * Que hace:
 * - Predice probabilidad de éxito de una señal antes de ejecutarla
 * - Usa factores: regime de mercado, hora del día, historial del indicador, AI Indicator
 * - Combina múltiples fuentes de señal en un score 0..1
 * - No es ML entrenado (requiere datos + infraestructura) → usa heurísticas ponderadas
 *
 * Factores (pesos totales = 1.0):
 *  1. Historial del detector (winRate vs baseRate) → 30%
 *  2. AI Indicator para el contexto → 25%
 *  3. Regime filter (tendencia vs rango) → 20%
 *  4. Hora del día (historial por hora) → 15%
 *  5. Volatilidad/volumen (ratio actual vs media) → 10%
 *
 * OUTPUT: score 0..1, veredicto (alta/media/baja), factores breakdown
 */

import { supabaseAdmin } from "@/integrations/supabase/client.server";
import { leerOperacionesCerradas } from "@/lib/historial.server";
import { resumenPor, type OperacionMedida } from "@/lib/metricas";
import { evaluarDeteccion, type Vela } from "@/lib/recon-deteccion";
import { velasDeBinance } from "@/lib/velas.server";
import { puntuar, type OperacionHistorica } from "@/lib/indicators/ai-indicator";

/** Configuración de pesos y umbrales */
const PESOS = {
  historialDetector: 0.3,
  aiIndicator: 0.25,
  regimeFilter: 0.2,
  horaDia: 0.15,
  volatilidad: 0.1,
};

const UMBRAL_ALTA = 0.75; // >= 0.75 = alta confianza
const UMBRAL_MEDIA = 0.5; // >= 0.50 = media confianza
const UMBRAL_BAJA = 0.3; // < 0.30 = baja (no operar)

/** Salida del predictor */
export type PrediccionSenal = {
  score: number; // 0..1
  veredicto: "alta" | "media" | "baja";
  factores: {
    historial: number; // 0..1
    ai: number; // 0..1
    regime: number; // 0..1
    hora: number; // 0..1
    volatilidad: number; // 0..1
  };
  detalle: string; // explicación legible
  recomendacion: "entrar" | "esperar_confirmacion" | "skip";
};

/** Convierte una detección de recon en OperacionHistorica para AI Indicator */
function deteccionToOperacionHistorica(
  deteccion: {
    kind: string;
    direction: "alcista" | "bajista";
    referencePrice: number;
    detectadaEn: number;
  },
  simbolo: string,
  intervalo: string,
): OperacionHistorica {
  const fecha = new Date(deteccion.detectadaEn);
  return {
    symbol: simbolo,
    hora: `${fecha.getUTCHours().toString().padStart(2, "0")}:${fecha.getUTCMinutes().toString().padStart(2, "0")}`,
    horizonteMin: 15 * 6, // asume 6 velas de horizonte (90m en 15m)
    indicadorId: `recon_${deteccion.kind}`,
    side: deteccion.direction === "alcista" ? "buy" : "sell",
    pnl: 0, // aún no hay P&L, es una predicción
  };
}

/** Obtiene historial de un detector (kind) en un símbolo */
async function obtenerHistorialDetector(
  simbolo: string,
  kind: string,
  desde: string,
): Promise<{
  winRatePct: number | null;
  baseRatePct: number | null;
  evaluadas: number;
  ventaja: number | null;
}> {
  const db = supabaseAdmin;
  const { data: hallazgos } = await db
    .from("recon_findings")
    .select("kind, direction, hit, outcome, created_at")
    .eq("symbol", simbolo)
    .eq("kind", kind)
    .not("hit", "is", null)
    .gte("created_at", desde)
    .order("created_at", { ascending: true });

  if (!hallazgos || hallazgos.length < 5) {
    return {
      winRatePct: null,
      baseRatePct: null,
      evaluadas: hallazgos?.length ?? 0,
      ventaja: null,
    };
  }

  const evaluadas = hallazgos.filter((h) => h.hit !== null);
  const aciertos = evaluadas.filter((h) => h.hit === true).length;
  const winRatePct = evaluadas.length > 0 ? (aciertos / evaluadas.length) * 100 : null;

  // Calcular base_rate: tasa de subida del mercado en el mismo periodo (horizonte)
  // Usar velas de Binance para calcular cuántas veces subió el precio > minMovePct en el horizonte
  let baseRatePct: number | null = null;
  try {
    const velas = await velasDeBinance({
      simbolo,
      intervalo: "15m", // asume 15m, podría parametrizar
      limite: 1000,
      mercado: "spot",
    });
    const minMovePct = 0.2; // default from recon-deteccion
    let subidas = 0;
    let total = 0;
    for (let i = 0; i + 6 < velas.length; i++) {
      // horizonte 6 velas = 90m
      const inicio = velas[i]!.close;
      const final = velas[i + 6]!.close;
      if (!Number.isFinite(inicio) || inicio <= 0) continue;
      total++;
      if (((final - inicio) / inicio) * 100 >= minMovePct) subidas++;
    }
    baseRatePct = total > 0 ? (subidas / total) * 100 : null;
  } catch {
    baseRatePct = null;
  }

  const ventaja = winRatePct !== null && baseRatePct !== null ? winRatePct - baseRatePct : null;

  return { winRatePct, baseRatePct, evaluadas: evaluadas.length, ventaja };
}

/** Obtiene score de AI Indicator para el contexto */
async function obtenerScoreAI(
  simbolo: string,
  hora: string,
  horizonteMin: number,
  indicadorId: string,
  operaciones: OperacionHistorica[],
): Promise<number | null> {
  if (operaciones.length < 30) return null; // MINIMO_MUESTRAS

  const filtro = {
    symbol: simbolo,
    hora,
    horizonteMin,
    indicadorId,
  };

  return puntuar(operaciones, filtro);
}

/** Detecta regime de mercado (tendencia, rango, volatil) */
async function detectarRegime(
  simbolo: string,
  intervalo: string,
  velas: Vela[],
): Promise<{ score: number; tipo: "tendencia" | "rango" | "volatil" }> {
  if (velas.length < 30) return { score: 0.5, tipo: "rango" };

  // Calcular ATR (Average True Range) para volatilidad
  const trs: number[] = [];
  for (let i = 1; i < velas.length; i++) {
    const high = velas[i]?.high;
    const low = velas[i]?.low;
    const prevClose = velas[i - 1]?.close;
    if (high !== undefined && low !== undefined && prevClose !== undefined) {
      const tr = Math.max(high - low, Math.abs(high - prevClose), Math.abs(low - prevClose));
      trs.push(tr);
    }
  }
  const atr = trs.reduce((s, v) => s + v, 0) / (trs.length || 1);

  // Calcular ADX (simplificado) para tendencia
  const cierres = velas.map((v) => v.close);
  const cambios = cierres.slice(1).map((c, i) => Math.abs((c - cierres[i]!) / cierres[i]!) * 100);
  const tendenciaFuerte =
    cierres.length > 1 ? cambios.filter((c) => c > 0.3).length / cambios.length : 0;

  // Volatilidad: ATR / precio medio
  const precioMedio = cierres.reduce((s, v) => s + v, 0) / cierres.length;
  const volatilidad = atr / precioMedio;

  // Regime decision
  if (tendenciaFuerte > 0.3 && volatilidad < 0.02) {
    return { score: 0.8, tipo: "tendencia" };
  } else if (tendenciaFuerte < 0.1 && volatilidad > 0.03) {
    return { score: 0.2, tipo: "volatil" };
  } else {
    return { score: 0.5, tipo: "rango" };
  }
}

/** Score por hora del día (historial por hora) */
async function obtenerScoreHora(
  simbolo: string,
  hora: string,
  operaciones: OperacionHistorica[],
): Promise<number> {
  // Convert OperacionHistorica to OperacionMedida for resumenPor
  const operacionesMedida: OperacionMedida[] = operaciones.map((op) => ({
    botId: "dummy", // Not used for grouping by hour
    botName: "dummy",
    simbolo: op.symbol,
    lado: op.side === "sell" ? "sell" : "buy",
    pnl: op.pnl,
    modo: "",
    precio: 0,
    cantidad: 0,
    createdAt: "2024-01-01T" + hora, // Use the hour we're grouping by
    indicadores: [],
    motivo: null,
  }));

  const porHora = resumenPor((o) => o.createdAt.slice(11, 16), operacionesMedida);
  const grupo = porHora.find((h) => h.clave === hora);
  if (!grupo) return 0.5; // sin datos

  const winRate = grupo.winRatePct / 100;
  const profitFactor = grupo.profitFactor;
  // Combinar win rate y profit factor
  return Math.min(1, Math.max(0, winRate * 0.6 + (profitFactor > 1 ? 0.4 : profitFactor * 0.4)));
}

/** Score por volatilidad/volumen */
async function obtenerScoreVolatilidad(simbolo: string, intervalo: string): Promise<number> {
  try {
    const velas = await velasDeBinance({
      simbolo,
      intervalo,
      limite: 96, // 24h
      mercado: "spot",
    });

    const volUltima = velas[0]?.volume ?? 0;
    const volMedia =
      velas.slice(1).reduce((s, v) => s + v.volume, 0) / (velas.length > 1 ? velas.length - 1 : 1);
    const ratio = volMedia > 0 ? volUltima / volMedia : 1;

    // Ratio 1.5-3 = bueno, <1 o >5 = malo
    if (ratio >= 1.5 && ratio <= 3) return 0.8;
    if (ratio >= 1 && ratio < 1.5) return 0.6;
    if (ratio > 3 && ratio <= 5) return 0.6;
    return 0.3;
  } catch {
    return 0.5; // error -> neutral
  }
}

/**
 * Predice confianza de una señal de recon antes de inyectarla
 */
export async function predecirConfianzaSenal(
  simbolo: string,
  deteccion: {
    kind: string;
    direction: "alcista" | "bajista";
    referencePrice: number;
    detectadaEn: number;
    fuerza: number;
  },
  botId: string,
  intervalo: string = "15m",
): Promise<PrediccionSenal> {
  const ahora = new Date();
  const desde = new Date(ahora.getTime() - 90 * 24 * 60 * 60 * 1000).toISOString(); // 90 días

  // 1) Cargar operaciones históricas para AI Indicator y hora
  const { data: operacionesCrudas } = await leerOperacionesCerradas(supabaseAdmin, {
    simbolo,
    desde,
    hasta: ahora.toISOString(),
    limit: 10000,
    botId, // filtrar por bot específico para evitar ruido de otros bots
  });
  const operaciones: OperacionHistorica[] = (operacionesCrudas || []).map((op) => ({
    symbol: op.simbolo,
    hora: op.createdAt.slice(11, 16),
    horizonteMin: 15 * 6, // asume 90m horizonte
    indicadorId: op.indicadores[0] ?? "unknown",
    side: op.lado === "sell" ? "sell" : "buy",
    pnl: op.pnl,
  }));

  // 2) Cargar velas actuales para regime y volatilidad
  const velas = await velasDeBinance({
    simbolo,
    intervalo,
    limite: 100,
    mercado: "spot",
  });

  // 3) Calcular cada factor
  const factorHistorial = await obtenerHistorialDetector(simbolo, deteccion.kind, desde);
  const scoreHistorial =
    factorHistorial.ventaja !== null && factorHistorial.ventaja !== undefined
      ? Math.min(1, Math.max(0, 0.5 + factorHistorial.ventaja / 50)) // ventaja en %
      : 0.5;

  const scoreAI =
    (await obtenerScoreAI(
      simbolo,
      new Date(deteccion.detectadaEn).getUTCHours().toString().padStart(2, "0") + ":00",
      15 * 6,
      `recon_${deteccion.kind}`,
      operaciones,
    )) ?? 0.5;

  const regime = await detectarRegime(simbolo, intervalo, velas);
  const scoreRegime = regime.score;

  const hora = new Date(deteccion.detectadaEn).getUTCHours().toString().padStart(2, "0") + ":00";
  const scoreHora = await obtenerScoreHora(simbolo, hora, operaciones);

  const scoreVolatilidad = await obtenerScoreVolatilidad(simbolo, intervalo);

  // 4) Combinar con pesos
  const scoreTotal =
    scoreHistorial * PESOS.historialDetector +
    scoreAI * PESOS.aiIndicator +
    scoreRegime * PESOS.regimeFilter +
    scoreHora * PESOS.horaDia +
    scoreVolatilidad * PESOS.volatilidad;

  // 5) Veredicto y recomendación
  let veredicto: "alta" | "media" | "baja";
  let recomendacion: "entrar" | "esperar_confirmacion" | "skip";

  if (scoreTotal >= UMBRAL_ALTA) {
    veredicto = "alta";
    recomendacion = "entrar";
  } else if (scoreTotal >= UMBRAL_MEDIA) {
    veredicto = "media";
    recomendacion = "esperar_confirmacion";
  } else {
    veredicto = "baja";
    recomendacion = "skip";
  }

  // 6) Detalle legible
  const detalle = `
Historial detector: ${scoreHistorial.toFixed(2)} (ventaja ${factorHistorial.ventaja?.toFixed(1) ?? "sin datos"}%)
AI Indicator: ${scoreAI.toFixed(2)}
Regime: ${regime.tipo} (${scoreRegime.toFixed(2)})
Hora ${hora}: ${scoreHora.toFixed(2)}
Volatilidad: ${scoreVolatilidad.toFixed(2)}
`;

  return {
    score: Math.min(1, Math.max(0, scoreTotal)),
    veredicto,
    factores: {
      historial: scoreHistorial,
      ai: scoreAI,
      regime: scoreRegime,
      hora: scoreHora,
      volatilidad: scoreVolatilidad,
    },
    detalle: detalle.trim(),
    recomendacion,
  };
}

/** Limpia embeddings viejos (job de mantenimiento) */
export async function limpiarEmbeddingsViejos(dias: number = 180): Promise<{ eliminados: number }> {
  const db = supabaseAdmin;
  const desde = new Date(Date.now() - dias * 24 * 60 * 60 * 1000).toISOString();

  const { data, error } = await (db as any)
    .from("trade_embeddings")
    .delete()
    .lt("created_at", desde);

  if (error) throw error;
  return { eliminados: data?.length ?? 0 };
}
