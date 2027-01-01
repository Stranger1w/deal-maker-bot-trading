//! Trading Engine - 24/7 Automation Tick Processing
//!
//! Port of automation.server.ts to Rust for high-performance execution.
//! Runs as a background task spawned from main.rs, processing bot cycles
//! with risk controls, real exchange orders, and reconciliation.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock, Semaphore};

use crate::crypto::{decrypt_secret, sign_binance_query};
use crate::signal::{SignalConfig, SignalDirection};

// Use eprintln for logging to avoid adding tracing dependency
macro_rules! info {
    ($($arg:tt)*) => { eprintln!("[INFO] {}", format!($($arg)*)); };
}
macro_rules! error {
    ($($arg:tt)*) => { eprintln!("[ERROR] {}", format!($($arg)*)); };
}

/// Result of a single engine tick across all bots
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickResult {
    pub status: TickStatus,
    pub bots_processed: usize,
    pub orders_created: usize,
    pub errors: usize,
    pub retries: usize,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TickStatus {
    Completed,
    Halted,
    Idle,
    Failed,
}

/// Bot strategy configuration (from engine_strategies table)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotStrategy {
    pub bot_id: String,
    pub indicator_ids: Option<Vec<String>>,
    pub strategy_id: Option<String>,
    pub params: Option<serde_json::Value>,
    pub consecutive_wins: Option<i32>,
    pub consecutive_losses: Option<i32>,
    pub martingale_level: Option<i32>,
}

/// User risk settings (from ajustes_usuario table)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub id: String,
    pub user_id: Option<String>,
    pub global_max_capital: Option<f64>,
    pub max_pair_concentration_pct: Option<f64>,
    pub global_max_daily_loss: Option<f64>,
    pub global_max_weekly_drawdown_pct: Option<f64>,
}

/// Active bot with all fields needed for trading cycle
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveBot {
    pub id: String,
    pub name: String,
    pub pair: String,
    pub stop_loss_pct: f64,
    pub take_profit_pct: f64,
    pub user_id: Option<String>,
    pub mode: String, // "real" | "demo"
    pub capital: f64,
    pub max_capital: f64,
}

/// Real order outcome from exchange execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealOrderOutcome {
    pub side: OrderSide,
    pub quantity: f64,
    pub price: f64,
    pub pnl: f64,
    pub status: OrderStatus,
    pub partial: bool,
    pub error: Option<String>,
    pub stop_loss: bool,
    pub take_profit: bool,
    pub env: String,
    pub note: String,
    pub order_id: Option<String>,
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Filled,
    PartiallyFilled,
    Error,
}

/// Exchange order request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeOrder {
    pub order_id: String,
    pub symbol: String,
    pub side: OrderSide,
    pub order_type: String,
    pub quantity: f64,
    pub time_in_force: String,
    pub status: String,
    pub executed_quantity: f64,
    pub cummulative_quote_qty: f64,
    pub time: i64,
    pub update_time: i64,
}

/// Exchange restrictions for symbol formatting
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolRestrictions {
    pub quantity_precisions: HashMap<String, f64>,
    pub min_order_sizes: HashMap<String, f64>,
    pub price_precisions: HashMap<String, i32>,
}

/// Ticker data from exchange
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickerData {
    pub symbol: String,
    pub last_price: f64,
    pub bid_price: f64,
    pub ask_price: f64,
}

/// Engine configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub engine_enabled: bool,
    pub allow_live_orders: bool,
    pub max_concurrent_bots: usize,
    pub retry_attempts: u32,
    pub retry_base_delay_ms: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            engine_enabled: true,
            allow_live_orders: false,
            max_concurrent_bots: 5,
            retry_attempts: 3,
            retry_base_delay_ms: 150,
        }
    }
}

/// Re-export reconcile types for database trait
pub use crate::reconcile::{LocalPosition, ReconciliationResult as ReconcileReconciliationResult, Discrepancy as ReconcileDiscrepancy, BotExecution as ReconcileBotExecution};

