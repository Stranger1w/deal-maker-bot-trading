// Migración automática de credenciales cifradas (Phase 3 Task 6).
// Re-encripta todas las credenciales existentes con la nueva clave.
// Se ejecuta una sola vez cuando se rota la clave de encriptación.
//
// NOTA: El sistema ya soporta dual-read (crypto.server.ts):
// - Se intenta descifrar con la clave actual (CREDENTIALS_ENCRYPTION_KEY)
// - Si falla, se intenta con la clave anterior (CREDENTIALS_ENCRYPTION_KEY_PREVIOUS)
// - Al guardar/actualizar, siempre se usa la clave actual
//
// Este script recorre TODAS las filas de binance_credentials y las actualiza
// forzando un re-encriptado con la nueva clave. Las credenciales se descifran
// usando la lógica dual-read existente y se vuelven a cifrar con la nueva clave.

import { supabaseAdmin } from "@/integrations/supabase/client.server";
import type { Database } from "@/integrations/supabase/types";

async function audit(
  action: string,
  entity: string,
  entityId: string | null,
  details: Record<string, unknown>,
  userId: string | null = null,
) {
  const db = await supabaseAdmin;
  // types.ts aun no incluye audit_events.user_id (columna anadida a mano): cast.
  await db.from("audit_events").insert({
    action,
    entity,
    entity_id: entityId,
    details: details as never,
    user_id: userId,
  } as never);
}

async function getDb() {
  return supabaseAdmin;
}

async function migrateCredentials() {
  const db = await getDb();
  // 1) Leer todas las credenciales existentes
  const { data: filas, error: readError } = await db
    .from("binance_credentials")
    .select("id, user_id, api_key_cipher, api_secret_cipher")
    .not("api_key_cipher", "is", null)
    .not("api_secret_cipher", "is", null);

  if (readError) throw new Error(`No se pudo leer credenciales: ${readError.message}`);

  if (!filas || filas.length === 0) {
    console.log("[migrate-credentials] No hay credenciales que migrar");
    return { migrated: 0, errors: 0 };
  }

  console.log(`[migrate-credentials] Migrando ${filas.length} credenciales...`);

  // 2) Importar función de descifrado (usa dual-read: actual + anterior)
  const { decryptSecret } = await import("./crypto.server");

  // 3) Importar función de cifrado (usa solo la clave actual)
  const { encryptSecret } = await import("./crypto.server");

  let migrated = 0;
  let errors = 0;

  for (const fila of filas) {
    try {
      // Descifrar con dual-read (actual + anterior)
      const apiKey = await decryptSecret(fila.api_key_cipher);
      const apiSecret = await decryptSecret(fila.api_secret_cipher);

      // Re-cifrar con la clave actual (siempre usa CREDENTIALS_ENCRYPTION_KEY)
      const nuevoApiKeyCipher = await encryptSecret(apiKey);
      const nuevoApiSecretCipher = await encryptSecret(apiSecret);

      // Actualizar fila
      const { error: updateError } = await db
        .from("binance_credentials")
        .update({
          api_key_cipher: nuevoApiKeyCipher,
          api_secret_cipher: nuevoApiSecretCipher,
          updated_at: new Date().toISOString(),
        })
        .eq("id", fila.id);

      if (updateError) {
        console.error(
          `[migrate-credentials] Error actualizando ${fila.id}: ${updateError.message}`,
        );
        errors++;
        continue;
      }

      // Auditar migración individual
      await audit(
        "credential.rotation",
        "binance_credentials",
        fila.id,
        {
          user_id: fila.user_id,
          api_key_last4: apiKey.slice(-4),
          api_secret_last4: apiSecret.slice(-4),
        },
        fila.user_id,
      );

      migrated++;
      console.log(`[migrate-credentials] Migrada ${fila.id} (user ${fila.user_id})`);
    } catch (err) {
      console.error(`[migrate-credentials] Error migrando ${fila.id}:`, err);
      errors++;
    }
  }

  // 4) Auditar evento de migración completa
  await audit("credential.rotation.complete", "system", "migrate-credentials", {
    migrated,
    errors,
    total: filas.length,
  });

  console.log(
    `[migrate-credentials] Migración completada: ${migrated} exitosas, ${errors} errores`,
  );
  return { migrated, errors };
}

export async function runMigration() {
  return migrateCredentials();
}

// Si se ejecuta directamente (node scripts/migrate-credentials.ts)
if (import.meta.url === `file://${process.argv[1]}`) {
  runMigration()
    .then((result) => {
      console.log("✓ Migración finalizada");
      process.exit(0);
    })
    .catch((err) => {
      console.error("✗ Migración falló:", err);
      process.exit(1);
    });
}
