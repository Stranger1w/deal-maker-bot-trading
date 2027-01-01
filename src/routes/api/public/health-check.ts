// Health check endpoint - server-only
// Returns JSON health status, never HTML
import { createFileRoute } from "@tanstack/react-router";
import { checkRateLimit, createRateLimitHeaders, getClientIdentifier, RATE_LIMITS } from "../../../lib/rate-limit.server.ts";
import { require, ensure, ContractViolation } from "../../../lib/verify.ts";

console.error("[HealthCheck] Module loaded");

process.nextTick(() => {
  console.error("[HealthCheck] Process next tick - module definitely loaded");
});

export const Route = createFileRoute("/api/public/health-check")({
  server: {
    handlers: {
      GET: async ({ request }) => {
        console.error("[HealthCheck] Handler called");
        
        // Rate limiting
        const clientId = getClientIdentifier(request);
        const rateLimitResult = checkRateLimit(clientId, RATE_LIMITS.automationTick);
        const rateLimitHeaders = createRateLimitHeaders(rateLimitResult, RATE_LIMITS.automationTick);

        if (!rateLimitResult.allowed) {
          return new Response(
            JSON.stringify({
              status: "unhealthy",
              timestamp: new Date().toISOString(),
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

        return new Response(
          JSON.stringify({
            status: "healthy",
            timestamp: new Date().toISOString(),
          }),
          {
            status: 200,
            headers: {
              "Content-Type": "application/json",
              "Cache-Control": "no-store",
              ...rateLimitHeaders,
            },
          },
        );
      },
    },
  },
});