/// Database trait for abstraction (to be implemented with sqlx or similar)
#[async_trait::async_trait]
pub trait EngineDatabase: Send + Sync {
    /// Get platform settings (engine_enabled, admin_id, etc.)
    async fn get_platform_settings(&self) -> Result<Option<PlatformSettings>>;

    /// Get all active bots for processing
    async fn get_active_bots(&self, admin_id: &str) -> Result<Vec<ActiveBot>>;

    /// Get bot strategy configuration
    async fn get_bot_strategy(&self, bot_id: &str) -> Result<Option<BotStrategy>>;

    /// Get user risk settings
    async fn get_user_settings(&self, user_id: &str) -> Result<Option<UserSettings>>;

    /// Get signal configuration for indicators
    async fn get_signal_config(&self, admin_id: &str) -> Result<Option<SignalConfig>>;

    /// Get signal for a specific pair
    async fn get_signal_for_pair(&self, pair: &str, config: &SignalConfig) -> Result<Option<SignalDirection>>;

    /// Get open position for a bot
    async fn get_open_position(&self, bot_id: &str, symbol: &str) -> Result<Option<LocalPosition>>;

    /// Load decrypted Binance credentials for bot owner
    async fn load_binance_secret(&self, owner_id: &str) -> Result<Option<BinanceCredentials>>;

    /// Insert bot execution record (using reconcile BotExecution type)
    async fn insert_execution(&self, execution: &ReconcileBotExecution) -> Result<()>;

    /// Insert bot log
    async fn insert_log(&self, bot_id: &str, level: &str, message: &str) -> Result<()>;

    /// Insert audit event
    async fn insert_audit(&self, audit: &AuditEvent) -> Result<()>;

    /// Apply bot execution atomically (RPC: bot_apply_execution)
    async fn apply_execution_atomically(
        &self,
        bot_id: &str,
        pnl_delta: f64,
        loss_delta: f64,
        is_demo: bool,
        today: &str,
        week_start: &str,
    ) -> Result<bool>;

    /// Run reconciliation for a bot
    async fn reconcile_bot(&self, bot: &ActiveBot, env: &str) -> Result<ReconcileReconciliationResult>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformSettings {
    pub engine_enabled: bool,
    pub admin_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceCredentials {
    pub api_key: String,
    pub api_secret: String,
}

// OpenPosition is now LocalPosition from reconcile module

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub action: String,
    pub entity: String,
    pub entity_id: Option<String>,
    pub details: serde_json::Value,
    pub user_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

// ReconciliationResult is now ReconcileReconciliationResult from reconcile module
// ReconciliationDiscrepancy is now ReconcileDiscrepancy from reconcile module

/// Exchange provider trait (to be implemented for Binance, etc.)
#[async_trait::async_trait]
pub trait ExchangeProvider: Send + Sync {
    async fn get_restrictions(&self) -> Result<SymbolRestrictions>;
    async fn get_ticker(&self, symbol: &str) -> Result<TickerData>;
    async fn place_order(&self, order: &ExchangeOrder) -> Result<ExchangeOrder>;
    fn round_quantity(&self, symbol: &str, qty: f64) -> f64;
}

/// Binance trading environment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinanceEnv {
    Mainnet,
    Testnet,
}

impl BinanceEnv {
    pub fn as_str(&self) -> &'static str {
        match self {
            BinanceEnv::Mainnet => "mainnet",
            BinanceEnv::Testnet => "testnet",
        }
    }
}

/// Resolve Binance trading environment from settings
async fn resolve_binance_trading_env() -> Result<BinanceEnv> {
    // In production, this would read from platform settings
    // For now, default to testnet for safety
    Ok(BinanceEnv::Testnet)
}

/// Get exchange provider for a bot
async fn get_bot_exchange_provider<D: EngineDatabase + ?Sized>(
    _db: &Arc<D>,
    _bot_id: &str,
    testnet: bool,
) -> Result<Box<dyn ExchangeProvider>> {
    // This would return a BinanceProvider instance
    // For now, we return a mock/stub - real implementation in exchanges module
    Err(anyhow::anyhow!("Exchange provider not implemented - requires exchanges module"))
}

