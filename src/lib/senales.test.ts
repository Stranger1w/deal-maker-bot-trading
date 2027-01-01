/**
 * Tests de los helpers puros del tablero de señales.
 *
 * Lo que se protege aqui es la honestidad del panel, no un detalle interno:
 *  - una sola voz nunca se presenta como consenso,
 *  - el sesgo distingue tendencia de ruido,
 *  - el acuerdo no se inventa cuando no hay base.
 */

import { describe, expect, test } from "bun:test";

import {
  acuerdoPctDe,
  consensoConBase,
  emaUltima,
  nivelesDe,
  sesgoDe,
  UMBRAL_SESGO_PCT,
  ventanaDe,
} from "./senales";

describe("sesgo de mercado", () => {
  test("una serie plana es lateral y sin separacion", () => {
    const { sesgo, separacionPct } = sesgoDe(Array.from({ length: 60 }, () => 100));
    expect(sesgo).toBe("lateral");
    expect(separacionPct).toBe(0);
  });

  test("una subida sostenida da sesgo alcista", () => {
    const cierres = Array.from({ length: 60 }, (_, i) => 100 + i);
    const { sesgo, separacionPct } = sesgoDe(cierres);
    expect(sesgo).toBe("alcista");
    expect(separacionPct).toBeGreaterThan(UMBRAL_SESGO_PCT);
  });

  test("una bajada sostenida da sesgo bajista", () => {
    const cierres = Array.from({ length: 60 }, (_, i) => 200 - i);
    const { sesgo, separacionPct } = sesgoDe(cierres);
    expect(sesgo).toBe("bajista");
    expect(separacionPct).toBeLessThan(-UMBRAL_SESGO_PCT);
  });

  test("con pocos datos no se inventa un sesgo", () => {
    const { sesgo, separacionPct } = sesgoDe([100, 101, 102]);
    expect(sesgo).toBe("lateral");
    expect(separacionPct).toBeNull();
  });

  test("el ruido por debajo del umbral sigue siendo lateral", () => {
    // Serie casi plana con una variacion menor que el umbral.
    const cierres = Array.from({ length: 60 }, (_, i) => 100 + (i % 2 === 0 ? 0.01 : 0));
    const { sesgo } = sesgoDe(cierres);
    expect(sesgo).toBe("lateral");
  });
});

describe("emaUltima", () => {
  test("sobre una serie constante devuelve ese valor", () => {
    expect(emaUltima([50, 50, 50, 50], 3)).toBeCloseTo(50, 10);
  });

  test("necesita al menos `periodo` cierres", () => {
    expect(emaUltima([1, 2], 3)).toBeNull();
  });

  test("reacciona mas rapido con periodo corto", () => {
    const serie = [...Array.from({ length: 30 }, () => 100), 200];
    const rapida = emaUltima(serie, 5)!;
    const lenta = emaUltima(serie, 20)!;
    expect(rapida).toBeGreaterThan(lenta);
  });
});

describe("consenso con base minima", () => {
  test("una sola voz NUNCA es consenso", () => {
    expect(consensoConBase("buy", 1, 0)).toBeNull();
    expect(consensoConBase("sell", 0, 1)).toBeNull();
  });

  test("dos voces de acuerdo si valen como consenso", () => {
    expect(consensoConBase("buy", 2, 0)).toBe("buy");
    expect(consensoConBase("sell", 0, 3)).toBe("sell");
  });

  test("un empate no es consenso aunque haya dos voces", () => {
    expect(consensoConBase("buy", 1, 1)).toBeNull();
    expect(consensoConBase("sell", 2, 2)).toBeNull();
  });

  test("sin senal de nadie el consenso sigue siendo null", () => {
    expect(consensoConBase(null, 0, 0)).toBeNull();
  });
});

describe("acuerdoPctDe", () => {
  test("no se inventa un porcentaje sin base", () => {
    expect(acuerdoPctDe(0, 0)).toBeNull();
    expect(acuerdoPctDe(1, 0)).toBeNull();
  });

  test("calcula el peso del lado mayoritario", () => {
    expect(acuerdoPctDe(2, 1)).toBe(67);
    expect(acuerdoPctDe(3, 0)).toBe(100);
    expect(acuerdoPctDe(1, 1)).toBe(50);
  });
});

describe("niveles de la ficha", () => {
  test("en compra el stop va debajo y el objetivo arriba", () => {
    const n = nivelesDe(100, "buy")!;
    expect(n.entrada).toBe(100);
    expect(n.stop).toBe(98);
    expect(n.objetivo).toBe(104);
  });

  test("en venta se invierte: stop arriba y objetivo abajo", () => {
    const n = nivelesDe(100, "sell")!;
    expect(n.stop).toBe(102);
    expect(n.objetivo).toBe(96);
  });

  test("sin direccion no hay niveles (no se inventa una ficha)", () => {
    expect(nivelesDe(100, null)).toBeNull();
  });

  test("un precio invalido no produce niveles", () => {
    expect(nivelesDe(0, "buy")).toBeNull();
    expect(nivelesDe(Number.NaN, "buy")).toBeNull();
  });

  test("respeta stop y objetivo a medida", () => {
    const n = nivelesDe(200, "buy", 1, 2)!;
    expect(n.stop).toBe(198);
    expect(n.objetivo).toBe(204);
  });
});

describe("ventana de la senal", () => {
  test("se entra en la vela siguiente y caduca en su cierre", () => {
    const hora = 1_700_000_000_000;
    const v = ventanaDe(hora, 60 * 60 * 1000)!;
    expect(v.entradaMs).toBe(hora + 60 * 60 * 1000);
    expect(v.caducaMs).toBe(hora + 2 * 60 * 60 * 1000);
  });

  test("sin intervalo valido no hay ventana", () => {
    expect(ventanaDe(1_700_000_000_000, 0)).toBeNull();
    expect(ventanaDe(Number.NaN, 1000)).toBeNull();
  });
});
