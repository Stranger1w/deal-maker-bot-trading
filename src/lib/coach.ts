/**
 * COACH DEL HISTORIAL (puro, sin I/O).
 *
 * QUE ES
 * La version honesta del "coach IA" de los servicios de senales: en vez de
 * inventar un diagnostico con lenguaje seguro, mira las operaciones REALES
 * del motor y dice lo que se puede demostrar con ellas. Si no hay muestra,
 * lo dice; si pierde, lo dice; y nunca promete el futuro.
 *
 * QUE NO ES
 * No es un asesor financiero ni una prediccion. Cada frase sale de una cuenta
 * hecha con las operaciones cerradas: P&L, profit factor, costes, rachas y
 * los grupos (par y hora) con muestra suficiente.
 */

import { money } from "./format";
import {
  costeDeOperacion,
  horaDe,
  operacionesCerradas,
  resumenPor,
  type OperacionMedida,
  type ResumenGrupo,
} from "./metricas";

export type CoachTono = "bien" | "mal" | "neutro";

export type CoachVeredicto = "sin_datos" | "ruido" | "pierde" | "empatado" | "ventaja";

export type CoachHallazgo = {
  titulo: string;
  detalle: string;
  tono: CoachTono;
};

export type CoachInforme = {
  veredicto: CoachVeredicto;
  /** Una frase que resume el historial sin adornos. */
  titular: string;
  hallazgos: CoachHallazgo[];
  /** Que hacer con estos numeros (nunca "recuperar" con mas riesgo). */
  acciones: string[];
  muestra: { operaciones: number; suficiente: boolean; minimo: number };
  /** Explicación en lenguaje natural generada por LLM (opcional, async). */
  explicacion?: string | null;
};

/** Operaciones cerradas minimas para que el diagnostico signifique algo. */
export const MINIMO_MUESTRA_COACH = 30;

/** Operaciones minimas dentro de un grupo (par, hora) para citarlo. */
export const MINIMO_GRUPO_COACH = 5;

function redondear(n: number, decimales = 2): number {
  return Number(n.toFixed(decimales));
}

function rachaPerdedoraMaxima(cerradas: readonly OperacionMedida[]): number {
  let maxima = 0;
  let actual = 0;
  for (const op of cerradas) {
    if (op.pnl < 0) {
      actual++;
      if (actual > maxima) maxima = actual;
    } else {
      actual = 0;
    }
  }
  return maxima;
}

function rachaPerdedoraActual(cerradas: readonly OperacionMedida[]): number {
  let actual = 0;
  for (let i = cerradas.length - 1; i >= 0; i--) {
    if (cerradas[i]!.pnl < 0) actual++;
    else break;
  }
  return actual;
}

function diasCubiertos(cerradas: readonly OperacionMedida[]): number {
  if (cerradas.length < 2) return 1;
  const primera = new Date(cerradas[0]!.createdAt).getTime();
  const ultima = new Date(cerradas[cerradas.length - 1]!.createdAt).getTime();
  if (!Number.isFinite(primera) || !Number.isFinite(ultima)) return 1;
  const dias = (ultima - primera) / (24 * 60 * 60 * 1000);
  return Math.max(dias, 1 / 24);
}

function grupoConMuestra(grupos: readonly ResumenGrupo[]): ResumenGrupo[] {
  return grupos.filter((g) => g.operaciones >= MINIMO_GRUPO_COACH);
}