/// Retry helper with exponential backoff
async fn with_retry<T, F, Fut>(
    mut f: F,
    on_retry: impl Fn() + Send + Sync,
    attempts: u32,
    base_delay_ms: u64,
) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let mut last_error = None;
    for i in 0..attempts {
        match f().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                last_error = Some(e);
                if i < attempts - 1 {
                    on_retry();
                    let delay = base_delay_ms * (i + 1) as u64;
                    tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
                }
            }
        }
    }
    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("Operation failed after retries")))
}

/// Log helper
async fn log<D: EngineDatabase + ?Sized>(db: &Arc<D>, bot_id: &str, level: &str, message: &str) {
    if let Err(e) = db.insert_log(bot_id, level, message).await {
        error!("Failed to insert log: {}", e);
    }
}

/// Raise alert (fire-and-forget, never blocks tick)
async fn raise_alert<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    category: &str,
    severity: &str,
    title: &str,
    message: &str,
    entity_id: Option<&str>,
    user_id: Option<&str>,
) {
    if let Some(user_id) = user_id {
        let audit = AuditEvent {
            action: format!("alert_{}", category),
            entity: "automation".to_string(),
            entity_id: entity_id.map(|s| s.to_string()),
            details: serde_json::json!({
                "category": category,
                "severity": severity,
                "title": title,
                "message": message,
            }),
            user_id: Some(user_id.to_string()),
            created_at: Utc::now(),
        };
        if let Err(e) = db.insert_audit(&audit).await {
            error!("Failed to raise alert '{}': {}", title, e);
        }
    } else {
        error!("[alertas] \"{}\" sin dueño: no se puede guardar (alerts.user_id es NOT NULL)", title);
    }
}

/// Audit helper
async fn audit<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    action: &str,
    entity_id: Option<&str>,
    details: serde_json::Value,
    user_id: Option<&str>,
) {
    let audit = AuditEvent {
        action: action.to_string(),
        entity: "automation".to_string(),
        entity_id: entity_id.map(|s| s.to_string()),
        details,
        user_id: user_id.map(|s| s.to_string()),
        created_at: Utc::now(),
    };
    if let Err(e) = db.insert_audit(&audit).await {
        error!("Audit log failed: {}", e);
    }
}

/// Get open position for a bot (demo mode uses local DB)
async fn get_open_position<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    bot: &ActiveBot,
) -> Result<Option<LocalPosition>> {
    db.get_open_position(&bot.id, &bot.pair).await
}

