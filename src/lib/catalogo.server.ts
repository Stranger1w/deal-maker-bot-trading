/**
 * CATALOGO DE CONFIGURACIONES MEDIDAS (el "Catalogador" de esta app).
 *
 * QUE HACE
 * Coge las velas REALES de Binance de un par y un intervalo, y mide cada
 * indicador POR SEPARADO con el mismo motor de backtest que usa el bot en
 * vivo: mismos costes, mismo stop, mismo take profit, mismo tamano.
 *
 * PARA QUE SIRVE
 * Para ver que configuración se defendió mejor en ese periodo y cual no.
 * Es el equivalente honesto a un catálogo de patrones: no promete un 85 %
 * de acierto, ensena el win rate que salio de verdad, cuantas operaciones
 * hubo y si superó a comprar y mantener.
 *
 * LO QUE NO HACE
 * No elige por ti ni dice que vaya a repetirse. La medición es EN MUESTRA
 * (sobre el mismo tramo con el que se elige), asi que sirve para descartar,
 * no para prometer.
 */

import { ejecutarBacktest } from "./backtest/engine";
import type { ConfigBacktest, Vela } from "./backtest/types";
import { INDICADORES } from "./indicators";
import { velasDeBinance } from "./velas.server";

/** Indicadores que necesitan datos auxiliares (traders, otros mercados). */
const REQUIEREN_AUX = new Set(["top_traders", "taker_flow", "precio_justo"]);

/** Operaciones minimas para que un win rate signifique algo. */
const MIN_OPERACIONES = 10;

export type VeredictoCatalogo = "sin_datos" | "pocas_operaciones" | "sin_ventaja" | "candidato";

export type FilaCatalogo = {
  id: string;
  nombre: string;
  tipo: "tendencia" | "reversion";
  descripcion: string;
  operaciones: number;
  retornoPct: number | null;
  winRatePct: number | null;
  profitFactor: number | null;
  drawdownPct: number | null;
  benchmarkPct: number;
  superaBenchmark: boolean | null;
  veredicto: VeredictoCatalogo;
  motivo: string | null;
};

export type CatalogoMedido = {
  simbolo: string;
  intervalo: string;
  velas: number;
  desde: string;
  hasta: string;
  /** Retorno de comprar y mantener en el mismo tramo (sin costes). */
  benchmarkPct: number;
  filas: FilaCatalogo[];
  avisos: string[];
};

export type CatalogoSinDatos = {
  simbolo: string;
  intervalo: string;
  velas: number;
  desde: "";
  hasta: "";
  benchmarkPct: null;
  filas: [];
  avisos: string[];
  motivo: string;
};

export type ResultadoCatalogo = CatalogoMedido | CatalogoSinDatos;

/** Cierra las velas en curso: solo se mide con velas terminadas. */
function soloCerradas(velas: Vela[]): Vela[] {
  return velas.slice(0, -1);
}

