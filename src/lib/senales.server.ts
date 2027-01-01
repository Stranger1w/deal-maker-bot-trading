/**
 * TABLERO DE SENALES: el mismo motor, mirando el ultimo tramo del mercado.
 *
 * QUE HACE
 * Descarga las velas reales de Binance, construye la MISMA serie que usa el
 * motor en vivo (solo velas cerradas) y pregunta a cada indicador su señal
 * AHORA. Luego combina las señales con un umbral de consenso.
 *
 * QUE NO HACE
 * No promete acierto. Una señal es una lectura del contexto, no una
 * predicción: el motor puede equivocarse y el stop loss existe por algo.
 * La UI lo dice con todas las letras.
 */

import { serieDesde } from "./backtest/engine";
import { buscarIndicador, combinarSenalesConUmbral } from "./indicators";
import type { SignalDirection } from "./indicators/types";
import { medirCatalogo, type FilaCatalogo } from "./catalogo.server";
import {
  acuerdoPctDe,
  consensoConBase,
  nivelesDe,
  sesgoDe,
  ventanaDe,
  type NivelesSenal,
  type SesgoMercado,
} from "./senales";
import { INTERVALOS_MS, velasDeBinance } from "./velas.server";
import type { Vela } from "./backtest/types";

export const INDICADORES_TABLERO = [
  "close_price",
  "ema_cruzamiento",
  "macd",
  "rsi",
  "bollinger",
  "stochastic",
  "cci",
] as const;

export type { SesgoMercado };

export type SenalIndicador = {
  id: string;
  nombre: string;
  tipo: "tendencia" | "reversion";
  direccion: SignalDirection;
  /**
   * Lo que este indicador hizo de verdad en el MISMO tramo (catálogo medido):
   * operaciones, win rate y retorno. null = no abrió ninguna operación.
   */
  medido: {
    operaciones: number;
    winRatePct: number | null;
    retornoPct: number | null;
  } | null;
};

export type SenalPar = {
  simbolo: string;
  precio: number;
  cambio24hPct: number | null;
  velas: number;
  desde: string;
  hasta: string;
  indicadores: SenalIndicador[];
  /** Consenso con el umbral pedido. null = los indicadores no se ponen de acuerdo. */
  consenso: SignalDirection;
  /** Porcentaje de indicadores con opinión que apuntan al lado mayoritario. */
  acuerdoPct: number | null;
  compras: number;
  ventas: number;
  sinSenal: number;
  /**
   * Contexto del mercado, aunque no haya señal de cruce: las EMAs 12/26
   * separadas indican tendencia. Una señal de cruce es un EVENTO; el sesgo
   * es el ESTADO. Se muestran los dos para no confundirlos.
   */
  sesgo: SesgoMercado;
  /** Separación entre la EMA rápida y la lenta, en porcentaje. */
  separacionPct: number | null;
  /** Apertura de la vela siguiente: cuando se podría entrar. */
  entradaEn: string | null;
  /** Cierre de esa vela: si no se entró, la lectura caducó. */
  caducaEn: string | null;
  /** Stop y objetivo de referencia (2 % / 4 %, como el catálogo). */
  niveles: NivelesSenal | null;
  /** Tramo con el que se midió el acierto de cada indicador. */
  medicion: { velas: number; desde: string; hasta: string } | null;
  /** El par no se pudo leer (sin datos, error de red...). */
  error: string | null;
};

export type TableroSenales = {
  intervalo: string;
  umbral: number;
  medidoEn: string;
  pares: SenalPar[];
  avisos: string[];
};

function soloCerradas(velas: Vela[]): Vela[] {
  return velas.slice(0, -1);
}

function cambioEnPeriodo(velas: Vela[], intervalo: string): number | null {
  const ms = INTERVALOS_MS[intervalo];
  if (!ms || velas.length < 2) return null;
  const objetivo = velas[velas.length - 1]!.time - 24 * 60 * 60 * 1000;
  // Busca la vela cerrada mas cercana a hace 24 h.
  let referencia: Vela | null = null;
  for (let i = velas.length - 1; i >= 0; i--) {
    if (velas[i]!.time <= objetivo) {
      referencia = velas[i]!;
      break;
    }
  }
  if (!referencia) return null;
  const ultimo = velas[velas.length - 1]!.close;
  if (!(referencia.close > 0)) return null;
  return Number((((ultimo - referencia.close) / referencia.close) * 100).toFixed(2));
}