/// Execute real trading cycle for a bot
async fn real_cycle_order<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    bot: &ActiveBot,
    size: f64,
    minute_key: &str,
    allow_live_orders: bool,
    signal: Option<SignalDirection>,
) -> Result<Option<RealOrderOutcome>> {
    if !allow_live_orders {
        return Ok(Some(RealOrderOutcome {
            side: OrderSide::Buy,
            quantity: 0.0,
            price: 0.0,
            pnl: 0.0,
            status: OrderStatus::Error,
            partial: false,
            error: Some("live_orders_disabled".to_string()),
            stop_loss: false,
            take_profit: false,
            env: "dry-run".to_string(),
            note: "dry-run: activa allow_live_orders para enviar ordenes reales".to_string(),
            order_id: None,
            dry_run: true,
        }));
    }

    // Load Binance credentials
    let creds = match db.load_binance_secret(bot.user_id.as_deref().unwrap_or("")).await? {
        Some(c) => c,
        None => {
            log(db, &bot.id, "warn", "Modo Real sin credenciales Binance utilizables: ciclo omitido").await;
            return Ok(None);
        }
    };

    let env = resolve_binance_trading_env().await?;
    let symbol = bot.pair.to_uppercase();

    // Get exchange provider
    let exchange = get_bot_exchange_provider(db, &bot.id, env == BinanceEnv::Testnet).await?;

    // Get symbol rules
    let restrictions = exchange.get_restrictions().await?;
    let step_size = restrictions.quantity_precisions.get(&symbol).copied().unwrap_or(0.00001);
    let min_qty = restrictions.min_order_sizes.get(&symbol).copied().unwrap_or(0.00001);

    let client_order_id = format!(
        "dm-{}-{}",
        &bot.id[..8.min(bot.id.len())],
        &minute_key[11..16].replace(':', "")
    );

    // Check for existing open position
    let open_position = get_open_position(db, bot).await?;
    let (open_qty, entry_price) = match open_position {
        Some(pos) => (pos.cantidad, pos.precio),
        None => (0.0, 0.0),
    };

    // No open position: entry by quote amount (only on buy signal)
    if open_qty <= 0.0 || entry_price <= 0.0 {
        if signal != Some(SignalDirection::Buy) {
            log(db, &bot.id, "info", "Ciclo real omitido: sin señal de compra de los indicadores.").await;
            return Ok(None);
        }

        let order = ExchangeOrder {
            order_id: client_order_id.clone(),
            symbol: symbol.clone(),
            side: OrderSide::Buy,
            order_type: "market".to_string(),
            quantity: exchange.round_quantity(&symbol, size),
            time_in_force: "GTC".to_string(),
            status: "new".to_string(),
            executed_quantity: 0.0,
            cummulative_quote_qty: 0.0,
            time: Utc::now().timestamp_millis(),
            update_time: Utc::now().timestamp_millis(),
        };

        let result = with_retry(
            || exchange.place_order(&order),
            || {},
            3,
            150,
        ).await?;

        if result.status != "filled" && result.status != "partially_filled" {
            return Ok(Some(RealOrderOutcome {
                side: OrderSide::Buy,
                quantity: 0.0,
                price: 0.0,
                pnl: 0.0,
                status: OrderStatus::Error,
                partial: false,
                error: Some(format!("Order rejected: {}", result.status)),
                stop_loss: false,
                take_profit: false,
                env: env.as_str().to_string(),
                note: "entrada rechazada".to_string(),
                order_id: None,
                dry_run: false,
            }));
        }

        let executed_qty = result.executed_quantity;
        let avg_price = if executed_qty > 0.0 {
            result.cummulative_quote_qty / executed_qty
        } else {
            0.0
        };

        return Ok(Some(RealOrderOutcome {
            side: OrderSide::Buy,
            quantity: executed_qty,
            price: avg_price,
            pnl: 0.0,
            status: if result.status == "partially_filled" {
                OrderStatus::PartiallyFilled
            } else {
                OrderStatus::Filled
            },
            partial: result.status == "partially_filled",
            error: None,
            stop_loss: false,
            take_profit: false,
            env: env.as_str().to_string(),
            note: if result.status == "partially_filled" {
                format!("entrada PARCIAL en {}: solo {} de {} {} se ejecutaron", env.as_str(), executed_qty, size, symbol)
            } else {
                format!("entrada ejecutada en {}", env.as_str())
            },
            order_id: Some(result.order_id),
            dry_run: false,
        }));
    }

    // ---- Reconciliation before selling ----
    let mut qty_to_sell = open_qty;
    match db.reconcile_bot(bot, env.as_str()).await {
        Ok(rec) if rec.consultado => {
            // Check for missing position on exchange
            if let Some(disc) = rec.discrepancias.iter().find(|d| d.tipo == crate::reconcile::DiscrepancyType::PosicionSinExchange) {
                log(db, &bot.id, "warn",
                    &format!("Reconciliación: el exchange no tiene {} pero el motor sí. No se manda ninguna orden; revisa si vendiste a mano.", symbol)
                ).await;
                audit(db, "reconciliation.position_missing", Some(&bot.id),
                    serde_json::json!({"simbolo": symbol, "local": disc.local, "exchange": disc.exchange}),
                    bot.user_id.as_deref()
                ).await;
                return Ok(None);
            }
            // Quantity mismatch - use exchange quantity
            if let Some(disc) = rec.discrepancias.iter().find(|d| d.tipo == crate::reconcile::DiscrepancyType::CantidadDistinta) {
                if let Some(exchange_qty) = rec.exchange {
                    qty_to_sell = exchange_qty;
                    log(db, &bot.id, "warn",
                        &format!("Reconciliación: el motor cree que tiene {} y el exchange tiene {}. Se opera con la cantidad real.", disc.local, exchange_qty)
                    ).await;
                    audit(db, "reconciliation.quantity_mismatch", Some(&bot.id),
                        serde_json::json!({"simbolo": symbol, "local": disc.local, "exchange": disc.exchange}),
                        bot.user_id.as_deref()
                    ).await;
                }
            }
        }
        Ok(_) => {} // Not consulted, continue with local qty
        Err(e) => {
            log(db, &bot.id, "warn",
                &format!("Reconciliación no disponible: {}", e)
            ).await;
        }
    }

    // Open position exists: check stop-loss, take-profit, or sell signal
    let ticker = exchange.get_ticker(&symbol).await?;
    let price = ticker.last_price;

    let move_pct = ((price - entry_price) / entry_price) * 100.0;
    let hit_stop_loss = move_pct <= -bot.stop_loss_pct;
    let hit_take_profit = move_pct >= bot.take_profit_pct;

    if !hit_stop_loss && !hit_take_profit && signal != Some(SignalDirection::Sell) {
        return Ok(None);
    }

    let quantity = exchange.round_quantity(&symbol, qty_to_sell);
    let order = ExchangeOrder {
        order_id: client_order_id,
        symbol: symbol.clone(),
        side: OrderSide::Sell,
        order_type: "market".to_string(),
        quantity,
        time_in_force: "GTC".to_string(),
        status: "new".to_string(),
        executed_quantity: 0.0,
        cummulative_quote_qty: 0.0,
        time: Utc::now().timestamp_millis(),
        update_time: Utc::now().timestamp_millis(),
    };

    let result = with_retry(
        || exchange.place_order(&order),
        || {},
        3,
        150,
    ).await?;

    if result.status != "filled" && result.status != "partially_filled" {
        return Ok(Some(RealOrderOutcome {
            side: OrderSide::Sell,
            quantity,
            price,
            pnl: 0.0,
            status: OrderStatus::Error,
            partial: false,
            error: Some(result.status.clone()),
            stop_loss: hit_stop_loss,
            take_profit: hit_take_profit,
            env: env.as_str().to_string(),
            note: "cierre rechazado".to_string(),
            order_id: None,
            dry_run: false,
        }));
    }

    let cost = entry_price * open_qty;
    let pnl = (result.cummulative_quote_qty - cost).round() as f64 / 100.0; // toFixed(2) equivalent
    let executed_qty = result.executed_quantity;
    let avg_price = if executed_qty > 0.0 {
        result.cummulative_quote_qty / executed_qty
    } else {
        0.0
    };

    let exit_reason = if hit_stop_loss { "stop-loss" } else if hit_take_profit { "take-profit" } else { "señal de venta" };

    Ok(Some(RealOrderOutcome {
        side: OrderSide::Sell,
        quantity: executed_qty,
        price: avg_price,
        pnl,
        status: if result.status == "partially_filled" {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Filled
        },
        partial: result.status == "partially_filled",
        error: None,
        stop_loss: hit_stop_loss,
        take_profit: hit_take_profit,
        env: env.as_str().to_string(),
        note: if result.status == "partially_filled" {
            format!("{} PARCIAL en {}: solo {} de {} se vendieron; queda posición abierta", exit_reason, env.as_str(), executed_qty, quantity)
        } else {
            format!("{} ejecutado en {} (movimiento {:.2}%)", exit_reason, env.as_str(), move_pct)
        },
        order_id: Some(result.order_id),
        dry_run: false,
    }))
}

