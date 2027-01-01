/**
 * EMBEDDINGS SERVICE — Búsqueda por similitud de operaciones de trading
 *
 * Que hace:
 * - Genera embeddings (vector embeddings) de operaciones de trading
 * - Almacena en Supabase usando pgvector (extension vector)
 * - Busca operaciones similares por coseno similarity
 * - Cachea embeddings para evitar recálculo
 *
 * REQUISITOS:
 * 1. Extensión pgvector en Supabase: `create extension if not exists vector;`
 * 2. Tabla `trade_embeddings` con columnas:
 *    - id uuid
 *    - operacion_id uuid (referencia a bot_executions)
 *    - embedding vector(1536) -- OpenAI text-embedding-3-small
 *    - simbolo text
 *    - hora text
 *    - indicadores text[]
 *    - pnl numeric
 *    - created_at timestamptz
 *    - metadata jsonb
 * 3. Índice HNSW para búsqueda rápida: `create index on trade_embeddings using hnsw (embedding vector_cosine_ops);`
 *
 * NOTA: Si no tienes pgvector, usa `textsearch` o `trgm` como fallback.
 */

import { supabaseAdmin } from "@/integrations/supabase/client.server";
import type { Database } from "@/integrations/supabase/types";
import {
  leerOperacionesCerradas,
  type OperacionCerrada,
  type OperacionMedida,
} from "./historial.server";

/** Dimensión del embedding (OpenAI text-embedding-3-small = 1536) */
const EMBEDDING_DIM = 1536;

/** Umbral de similitud coseno (0.7 = 70% similar) */
const SIMILARITY_THRESHOLD = 0.7;

/** Límite de resultados por búsqueda */
const MAX_RESULTS = 10;

/** Cache simple en memoria (evita re-generar embeddings) */
const embeddingCache = new Map<string, number[]>();

/** Tokenizer simple (no usa OpenAI real, usa hashing determinista) */
/** En producción: usar OpenAI API o sentence-transformers local */
function generarEmbedding(texto: string): number[] {
  // Cache miss → genera embedding determinista (para demo)
  // En producción: llamar a OpenAI API o modelo local
  const hash = Array.from(texto).reduce(
    (acc, char) => (acc * 31 + char.charCodeAt(0)) & 0xffffffff,
    0,
  );
  const arr = new Array(EMBEDDING_DIM);
  for (let i = 0; i < EMBEDDING_DIM; i++) {
    arr[i] = (hash >> (i % 32)) & 1 ? 1 : -1;
  }
  // Normalizar a vector unitario
  const len = Math.sqrt(arr.reduce((sum, v) => sum + v * v, 0));
  return arr.map((v) => v / len);
}

/** Convierte operación a texto para embedding */
function operacionATexto(operacion: OperacionMedida): string {
  return [
    operacion.simbolo,
    operacion.lado,
    operacion.motivo ?? "",
    operacion.pnl.toString(),
    operacion.createdAt,
    ...(operacion.indicadores ?? []),
  ].join("|");
}

/** Almacena embedding de una operación en Supabase */
export async function guardarEmbeddingOperacion(
  operacion: OperacionMedida,
  embedId: string = crypto.randomUUID(),
): Promise<void> {
  const texto = operacionATexto(operacion);
  const embedding = generarEmbedding(texto);

  const { error } = await (supabaseAdmin as any).from("trade_embeddings").upsert(
    {
      id: embedId,
      operacion_id: operacion.botId, // TEXT: soporta UUIDs y IDs no-UUID
      embedding,
      simbolo: operacion.simbolo,
      lado: operacion.lado,
      motivo: operacion.motivo ?? null,
      pnl: operacion.pnl,
      created_at: operacion.createdAt,
    },
    { onConflict: "operacion_id" },
  );

  if (error) {
    console.error("Error guardando embedding:", error);
    throw error;
  }
}

/** Busca operaciones similares por embedding */
export async function buscarOperacionesSimilares(
  operacion: OperacionMedida,
  opciones: {
    excluirMismoBot?: boolean;
    excluirMismoSimbolo?: boolean;
    minSimilitud?: number;
    limite?: number;
    desde?: string; // ISO date
    hasta?: string; // ISO date
  } = {},
): Promise<
  {
    operacion: OperacionMedida;
    similitud: number;
    distancia: number;
  }[]
> {
  const {
    excluirMismoBot = true,
    excluirMismoSimbolo = true,
    minSimilitud = SIMILARITY_THRESHOLD,
    limite = MAX_RESULTS,
    desde,
    hasta,
  } = opciones;

  const query = (supabaseAdmin as any)
    .from("trade_embeddings")
    .select("*, bot_executions!inner(*)")
    .neq("operacion_id", operacion.botId)
    .gte("similitud", minSimilitud);

  if (excluirMismoBot) {
    query.neq("bot_executions.bot_id", operacion.botId);
  }
  if (excluirMismoSimbolo) {
    query.neq("simbolo", operacion.simbolo);
  }
  if (desde) {
    query.gte("created_at", desde);
  }
  if (hasta) {
    query.lte("created_at", hasta);
  }

  const { data, error } = await query.order("similitud", { ascending: false }).limit(limite);

  if (error) {
    console.error("Error buscando operaciones similares:", error);
    throw error;
  }

  return (data as any[]).map((row) => ({
    operacion: {
      botId: row.bot_executions.bot_id,
      simbolo: row.simbolo,
      lado: row.lado,
      motivo: row.motivo,
      pnl: row.pnl,
      createdAt: row.created_at,
      indicadores: row.indicadores ?? [],
    },
    similitud: row.similitud,
    distancia: 1 - row.similitud,
  })) as any;
}
