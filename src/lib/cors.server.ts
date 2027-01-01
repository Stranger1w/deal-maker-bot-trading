// CORS utilities for server
export function handleCorsPreflight(request: Request): Response | null {
  if (request.method === "OPTIONS") {
    const origin = request.headers.get("origin");
    if (origin && isOriginAllowed(origin)) {
      return new Response(null, {
        status: 204,
        headers: {
          "Access-Control-Allow-Origin": origin,
          "Access-Control-Allow-Methods": "GET, POST, PUT, DELETE, OPTIONS",
          "Access-Control-Allow-Headers": "Content-Type, Authorization",
          "Access-Control-Max-Age": "86400",
        },
      });
    }
  }
  return null;
}

export function applyCorsHeaders(response: Response, request: Request): Response {
  const origin = request.headers.get("origin");
  if (origin && isOriginAllowed(origin)) {
    const headers = new Headers(response.headers);
    headers.set("Access-Control-Allow-Origin", origin);
    return new Response(response.body, {
      status: response.status,
      statusText: response.statusText,
      headers,
    });
  }
  return response;
}

export function isOriginAllowed(origin: string): boolean {
  // Allow all origins for development
  return true;
}