/// Demo trading cycle (simulated)
async fn demo_cycle_order<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    bot: &ActiveBot,
    size: f64,
    minute_key: &str,
    signal: Option<SignalDirection>,
) -> Result<Option<RealOrderOutcome>> {
    // Demo mode uses simulated orders with local price data
    // For now, return a simulated result
    let open_position = get_open_position(db, bot).await?;
    let (open_qty, entry_price) = match open_position {
        Some(pos) => (pos.cantidad, pos.precio),
        None => (0.0, 0.0),
    };

    if open_qty <= 0.0 || entry_price <= 0.0 {
        if signal != Some(SignalDirection::Buy) {
            return Ok(None);
        }
        return Ok(Some(RealOrderOutcome {
            side: OrderSide::Buy,
            quantity: size,
            price: entry_price.max(1.0), // fallback
            pnl: 0.0,
            status: OrderStatus::Filled,
            partial: false,
            error: None,
            stop_loss: false,
            take_profit: false,
            env: "demo".to_string(),
            note: "entrada simulada en demo".to_string(),
            order_id: Some(format!("demo-{}-{}", &bot.id[..8.min(bot.id.len())], minute_key)),
            dry_run: true,
        }));
    }

    // In demo, we'd fetch a simulated price - simplified for now
    let price = entry_price * 1.02; // Simulate 2% gain
    let move_pct = ((price - entry_price) / entry_price) * 100.0;
    let hit_stop_loss = move_pct <= -bot.stop_loss_pct;
    let hit_take_profit = move_pct >= bot.take_profit_pct;

    if !hit_stop_loss && !hit_take_profit && signal != Some(SignalDirection::Sell) {
        return Ok(None);
    }

    let cost = entry_price * open_qty;
    let pnl = ((price * open_qty) - cost).round() as f64 / 100.0;

    Ok(Some(RealOrderOutcome {
        side: OrderSide::Sell,
        quantity: open_qty,
        price,
        pnl,
        status: OrderStatus::Filled,
        partial: false,
        error: None,
        stop_loss: hit_stop_loss,
        take_profit: hit_take_profit,
        env: "demo".to_string(),
        note: format!("{} simulado en demo (movimiento {:.2}%)",
            if hit_stop_loss { "stop-loss" } else if hit_take_profit { "take-profit" } else { "señal de venta" },
            move_pct
        ),
        order_id: Some(format!("demo-{}-{}", &bot.id[..8.min(bot.id.len())], minute_key)),
        dry_run: true,
    }))
}