export async function leerSenales(args: {
  simbolos: string[];
  intervalo: string;
  umbral: number;
}): Promise<TableroSenales> {
  const intervalo = args.intervalo;
  const umbral = Math.min(Math.max(args.umbral, 0.5), 1);
  const simbolos = args.simbolos
    .map((s) => s.trim().toUpperCase())
    .filter(Boolean)
    .slice(0, 8);

  const indicadores = INDICADORES_TABLERO.map((id) => buscarIndicador(id)).filter(
    (i): i is NonNullable<ReturnType<typeof buscarIndicador>> => i !== null,
  );

  const pares = await Promise.all(
    simbolos.map(async (simbolo): Promise<SenalPar> => {
      const vacio: SenalPar = {
        simbolo,
        precio: 0,
        cambio24hPct: null,
        velas: 0,
        desde: "",
        hasta: "",
        indicadores: [],
        consenso: null,
        acuerdoPct: null,
        compras: 0,
        ventas: 0,
        sinSenal: 0,
        sesgo: "lateral",
        separacionPct: null,
        entradaEn: null,
        caducaEn: null,
        niveles: null,
        medicion: null,
        error: null,
      };

      let velas: Vela[] = [];
      try {
        velas = soloCerradas(
          await velasDeBinance({ simbolo, intervalo, limite: 300, mercado: "spot" }),
        );
      } catch {
        return { ...vacio, error: "No se pudieron descargar las velas de Binance." };
      }

      if (velas.length < 50) {
        return {
          ...vacio,
          velas: velas.length,
          error: `Solo hay ${velas.length} velas cerradas: no alcanza para leer los indicadores.`,
        };
      }

      const serie = serieDesde(velas, velas.length - 1);

      // Lo que cada indicador hizo de verdad en este mismo tramo. Se miden con
      // las velas que ya estan en memoria: no se vuelve a pedir nada.
      const medidoPorId = new Map<string, FilaCatalogo>();
      let medicion: SenalPar["medicion"] = null;
      try {
        const r = await medirCatalogo({
          simbolo,
          intervalo,
          limite: Math.max(velas.length, 200),
          velas,
        });
        for (const fila of r.filas) medidoPorId.set(fila.id, fila);
        if (r.velas > 0) {
          medicion = { velas: r.velas, desde: r.desde, hasta: r.hasta };
        }
      } catch {
        // Sin medicion la ficha sigue siendo valida: solo no ensena aciertos.
        medicion = null;
      }

      const leidas: SenalIndicador[] = indicadores.map((def) => {
        const fila = medidoPorId.get(def.id);
        return {
          id: def.id,
          nombre: def.nombre,
          tipo: def.tipo === "tendencia" ? "tendencia" : "reversion",
          direccion: def.signal(serie, {}),
          medido:
            fila && fila.operaciones > 0
              ? {
                  operaciones: fila.operaciones,
                  winRatePct: fila.winRatePct,
                  retornoPct: fila.retornoPct,
                }
              : null,
        };
      });

      const compras = leidas.filter((s) => s.direccion === "buy").length;
      const ventas = leidas.filter((s) => s.direccion === "sell").length;
      const sinSenal = leidas.filter((s) => s.direccion === null).length;
      // Un solo indicador hablando no es consenso: es una voz. El umbral se
      // calcula sobre los que opinan, asi que con una sola opinion "66 %" se
      // cumpliria solo. `consensoConBase` exige una base minima.
      const consensoBruto = combinarSenalesConUmbral(
        leidas.map((s) => s.direccion),
        umbral,
      );
      const consenso = consensoConBase(consensoBruto, compras, ventas);
      const acuerdoPct = acuerdoPctDe(compras, ventas);
      const { sesgo, separacionPct } = sesgoDe(serie.closes);

      const ultimaVela = velas[velas.length - 1]!;
      const precio = ultimaVela.close;
      const ventana = ventanaDe(ultimaVela.time, INTERVALOS_MS[intervalo] ?? 0);

      return {
        simbolo,
        precio,
        cambio24hPct: cambioEnPeriodo(velas, intervalo),
        velas: velas.length,
        desde: new Date(velas[0]!.time).toISOString(),
        hasta: new Date(ultimaVela.time).toISOString(),
        indicadores: leidas,
        consenso,
        acuerdoPct,
        compras,
        ventas,
        sinSenal,
        sesgo,
        separacionPct,
        entradaEn: ventana ? new Date(ventana.entradaMs).toISOString() : null,
        caducaEn: ventana ? new Date(ventana.caducaMs).toISOString() : null,
        niveles: consenso ? nivelesDe(precio, consenso) : null,
        medicion,
        error: null,
      };
    }),
  );

  return {
    intervalo,
    umbral,
    medidoEn: new Date().toISOString(),
    pares,
    avisos: [
      "Esto no es una promesa de acierto: es lo que dicen los indicadores en la última vela cerrada.",
      "Un consenso alto solo significa que los indicadores coinciden, no que vayan a acertar. El stop loss sigue siendo obligatorio.",
      "Un consenso necesita al menos dos indicadores con opinión y un lado mayoritario: una sola voz no es consenso y un empate tampoco.",
      "La ficha marca la hora de entrada (apertura de la vela siguiente) y la caducidad (su cierre): si no entras en esa vela, la lectura ya es vieja.",
      "El stop (2 %) y el objetivo (4 %) son niveles de referencia con los mismos parámetros que mide el catálogo. La app no coloca ninguna orden.",
      "El «acierto medido» de cada indicador sale de probarlo con velas reales de ese mismo tramo: es EN MUESTRA y dice lo que pasó, no lo que va a pasar.",
      "Los indicadores de traders (posicionamiento y flujo) no se incluyen aquí porque necesitan series auxiliares de futuros.",
    ],
  };
}