export async function medirCatalogo(args: {
  simbolo: string;
  intervalo: string;
  limite: number;
  capital?: number;
  stopLossPct?: number;
  takeProfitPct?: number;
  /**
   * Velas ya descargadas (y ya cerradas). Sirve para medir sin volver a pedir
   * lo mismo a Binance cuando otra pantalla acaba de bajarlas: el tablero de
   * señales mide con las mismas velas con las que acaba de leer el mercado.
   */
  velas?: readonly Vela[];
}): Promise<ResultadoCatalogo> {
  const simbolo = args.simbolo.trim().toUpperCase();
  const intervalo = args.intervalo;
  const limite = Math.min(Math.max(args.limite, 200), 1000);

  let velas: Vela[] = [];
  if (args.velas && args.velas.length > 0) {
    velas = args.velas.slice();
  } else {
    try {
      velas = soloCerradas(await velasDeBinance({ simbolo, intervalo, limite, mercado: "spot" }));
    } catch {
      velas = [];
    }
  }

  if (velas.length < 60) {
    return {
      simbolo,
      intervalo,
      velas: velas.length,
      desde: "",
      hasta: "",
      benchmarkPct: null,
      filas: [],
      avisos: [],
      motivo:
        `No hay velas suficientes de ${simbolo} en ${intervalo} (${velas.length}). ` +
        "Sin datos no se inventa ningún resultado: prueba otro par u otro intervalo, o vuelve a intentarlo.",
    };
  }

  const desde = new Date(velas[0]!.time).toISOString();
  const hasta = new Date(velas[velas.length - 1]!.time).toISOString();
  const precioInicial = velas[0]!.close;
  const precioFinal = velas[velas.length - 1]!.close;
  const benchmarkPct = Number((((precioFinal - precioInicial) / precioInicial) * 100).toFixed(2));

  const config: ConfigBacktest = {
    capitalInicial: args.capital && args.capital > 0 ? args.capital : 1000,
    fraccionPorOperacion: 0.02,
    stopLossPct: args.stopLossPct && args.stopLossPct > 0 ? args.stopLossPct : 2,
    takeProfitPct: args.takeProfitPct && args.takeProfitPct > 0 ? args.takeProfitPct : 4,
    costes: { comision: 0.001, slippage: 0.0005, descuentoBnb: 0 },
    reglas: { stepSize: 0.00001, minQty: 0, minNotional: 5 },
    indicadores: [],
  };

  const medibles = INDICADORES.filter((i) => i.tipo !== "filtro" && !REQUIEREN_AUX.has(i.id));
  const filas: FilaCatalogo[] = [];

  for (const indicador of medibles) {
    const base: FilaCatalogo = {
      id: indicador.id,
      nombre: indicador.nombre,
      tipo: indicador.tipo === "tendencia" ? "tendencia" : "reversion",
      descripcion: indicador.descripcionCorta,
      operaciones: 0,
      retornoPct: null,
      winRatePct: null,
      profitFactor: null,
      drawdownPct: null,
      benchmarkPct,
      superaBenchmark: null,
      veredicto: "sin_datos",
      motivo: null,
    };

    try {
      const r = ejecutarBacktest(velas, { ...config, indicadores: [indicador.id] }, { simbolo });
      const m = r.metricas;

      if (!m.operaciones) {
        filas.push({
          ...base,
          veredicto: "sin_datos",
          motivo:
            "Este indicador no abrió ninguna operación en el periodo con estos parámetros. " +
            "No es que sea malo: es que no hubo señal.",
        });
        continue;
      }

      const retornoPct = Number(m.retornoNetoPct.toFixed(2));
      const winRatePct = Number(m.winRatePct.toFixed(1));
      const profitFactor = Number.isFinite(m.profitFactor)
        ? Number(m.profitFactor.toFixed(2))
        : null;
      const drawdownPct = Number(m.maxDrawdownPct.toFixed(2));
      const superaBenchmark = retornoPct > benchmarkPct;

      let veredicto: VeredictoCatalogo = "sin_ventaja";
      let motivo: string | null = null;
      if (m.operaciones < MIN_OPERACIONES) {
        veredicto = "pocas_operaciones";
        motivo = `Solo ${m.operaciones} operaciones: el win rate todavía no significa nada.`;
      } else if (retornoPct > 0 && superaBenchmark) {
        veredicto = "candidato";
        motivo =
          "En este periodo ganó dinero y superó a comprar y mantener. " +
          "Es un candidato, no una garantía: se midió en el mismo tramo con el que se elige.";
      } else if (retornoPct > 0 && !superaBenchmark) {
        veredicto = "sin_ventaja";
        motivo = "Ganó dinero, pero menos que comprar y mantener: no aportó ventaja.";
      } else {
        veredicto = "sin_ventaja";
        motivo = "Perdió dinero después de costes en este periodo.";
      }

      filas.push({
        ...base,
        operaciones: m.operaciones,
        retornoPct,
        winRatePct,
        profitFactor,
        drawdownPct,
        superaBenchmark,
        veredicto,
        motivo,
      });
    } catch {
      filas.push({
        ...base,
        veredicto: "sin_datos",
        motivo: "No se pudo medir este indicador con los datos disponibles.",
      });
    }
  }

  const orden: Record<VeredictoCatalogo, number> = {
    candidato: 0,
    sin_ventaja: 1,
    pocas_operaciones: 2,
    sin_datos: 3,
  };
  filas.sort((a, b) => {
    const porVeredicto = orden[a.veredicto] - orden[b.veredicto];
    if (porVeredicto !== 0) return porVeredicto;
    return (b.retornoPct ?? -999) - (a.retornoPct ?? -999);
  });

  const avisos = [
    "Medición EN MUESTRA: se elige la mejor configuración mirando el mismo tramo que se mide. " +
      "Sirve para descartar, no para prometer resultados futuros.",
    "Ningún indicador se probó con datos de traders (posicionamiento y flujo): Binance solo guarda ~30 días y no cubren este periodo.",
    `Comprar y mantener en este tramo: ${benchmarkPct > 0 ? "+" : ""}${benchmarkPct} %.`,
  ];

  return {
    simbolo,
    intervalo,
    velas: velas.length,
    desde,
    hasta,
    benchmarkPct,
    filas,
    avisos,
  };
}