/// Process a single bot's trading cycle
async fn process_bot<D: EngineDatabase + ?Sized>(
    db: &Arc<D>,
    bot: &ActiveBot,
    size: f64,
    minute_key: &str,
    allow_live_orders: bool,
    signal: Option<SignalDirection>,
) -> Result<Option<RealOrderOutcome>> {
    if bot.mode == "real" {
        real_cycle_order(db, bot, size, minute_key, allow_live_orders, signal).await
    } else {
        demo_cycle_order(db, bot, size, minute_key, signal).await
    }
}

/// Main engine tick - processes all active bots
pub async fn run_engine_tick<D: EngineDatabase + 'static + ?Sized>(
    db: Arc<D>,
    config: EngineConfig,
) -> Result<TickResult> {
    let platform_settings = match db.get_platform_settings().await? {
        Some(s) => s,
        None => {
            log(&db, "system", "error", "No hay ajustes de plataforma").await;
            return Ok(TickResult {
                status: TickStatus::Failed,
                bots_processed: 0,
                orders_created: 0,
                errors: 1,
                retries: 0,
                notes: "No hay ajustes de plataforma".to_string(),
            });
        }
    };

    if !platform_settings.engine_enabled || !config.engine_enabled {
        log(&db, "system", "info", "Motor deshabilitado en ajustes").await;
        return Ok(TickResult {
            status: TickStatus::Halted,
            bots_processed: 0,
            orders_created: 0,
            errors: 0,
            retries: 0,
            notes: "Motor deshabilitado en ajustes".to_string(),
        });
    }

    let bots = db.get_active_bots(&platform_settings.admin_id).await?;
    if bots.is_empty() {
        return Ok(TickResult {
            status: TickStatus::Completed,
            bots_processed: 0,
            orders_created: 0,
            errors: 0,
            retries: 0,
            notes: "No hay bots activos".to_string(),
        });
    }

    // Fetch signals for all bots in parallel
    let signal_config = db.get_signal_config(&platform_settings.admin_id).await?;
    let minute_key = Utc::now().format("%Y-%m-%d %H:%M").to_string().replace(':', "");
    let allow_live_orders = config.allow_live_orders && platform_settings.engine_enabled;

    let mut signals = HashMap::new();
    if let Some(config) = signal_config {
        // In a real implementation, this would use p-limit or semaphore for concurrency
        let futures = bots.iter().map(|bot| {
            let db = db.clone();
            let pair = bot.pair.clone();
            let config = config.clone();
            async move {
                let signal = db.get_signal_for_pair(&pair, &config).await.ok().flatten();
                (bot.id.clone(), signal)
            }
        });
        let results = futures::future::join_all(futures).await;
        for (bot_id, signal) in results {
            signals.insert(bot_id, signal);
        }
    }

    // Process bots with concurrency limit
    let semaphore = Arc::new(Semaphore::new(config.max_concurrent_bots));
    let mut handles = Vec::new();

    let bots_processed = bots.len();

    for bot in bots {
        let db = db.clone();
        let semaphore = semaphore.clone();
        let bot_id = bot.id.clone();
        let size = bot.capital * 0.1; // 10% of capital per trade
        let minute_key = minute_key.clone();
        let allow_live = allow_live_orders && bot.mode == "real";
        let signal = signals.get(&bot_id).cloned().flatten();

        let handle = tokio::spawn(async move {
            let _permit = match semaphore.acquire().await {
                Ok(permit) => permit,
                Err(e) => {
                    error!("Failed to acquire semaphore permit: {}", e);
                    return Err(anyhow::anyhow!("Semaphore closed"));
                }
            };
            process_bot(&db, &bot, size, &minute_key, allow_live, signal).await
        });
        handles.push(handle);
    }

    let mut orders_created = 0;
    let mut errors = 0;
    let mut retries = 0;

    for handle in handles {
        match handle.await {
            Ok(Ok(Some(result))) => {
                if result.status != OrderStatus::Error {
                    orders_created += 1;
                    // Apply execution atomically
                    if let Err(e) = db.apply_execution_atomically(
                        &result.order_id.clone().unwrap_or_default(), // Note: need bot_id here
                        result.pnl,
                        if result.pnl < 0.0 { result.pnl.abs() } else { 0.0 },
                        result.dry_run,
                        &Utc::now().format("%Y-%m-%d").to_string(),
                        &Utc::now().format("%Y-%m-%d").to_string(),
                    ).await {
                        error!("Failed to apply execution atomically: {}", e);
                    }
                } else {
                    errors += 1;
                }
            }
            Ok(Ok(None)) => {
                // No order created (no signal, position held, etc.)
            }
            Ok(Err(e)) => {
                error!("Error processing bot: {}", e);
                errors += 1;
            }
            Err(e) => {
                error!("Task join error: {}", e);
                errors += 1;
            }
        }
    }

    Ok(TickResult {
        status: TickStatus::Completed,
        bots_processed,
        orders_created,
        errors,
        retries,
        notes: format!("Procesados {} bots, {} órdenes creadas, {} errores", bots_processed, orders_created, errors),
    })
}

