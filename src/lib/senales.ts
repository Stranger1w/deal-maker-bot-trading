/**
 * Helpers PUROS del tablero de señales.
 *
 * Viven fuera de `senales.server.ts` porque no tocan red ni base de datos:
 * solo miran cierres. Asi se pueden probar sin descargar velas y el dia que
 * cambie la regla hay un test que dice si sigue siendo honesta.
 *
 * La idea que protegen: una señal de cruce es un EVENTO y el sesgo es el
 * ESTADO del mercado. Y un consenso con una sola voz no es consenso.
 */

import type { SignalDirection } from "./indicators/types";

export type SesgoMercado = "alcista" | "bajista" | "lateral";

/** Voces minimas para hablar de consenso (una sola es una opinion, no acuerdo). */
export const MIN_OPINIONES_CONSENSO = 2;

/** Separacion minima entre EMAs (en %) para llamarlo tendencia y no ruido. */
export const UMBRAL_SESGO_PCT = 0.15;

/** Ultima EMA de una serie de cierres (misma formula que el indicador). */
export function emaUltima(cierres: readonly number[], periodo: number): number | null {
  if (periodo < 1 || cierres.length < periodo) return null;
  const k = 2 / (periodo + 1);
  let valor = cierres[0]!;
  for (let i = 1; i < cierres.length; i++) valor = cierres[i]! * k + valor * (1 - k);
  return valor;
}

/**
 * Sesgo del mercado (estado), no senal (evento): compara la EMA 12 con la 26.
 * Devuelve tambien la separacion en % para que la UI pueda ensenarla.
 */
export function sesgoDe(cierres: readonly number[]): {
  sesgo: SesgoMercado;
  separacionPct: number | null;
} {
  const rapida = emaUltima(cierres, 12);
  const lenta = emaUltima(cierres, 26);
  if (rapida === null || lenta === null || lenta <= 0) {
    return { sesgo: "lateral", separacionPct: null };
  }
  const separacion = ((rapida - lenta) / lenta) * 100;
  const sesgo: SesgoMercado =
    separacion > UMBRAL_SESGO_PCT
      ? "alcista"
      : separacion < -UMBRAL_SESGO_PCT
        ? "bajista"
        : "lateral";
  return { sesgo, separacionPct: Number(separacion.toFixed(2)) };
}

/**
 * Aplica la base minima al consenso que devuelve `combinarSenalesConUmbral`.
 *
 * El umbral se calcula sobre los indicadores que OPINAN, asi que con una sola
 * opinion "66 %" se cumpliria solo y la app diria «Comprar» cuando en realidad
 * hablaba un indicador de siete. Eso es exactamente el tipo de promesa vacia
 * que este panel evita, asi que se anula.
 */
export function consensoConBase(
  bruto: SignalDirection,
  compras: number,
  ventas: number,
): SignalDirection {
  if (compras + ventas < MIN_OPINIONES_CONSENSO) return null;
  // Un empate no es consenso: si la mitad opina una cosa y la otra mitad la
  // contraria, no hay lado mayoritario. Sin esto, con 50 % de umbral la app
  // decia "Comprar" con una compra y una venta.
  if (compras === ventas) return null;
  return bruto;
}

/** Porcentaje de las voces que apuntan al lado mayoritario (null si no hay base). */
export function acuerdoPctDe(compras: number, ventas: number): number | null {
  const conOpinion = compras + ventas;
  if (conOpinion < MIN_OPINIONES_CONSENSO) return null;
  return Number(((Math.max(compras, ventas) / conOpinion) * 100).toFixed(0));
}

/**
 * Stop y objetivo de REFERENCIA, con el mismo 2 % / 4 % que mide el catálogo
 * y el backtest. No son una orden: la app no coloca nada por su cuenta.
 */
export const STOP_REFERENCIA_PCT = 2;
export const TAKE_REFERENCIA_PCT = 4;

export type NivelesSenal = {
  entrada: number;
  stop: number;
  objetivo: number;
};

/**
 * Niveles de la ficha de senal a partir del cierre de la ultima vela cerrada.
 * Es aritmetica, no una prediccion: el precio puede no llegar ni a uno ni a
 * otro y el stop existe para cuando va en contra.
 */
export function nivelesDe(
  entrada: number,
  direccion: SignalDirection,
  stopPct = STOP_REFERENCIA_PCT,
  takePct = TAKE_REFERENCIA_PCT,
): NivelesSenal | null {
  if (!Number.isFinite(entrada) || entrada <= 0) return null;
  if (direccion === null) return null;
  if (!(stopPct > 0) || !(takePct > 0)) return null;
  const signo = direccion === "buy" ? 1 : -1;
  const recorte = (x: number) => Number(x.toFixed(8));
  return {
    entrada: recorte(entrada),
    stop: recorte(entrada * (1 - (signo * stopPct) / 100)),
    objetivo: recorte(entrada * (1 + (signo * takePct) / 100)),
  };
}

/**
 * Ventana en la que la lectura sirve: se entra en la apertura de la vela
 * siguiente y caduca al cierre de esa misma vela. Si no se entra, la lectura
 * ya es vieja y hay que volver a leer el mercado.
 */
export function ventanaDe(
  velaLeidaMs: number,
  intervaloMs: number,
): { entradaMs: number; caducaMs: number } | null {
  if (!Number.isFinite(velaLeidaMs) || !(intervaloMs > 0)) return null;
  return { entradaMs: velaLeidaMs + intervaloMs, caducaMs: velaLeidaMs + intervaloMs * 2 };
}
