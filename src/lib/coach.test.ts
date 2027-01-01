/**
 * Tests del coach del historial.
 *
 * Lo que se protege: que el diagnostico no adorne la realidad. Con poca
 * muestra dice ruido; perdiendo dice que pierde; y nunca propone doblar
 * para recuperar.
 */

import { describe, expect, test } from "bun:test";

import { diagnosticarHistorial, MINIMO_MUESTRA_COACH } from "./coach";
import type { OperacionMedida } from "./metricas";

function op(pnl: number, extra: Partial<OperacionMedida> = {}): OperacionMedida {
  return {
    botId: "bot-1",
    botName: "Bot",
    simbolo: "BTCUSDT",
    lado: "sell",
    pnl,
    modo: "demo",
    precio: 100,
    cantidad: 0,
    createdAt: "2026-10-01T10:00:00.000Z",
    indicadores: [],
    motivo: null,
    ...extra,
  };
}

/** Serie de operaciones con la hora desplazada para que queden ordenadas. */
function serie(pnls: number[], extra: (i: number) => Partial<OperacionMedida> = () => ({})) {
  return pnls.map((p, i) =>
    op(p, {
      createdAt: new Date(Date.UTC(2026, 9, 1, 10, i)).toISOString(),
      ...extra(i),
    }),
  );
}

describe("coach: muestra", () => {
  test("sin operaciones no inventa un diagnostico", async () => {
    const c = await diagnosticarHistorial([]);
    expect(c.veredicto).toBe("sin_datos");
    expect(c.hallazgos).toHaveLength(0);
    expect(c.muestra.suficiente).toBe(false);
  });

  test("con menos de 30 operaciones lo llama ruido y dice cuantas faltan", async () => {
    const c = await diagnosticarHistorial(serie(Array.from({ length: 12 }, () => 1)));
    expect(c.veredicto).toBe("ruido");
    expect(c.titular).toContain("faltan 18");
    expect(c.acciones.some((a) => a.includes("azar"))).toBe(true);
  });

  test("solo cuenta las operaciones cerradas (las compras no tienen P&L)", async () => {
    const compras = serie(
      Array.from({ length: 20 }, () => 0),
      () => ({ lado: "buy" }),
    );
    const c = await diagnosticarHistorial(compras);
    expect(c.veredicto).toBe("sin_datos");
    expect(MINIMO_MUESTRA_COACH).toBe(30);
  });
});

describe("coach: veredicto", () => {
  test("un historial que pierde se dice sin rodeos y no propone doblar", async () => {
    const ops = serie([
      ...Array.from({ length: 20 }, () => 1),
      ...Array.from({ length: 15 }, () => -1.5),
    ]);
    const c = await diagnosticarHistorial(ops);
    expect(c.veredicto).toBe("pierde");
    expect(c.titular).toContain("pierde dinero");
    const texto = c.acciones.join(" ");
    expect(texto).toContain("No subas el tamaño");
    expect(texto).not.toContain("dobla");
  });

  test("profit factor alto con muestra suficiente es ventaja", async () => {
    const ops = serie([
      ...Array.from({ length: 40 }, () => 2),
      ...Array.from({ length: 10 }, () => -1),
    ]);
    const c = await diagnosticarHistorial(ops);
    expect(c.veredicto).toBe("ventaja");
    expect(c.titular).toContain("Profit factor");
  });

  test("un profit factor raquítico pero positivo queda en tablas", async () => {
    const ops = serie([
      ...Array.from({ length: 35 }, () => 1),
      ...Array.from({ length: 30 }, () => -1.05),
    ]);
    const c = await diagnosticarHistorial(ops);
    expect(c.veredicto).toBe("empatado");
  });
});

describe("coach: rachas y costes", () => {
  test("una racha perdedora viva pide freno", async () => {
    const ops = serie([
      ...Array.from({ length: 25 }, () => 2),
      ...Array.from({ length: 5 }, () => -1),
    ]);
    const c = await diagnosticarHistorial(ops);
    const ritmo = c.hallazgos.find((h) => h.titulo === "Ritmo");
    expect(ritmo?.detalle).toContain("ahora lleva 5 perdiendo");
    expect(c.acciones.some((a) => a.includes("Freno por racha"))).toBe(true);
  });

  test("los costes que se comen la ganancia se avisan", async () => {
    const ops = serie(
      Array.from({ length: 30 }, () => 0.5),
      () => ({ precio: 100, cantidad: 1 }),
    );
    const c = await diagnosticarHistorial(ops);
    const costes = c.hallazgos.find((h) => h.titulo === "Costes");
    expect(costes?.titulo).toBe("Costes");
    expect(c.acciones.some((a) => a.includes("costes"))).toBe(true);
  });

  test("un par solo se cita cuando tiene muestra suficiente", async () => {
    const ops = serie([
      ...Array.from({ length: 30 }, () => 1),
      ...Array.from(
        { length: 3 },
        () => -5,
        () => ({ simbolo: "SOLUSDT" }),
      ),
    ]);
    const c = await diagnosticarHistorial(ops);
    // SOLUSDT solo tiene 3 operaciones: no se le culpa.
    expect(c.hallazgos.some((h) => h.detalle.includes("SOLUSDT"))).toBe(false);
  });
});