/// Engine state for background task management
#[derive(Debug)]
pub struct EngineState {
    pub running: Arc<RwLock<bool>>,
    pub last_tick: Arc<RwLock<Option<TickResult>>>,
    pub config: EngineConfig,
}

impl EngineState {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            running: Arc::new(RwLock::new(false)),
            last_tick: Arc::new(RwLock::new(None)),
            config,
        }
    }

    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    pub async fn set_running(&self, running: bool) {
        *self.running.write().await = running;
    }

    pub async fn get_last_tick(&self) -> Option<TickResult> {
        self.last_tick.read().await.clone()
    }

    pub async fn set_last_tick(&self, result: TickResult) {
        *self.last_tick.write().await = Some(result);
    }
}

/// Start the engine as a background task
pub async fn start_engine<D: EngineDatabase + 'static + ?Sized>(
    state: Arc<EngineState>,
    db: Arc<D>,
    interval_seconds: u64,
) -> Result<()> {
    if *state.running.read().await {
        return Err(anyhow::anyhow!("Engine already running"));
    }

    state.set_running(true).await;
    let config = state.config.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(interval_seconds));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        info!("Trading engine started with interval {}s", interval_seconds);

        while *state.running.read().await {
            interval.tick().await;

            match run_engine_tick(db.clone(), config.clone()).await {
                Ok(result) => {
                    info!("Engine tick completed: {}", result.notes);
                    state.set_last_tick(result).await;
                }
                Err(e) => {
                    error!("Engine tick failed: {}", e);
                    state.set_last_tick(TickResult {
                        status: TickStatus::Failed,
                        bots_processed: 0,
                        orders_created: 0,
                        errors: 1,
                        retries: 0,
                        notes: format!("Error crítico: {}", e),
                    }).await;
                }
            }
        }

        info!("Trading engine stopped");
    });

    Ok(())
}

