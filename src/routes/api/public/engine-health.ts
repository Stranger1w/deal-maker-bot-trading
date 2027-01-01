// Verificacion de produccion del motor 24/7 (punto 4).
// GET publico SIN secreto: solo dice si el cron esta vivo (heartbeat) sin exponer datos.
// El tick real sigue exigiendo LOVABLE_CRON_SECRET.
import { createFileRoute } from "@tanstack/react-router";
import { checkRateLimit, createRateLimitHeaders, getClientIdentifier, RATE_LIMITS } from "../../../lib/rate-limit.server.ts";
import { require, ensure, ContractViolation } from "../../../lib/verify.ts";
import { createClient } from "@supabase/supabase-js";
import type { Database } from "../../integrations/supabase/types";

console.error("[EngineHealth] Module loaded");

process.nextTick(() => {
  console.error("[EngineHealth] Process next tick - module definitely loaded");
});

function isNewSupabaseApiKey(value: string): boolean {
  return value.startsWith("sb_publishable_") || value.startsWith("sb_secret_");
}

function createSupabaseFetch(supabaseKey: string): typeof fetch {
  return (input, init) => {
    const headers = new Headers(
      typeof Request !== "undefined" && input instanceof Request ? input.headers : undefined,
    );

    if (init?.headers) {
      new Headers(init.headers).forEach((value, key) => headers.set(key, value));
    }

    if (
      isNewSupabaseApiKey(supabaseKey) &&
      headers.get("Authorization") === `Bearer ${supabaseKey}`
    ) {
      headers.delete("Authorization");
    }

    headers.set("apikey", supabaseKey);
    return fetch(input, { ...init, headers });
  };
}

// Server handler - plain function, not createFileRoute
export const Route = createFileRoute("/api/public/engine-health")({
  server: {
    handlers: {
      GET: async ({ request }) => {
        console.error("[EngineHealth] Handler called");
        // ── Contratos estilo Rattle ────────────────────────────────────────
        
        // Precondición: request debe ser válido y tener método GET
        if (request == null || request.method !== "GET") {
          throw new ContractViolation(
            "engine-health: invalid request",
            "El request debe ser un objeto válido con método GET",
            { requestMethod: request?.method, hasRequest: request != null }
          );
        }
 
        // Precondición: headers deben existir
        if (request.headers == null) {
          throw new ContractViolation(
            "engine-health: missing headers",
            "El request debe tener headers",
            { hasHeaders: request.headers != null }
          );
        }

        // Rate limiting - use automationTick limits for health checks
        const clientId = getClientIdentifier(request);
        const rateLimitResult = checkRateLimit(clientId, RATE_LIMITS.automationTick);
        const rateLimitHeaders = createRateLimitHeaders(rateLimitResult, RATE_LIMITS.automationTick);

        if (!rateLimitResult.allowed) {
          return new Response(
            JSON.stringify({
              ok: false,
              error: "Rate limit exceeded",
            }),
            {
              status: 429,
              headers: {
                "Content-Type": "application/json",
                "Cache-Control": "no-store",
                ...rateLimitHeaders,
              },
            },
          );
        }

        // Verificar contratos de environment variables
        const SUPABASE_URL = process.env["SUPABASE_URL"];
        const SUPABASE_PUBLISHABLE_KEY = process.env["SUPABASE_PUBLISHABLE_KEY"];
        
        require(
          SUPABASE_URL != null && SUPABASE_PUBLISHABLE_KEY != null,
          "engine-health: Supabase env vars required",
          "Faltan variables de entorno SUPABASE_URL y SUPABASE_PUBLISHABLE_KEY",
          { hasUrl: SUPABASE_URL != null, hasKey: SUPABASE_PUBLISHABLE_KEY != null }
        );

        const authHeader = request.headers.get("authorization");
        if (!authHeader?.startsWith("Bearer ")) {
          return Response.json(
            { ok: false, error: "Unauthorized" },
            { status: 401, headers: { "Cache-Control": "no-store", ...rateLimitHeaders } },
          );
        }

        const token = authHeader.replace("Bearer ", "");
        if (!token || token.split(".").length !== 3) {
          return Response.json(
            { ok: false, error: "Unauthorized" },
            { status: 401, headers: { "Cache-Control": "no-store", ...rateLimitHeaders } },
          );
        }

        const supabase = createClient<Database>(SUPABASE_URL!, SUPABASE_PUBLISHABLE_KEY!, {
          global: {
            fetch: createSupabaseFetch(SUPABASE_PUBLISHABLE_KEY!),
            headers: {
              Authorization: `Bearer ${token}`,
            },
          },
          auth: {
            storage: undefined,
            persistSession: false,
            autoRefreshToken: false,
          },
        });

        try {
          const { data: s } = await supabase
            .from("automation_settings")
            .select(
              "engine_enabled,kill_switch,engine_status,last_heartbeat_at,tick_interval_seconds,last_error",
            )
            .limit(1)
            .maybeSingle();
          const row = (s ?? {}) as {
            engine_enabled?: boolean;
            kill_switch?: boolean;
            engine_status?: string;
            last_heartbeat_at?: string | null;
            tick_interval_seconds?: number;
            last_error?: string | null;
          };
          const age = row.last_heartbeat_at
            ? Math.round((Date.now() - Date.parse(row.last_heartbeat_at)) / 1000)
            : null;
          const alive =
            !!row.engine_enabled &&
            !row.kill_switch &&
            age !== null &&
            age < (row.tick_interval_seconds ?? 60) * 3;
          return Response.json(
            {
              ok: true,
              alive,
              heartbeatAgeSeconds: age,
              status: row.engine_status ?? "unknown",
              lastError: row.last_error ?? null,
            },
            { headers: { "Cache-Control": "no-store", ...rateLimitHeaders } },
          );
        } catch (e) {
          return Response.json(
            { ok: false, error: e instanceof Error ? e.message : "unknown" },
            { status: 500, headers: rateLimitHeaders },
          );
        }
      },
    },
  },
});