/** Diagnostico del historial real de operaciones cerradas. */
export function diagnosticarHistorial(
  operaciones: readonly OperacionMedida[],
  opciones: { minimoMuestra?: number } = {},
): CoachInforme {
  const minimo = opciones.minimoMuestra ?? MINIMO_MUESTRA_COACH;
  const cerradas = operacionesCerradas(operaciones).sort(
    (a, b) => new Date(a.createdAt).getTime() - new Date(b.createdAt).getTime(),
  );
  const n = cerradas.length;

  if (n === 0) {
    return {
      veredicto: "sin_datos",
      titular: "Todavía no hay operaciones cerradas que analizar.",
      hallazgos: [],
      acciones: [
        "Deja que el motor cierre operaciones (o ejecútalas en demo) y vuelve a mirar: sin historial no hay nada que diagnosticar.",
      ],
      muestra: { operaciones: 0, suficiente: false, minimo },
    };
  }

  const pnlNeto = cerradas.reduce((a, o) => a + o.pnl, 0);
  const ganadoras = cerradas.filter((o) => o.pnl > 0);
  const perdedoras = cerradas.filter((o) => o.pnl < 0);
  const brutoGanado = ganadoras.reduce((a, o) => a + o.pnl, 0);
  const brutoPerdido = Math.abs(perdedoras.reduce((a, o) => a + o.pnl, 0));
  const winRate = redondear((ganadoras.length / n) * 100, 1);
  const profitFactor = brutoPerdido > 0 ? redondear(brutoGanado / brutoPerdido, 2) : null;
  const esperanza = redondear(pnlNeto / n, 4);
  const costes = redondear(
    cerradas.reduce((a, o) => a + costeDeOperacion(o), 0),
    2,
  );
  const dias = diasCubiertos(cerradas);
  const porDia = redondear(n / dias, 1);
  const rachaMaxima = rachaPerdedoraMaxima(cerradas);
  const rachaActual = rachaPerdedoraActual(cerradas);

  const porPar = grupoConMuestra(resumenPor((o) => o.simbolo, cerradas));
  const porHora = grupoConMuestra(resumenPor((o) => horaDe(o.createdAt) || null, cerradas));
  const mejorPar = porPar[0] ?? null;
  const peorPar = porPar[porPar.length - 1] ?? null;
  const mejorHora = porHora[0] ?? null;
  const peorHora = porHora[porHora.length - 1] ?? null;

  // ── Veredicto ────────────────────────────────────────────────────────────
  let veredicto: CoachVeredicto;
  if (n < minimo) veredicto = "ruido";
  else if (pnlNeto <= 0 || (profitFactor !== null && profitFactor < 1)) veredicto = "pierde";
  else if (profitFactor === null || profitFactor < 1.2) veredicto = "empatado";
  else veredicto = "ventaja";

  const pfTexto = profitFactor === null ? "sin pérdidas registradas" : profitFactor.toFixed(2);
  const titular =
    veredicto === "ruido"
      ? `Con ${n} operación${n === 1 ? "" : "es"} cerrada${n === 1 ? "" : "s"} esto es ruido: faltan ${minimo - n} para poder opinar.`
      : veredicto === "pierde"
        ? `El historial pierde dinero: ${money(pnlNeto)} y profit factor ${pfTexto}.`
        : veredicto === "empatado"
          ? `Casi en tablas: ${money(pnlNeto)} y profit factor ${pfTexto}. Ni ventaja demostrada ni desastre.`
          : `Profit factor ${pfTexto} con ${n} operaciones: hay ventaja, pero no garantiza que dure.`;

  // ── Hallazgos (solo con muestra) ─────────────────────────────────────────
  const hallazgos: CoachHallazgo[] = [
    {
      titulo: "Resultado",
      detalle: `${n} operaciones cerradas · ${money(pnlNeto)} netos · win rate ${winRate} % · profit factor ${pfTexto} · esperanza ${money(esperanza)} por operación.`,
      tono: pnlNeto > 0 ? "bien" : pnlNeto < 0 ? "mal" : "neutro",
    },
    {
      titulo: "Ritmo",
      detalle: `${porDia} operaciones al día en ${dias < 2 ? "menos de dos días" : `${Math.round(dias)} días`}. Racha perdedora máxima: ${rachaMaxima}${rachaActual > 0 ? ` · ahora lleva ${rachaActual} perdiendo` : ""}.`,
      tono: rachaActual >= 3 ? "mal" : "neutro",
    },
  ];

  if (costes > 0) {
    const relacion = brutoGanado > 0 ? redondear((costes / brutoGanado) * 100, 1) : null;
    hallazgos.push({
      titulo: "Costes",
      detalle:
        relacion === null
          ? `${money(costes)} en comisiones y slippage. Sin ganancias brutas, los costes son pérdida directa.`
          : `${money(costes)} en comisiones y slippage: el ${relacion} % de lo que ganaron las operaciones buenas.`,
      tono: relacion !== null && relacion > 25 ? "mal" : "neutro",
    });
  }

  if (peorPar && peorPar.pnlNeto < 0) {
    hallazgos.push({
      titulo: "Peor par",
      detalle: `${peorPar.clave}: ${money(peorPar.pnlNeto)} en ${peorPar.operaciones} operaciones (win rate ${peorPar.winRatePct} %).`,
      tono: "mal",
    });
  } else if (mejorPar && mejorPar.pnlNeto > 0) {
    hallazgos.push({
      titulo: "Mejor par",
      detalle: `${mejorPar.clave}: ${money(mejorPar.pnlNeto)} en ${mejorPar.operaciones} operaciones (win rate ${mejorPar.winRatePct} %).`,
      tono: "bien",
    });
  }

  if (peorHora && peorHora.pnlNeto < 0) {
    hallazgos.push({
      titulo: "Peor hora (UTC)",
      detalle: `Las entradas a las ${peorHora.clave}:00 dejan ${money(peorHora.pnlNeto)} en ${peorHora.operaciones} operaciones.`,
      tono: "mal",
    });
  } else if (mejorHora && mejorHora.pnlNeto > 0) {
    hallazgos.push({
      titulo: "Mejor hora (UTC)",
      detalle: `Las entradas a las ${mejorHora.clave}:00 dejan ${money(mejorHora.pnlNeto)} en ${mejorHora.operaciones} operaciones.`,
      tono: "bien",
    });
  }

  // ── Acciones ─────────────────────────────────────────────────────────────
  const acciones: string[] = [];
  if (veredicto === "ruido") {
    acciones.push(
      `No cambies la estrategia por estas ${n} operaciones: con menos de ${minimo} el resultado es azar. Sigue en demo hasta llegar a ${minimo}.`,
    );
  }
  if (veredicto === "pierde") {
    acciones.push(
      "No subas el tamaño ni dobles después de una pérdida para recuperar: con profit factor por debajo de 1 eso solo acelera la caída.",
    );
    if (peorPar) {
      acciones.push(
        `Quita o deja en demo el par ${peorPar.clave} hasta que su profit factor pase de 1.`,
      );
    }
  }
  if (rachaActual >= 3) {
    acciones.push(
      `Freno por racha: pausa el bot que lleva ${rachaActual} pérdidas seguidas y revisa la señal antes de volver a operar.`,
    );
  }
  if (costes > 0 && brutoGanado > 0 && costes / brutoGanado > 0.25) {
    acciones.push(
      "Opera menos y apunta más lejos: los costes se están comiendo más de la cuarta parte de lo que ganas.",
    );
  }
  if (veredicto === "ventaja") {
    acciones.push(
      "No toques la configuración por una racha corta: la ventaja se mide con decenas de operaciones, no con tres.",
    );
  }
  acciones.push(
    "Ninguna cifra de este panel garantiza el futuro: son operaciones ya cerradas, no una predicción.",
  );

  return {
    veredicto,
    titular,
    hallazgos,
    acciones,
    muestra: { operaciones: n, suficiente: n >= minimo, minimo },
  };
}