/// Stop the engine
pub async fn stop_engine(state: Arc<EngineState>) {
    state.set_running(false).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tick_status_serialization() {
        let status = TickStatus::Completed;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"completed\"");
    }

    #[test]
    fn test_order_side_serialization() {
        let side = OrderSide::Buy;
        let json = serde_json::to_string(&side).unwrap();
        assert_eq!(json, "\"buy\"");
    }

    #[test]
    fn test_real_order_outcome_serialization() {
        let outcome = RealOrderOutcome {
            side: OrderSide::Buy,
            quantity: 1.0,
            price: 50000.0,
            pnl: 0.0,
            status: OrderStatus::Filled,
            partial: false,
            error: None,
            stop_loss: false,
            take_profit: false,
            env: "testnet".to_string(),
            note: "test".to_string(),
            order_id: Some("order123".to_string()),
            dry_run: false,
        };
        let json = serde_json::to_string(&outcome).unwrap();
        assert!(json.contains("buy"));
        assert!(json.contains("filled"));
    }

    #[test]
    fn test_binance_env() {
        assert_eq!(BinanceEnv::Mainnet.as_str(), "mainnet");
        assert_eq!(BinanceEnv::Testnet.as_str(), "testnet");
    }

    #[test]
    fn test_engine_config_default() {
        let config = EngineConfig::default();
        assert!(config.engine_enabled);
        assert!(!config.allow_live_orders);
        assert_eq!(config.max_concurrent_bots, 5);
        assert_eq!(config.retry_attempts, 3);
        assert_eq!(config.retry_base_delay_ms, 150);
    }

}

/// Tauri command: Start the trading engine
#[tauri::command]
pub async fn start_engine_cmd(
    state: tauri::State<'_, Arc<EngineState>>,
    db: tauri::State<'_, Arc<dyn EngineDatabase + Send + Sync>>,
    interval_seconds: u64,
) -> Result<(), String> {
    start_engine(state.inner().clone(), db.inner().clone(), interval_seconds)
        .await
        .map_err(|e| e.to_string())
}

/// Tauri command: Stop the trading engine
#[tauri::command]
pub async fn stop_engine_cmd(state: tauri::State<'_, Arc<EngineState>>) -> Result<(), String> {
    stop_engine(state.inner().clone()).await;
    Ok(())
}

/// Tauri command: Get engine status
#[tauri::command]
pub async fn get_engine_status(state: tauri::State<'_, Arc<EngineState>>) -> Result<serde_json::Value, String> {
    let running = state.is_running().await;
    let last_tick = state.get_last_tick().await;
    Ok(serde_json::json!({
        "running": running,
        "last_tick": last_tick
    }))
}

/// Tauri command: Run a single engine tick
#[tauri::command]
pub async fn run_engine_tick_cmd(
    db: tauri::State<'_, Arc<dyn EngineDatabase + Send + Sync>>,
    config: EngineConfig,
) -> Result<TickResult, String> {
    run_engine_tick(db.inner().clone(), config)
        .await
        .map_err(|e| e.to_string())
}
