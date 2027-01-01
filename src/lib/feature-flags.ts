/**
 * FEATURE FLAGS — Control de activación de características AI/ML y Recon
 *
 * NOTA: Estos flags estaban permanentemente habilitados (true) pero nunca se
 * usaron en la lógica de negocio. Se han eliminado en esta limpieza.
 *
 * Los flags de la plataforma (engine_enabled, kill_switch, allow_real_trading,
 * allow_live_orders, etc.) se gestionan en automation_settings y son
 * esenciales para la operación del motor.
 */

import { supabaseAdmin } from "@/integrations/supabase/client.server";

export type FeatureFlagKey = never;

const DEFAULT_FLAGS: Record<FeatureFlagKey, boolean> = {};

/** Lee el estado de un feature flag (desde env vars, DB o defaults) */
export async function isFeatureEnabled(key: FeatureFlagKey): Promise<boolean> {
  return false;
}

/** Establece un feature flag en Supabase */
export async function setFeatureFlag(key: FeatureFlagKey, enabled: boolean): Promise<void> {
  // No-op: los flags fueron eliminados
}
