//! Database Layer - Supabase/PostgreSQL integration using sqlx
//!
//! Provides async database operations for the trading engine.

use anyhow::{Context, Result};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{Pool, Postgres, Row};
use std::sync::Arc;

use crate::engine::{
    ActiveBot, AuditEvent, BinanceCredentials, BotStrategy, EngineDatabase,
    PlatformSettings, UserSettings,
};
use crate::reconcile::{
    BotExecution, BotReconciliable, DiscrepancyType, LocalPosition, ReconciliationResult,
};
use crate::signal::{SignalConfig, SignalDirection};

/// Database connection pool wrapper
pub type DbPool = Pool<Postgres>;

/// Create database pool from environment
pub async fn create_pool() -> Result<DbPool> {
    let database_url = std::env::var("DATABASE_URL")
        .context("DATABASE_URL must be set")?;

    let pool = Pool::<Postgres>::connect(&database_url).await
        .context("Failed to connect to database")?;

    // Run migrations (optional - requires migrations directory to exist)
    if std::path::Path::new("./migrations").exists() {
        sqlx::migrate!("./migrations").run(&pool).await
            .context("Failed to run migrations")?;
    } else {
        // Migrations directory not found - skipping migration
        // In production, ensure migrations directory exists
        eprintln!("Warning: migrations directory not found, skipping migrations");
    }

    Ok(pool)
}

/// Database implementation using sqlx
pub struct SqlxDatabase {
    pool: Arc<DbPool>,
}

impl SqlxDatabase {
    pub fn new(pool: DbPool) -> Self {
        Self {
            pool: Arc::new(pool),
        }
    }

    pub fn pool(&self) -> &DbPool {
        &self.pool
    }
}

#[async_trait]
impl EngineDatabase for SqlxDatabase {
    async fn get_platform_settings(&self) -> Result<Option<PlatformSettings>> {
        let row = sqlx::query(
            "SELECT engine_enabled, admin_id FROM platform_settings LIMIT 1"
        )
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.map(|r| PlatformSettings {
            engine_enabled: r.get("engine_enabled"),
            admin_id: r.get("admin_id"),
        }))
    }

    async fn get_active_bots(&self, admin_id: &str) -> Result<Vec<ActiveBot>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, pair, stop_loss_pct, take_profit_pct,
                   user_id, mode, capital, max_capital
            FROM bots
            WHERE is_active = true AND (user_id = $1 OR $1 = 'admin')
            "#
        )
        .bind(admin_id)
        .fetch_all(self.pool.as_ref())
        .await?;

        Ok(rows.into_iter().map(|r| ActiveBot {
            id: r.get("id"),
            name: r.get("name"),
            pair: r.get("pair"),
            stop_loss_pct: r.get("stop_loss_pct"),
            take_profit_pct: r.get("take_profit_pct"),
            user_id: r.get("user_id"),
            mode: r.get("mode"),
            capital: r.get("capital"),
            max_capital: r.get("max_capital"),
        }).collect())
    }

    async fn get_bot_strategy(&self, bot_id: &str) -> Result<Option<BotStrategy>> {
        let row = sqlx::query(
            "SELECT bot_id, indicator_ids, strategy_id, params, consecutive_wins, consecutive_losses, martingale_level FROM engine_strategies WHERE bot_id = $1"
        )
        .bind(bot_id)
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.map(|r| BotStrategy {
            bot_id: r.get("bot_id"),
            indicator_ids: r.get("indicator_ids"),
            strategy_id: r.get("strategy_id"),
            params: r.get("params"),
            consecutive_wins: r.get::<Option<i32>, _>("consecutive_wins"),
            consecutive_losses: r.get::<Option<i32>, _>("consecutive_losses"),
            martingale_level: r.get::<Option<i32>, _>("martingale_level"),
        }))
    }

    async fn get_user_settings(&self, user_id: &str) -> Result<Option<UserSettings>> {
        let row = sqlx::query(
            "SELECT id, user_id, global_max_capital, max_pair_concentration_pct, global_max_daily_loss, global_max_weekly_drawdown_pct FROM ajustes_usuario WHERE user_id = $1"
        )
        .bind(user_id)
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.map(|r| UserSettings {
            id: r.get("id"),
            user_id: r.get("user_id"),
            global_max_capital: r.get("global_max_capital"),
            max_pair_concentration_pct: r.get("max_pair_concentration_pct"),
            global_max_daily_loss: r.get("global_max_daily_loss"),
            global_max_weekly_drawdown_pct: r.get("global_max_weekly_drawdown_pct"),
        }))
    }

    async fn get_signal_config(&self, admin_id: &str) -> Result<Option<SignalConfig>> {
        let row = sqlx::query(
            "SELECT config FROM signal_configs WHERE user_id = $1 ORDER BY updated_at DESC LIMIT 1"
        )
        .bind(admin_id)
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.and_then(|r| {
            let config_json: serde_json::Value = r.get("config");
            serde_json::from_value(config_json).ok()
        }))
    }

    async fn get_signal_for_pair(&self, pair: &str, config: &SignalConfig) -> Result<Option<SignalDirection>> {
        // This would call the signal generation logic
        // For now, we return a placeholder that uses the signal module
        // The actual implementation would use the signal::get_signal function
        Ok(None) // Placeholder - actual implementation uses signal module
    }

    async fn get_open_position(&self, bot_id: &str, symbol: &str) -> Result<Option<LocalPosition>> {
        let row = sqlx::query(
            r#"
            SELECT side, quantity, price
            FROM bot_executions
            WHERE bot_id = $1 AND symbol = $2
            AND status IN ('filled', 'simulated', 'partially_filled')
            ORDER BY created_at DESC
            LIMIT 1
            "#
        )
        .bind(bot_id)
        .bind(symbol)
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.and_then(|r| {
            let side: String = r.get("side");
            if side != "buy" {
                return None;
            }
            let quantity: f64 = r.get("quantity");
            let price: f64 = r.get("price");
            if quantity > 0.0 && price > 0.0 {
                Some(LocalPosition { cantidad: quantity, precio: price })
            } else {
                None
            }
        }))
    }

    async fn load_binance_secret(&self, owner_id: &str) -> Result<Option<BinanceCredentials>> {
        let row = sqlx::query(
            "SELECT api_key_encrypted, api_secret_encrypted FROM exchange_credentials WHERE user_id = $1 AND exchange = 'binance'"
        )
        .bind(owner_id)
        .fetch_optional(self.pool.as_ref())
        .await?;

        row.map(|r| {
            // Decrypt using crypto module (now sync)
            let api_key_encrypted: String = r.get("api_key_encrypted");
            let api_secret_encrypted: String = r.get("api_secret_encrypted");
            let api_key = crate::crypto::decrypt_secret(api_key_encrypted)
                .map_err(|e| anyhow::anyhow!("Failed to decrypt API key: {}", e))?;
            let api_secret = crate::crypto::decrypt_secret(api_secret_encrypted)
                .map_err(|e| anyhow::anyhow!("Failed to decrypt API secret: {}", e))?;
            Ok(BinanceCredentials {
                api_key,
                api_secret,
            })
        }).transpose()
    }

    async fn insert_execution(&self, execution: &BotExecution) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO bot_executions (
                bot_id, bot_name, idempotency_key, mode, side, symbol,
                quantity, price, pnl, status, attempts, error,
                exchange_order_id, signal_indicators, signal_reason, signal_at, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            "#
        )
        .bind(&execution.bot_id)
        .bind(&execution.bot_name)
        .bind(&execution.idempotency_key)
        .bind(&execution.mode)
        .bind(&execution.side)
        .bind(&execution.symbol)
        .bind(execution.quantity)
        .bind(execution.price)
        .bind(execution.pnl)
        .bind(&execution.status)
        .bind(execution.attempts as i32)
        .bind(&execution.error)
        .bind(&execution.exchange_order_id)
        .bind(&execution.signal_indicators)
        .bind(&execution.signal_reason)
        .bind(&execution.signal_at)
        .bind(execution.created_at)
        .execute(self.pool.as_ref())
        .await?;

        Ok(())
    }

    async fn insert_log(&self, bot_id: &str, level: &str, message: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO bot_logs (bot_id, level, message, created_at) VALUES ($1, $2, $3, $4)"
        )
        .bind(bot_id)
        .bind(level)
        .bind(message)
        .bind(Utc::now())
        .execute(self.pool.as_ref())
        .await?;

        Ok(())
    }

    async fn insert_audit(&self, audit: &AuditEvent) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO audit_events (action, entity, entity_id, details, user_id, created_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#
        )
        .bind(&audit.action)
        .bind(&audit.entity)
        .bind(&audit.entity_id)
        .bind(&audit.details)
        .bind(&audit.user_id)
        .bind(audit.created_at)
        .execute(self.pool.as_ref())
        .await?;

        Ok(())
    }

    async fn apply_execution_atomically(
        &self,
        bot_id: &str,
        pnl_delta: f64,
        loss_delta: f64,
        is_demo: bool,
        today: &str,
        week_start: &str,
    ) -> Result<bool> {
        // Call the bot_apply_execution RPC function
        let result = sqlx::query(
            "SELECT bot_apply_execution($1, $2, $3, $4, $5, $6)"
        )
        .bind(bot_id)
        .bind(pnl_delta)
        .bind(loss_delta)
        .bind(is_demo)
        .bind(today)
        .bind(week_start)
        .fetch_one(self.pool.as_ref())
        .await?;

        Ok(result.get(0))
    }

    async fn reconcile_bot(&self, bot: &ActiveBot, env: &str) -> Result<ReconciliationResult> {
        // This would call the reconciliation logic
        // For now, return a placeholder
        let local = self.get_open_position(&bot.id, &bot.pair).await?;

        Ok(ReconciliationResult {
            discrepancias: vec![],
            local,
            exchange: None,
            consultado: false,
        })
    }
}

// Additional database operations for reconciliation
#[async_trait]
impl crate::reconcile::ReconciliationDatabase for SqlxDatabase {
    async fn get_local_position(
        &self,
        bot_id: &str,
        pair: &str,
    ) -> Result<Option<LocalPosition>> {
        self.get_open_position(bot_id, pair).await
    }

    async fn get_recent_executions(
        &self,
        bot_id: &str,
        symbol: &str,
        limit: usize,
    ) -> Result<Vec<BotExecution>> {
        let rows = sqlx::query(
            r#"
            SELECT bot_id, bot_name, idempotency_key, mode, side, symbol,
                   quantity, price, pnl, status, attempts, error,
                   exchange_order_id, signal_indicators, signal_reason, signal_at, created_at
            FROM bot_executions
            WHERE bot_id = $1 AND symbol = $2
            ORDER BY created_at DESC
            LIMIT $3
            "#
        )
        .bind(bot_id)
        .bind(symbol)
        .bind(limit as i64)
        .fetch_all(self.pool.as_ref())
        .await?;

        Ok(rows.into_iter().map(|r| BotExecution {
            bot_id: r.get("bot_id"),
            bot_name: r.get("bot_name"),
            idempotency_key: r.get("idempotency_key"),
            mode: r.get("mode"),
            side: r.get("side"),
            symbol: r.get("symbol"),
            quantity: r.get("quantity"),
            price: r.get("price"),
            pnl: r.get("pnl"),
            status: r.get("status"),
            attempts: r.get::<i32, _>("attempts") as u32,
            error: r.get("error"),
            exchange_order_id: r.get("exchange_order_id"),
            signal_indicators: r.get("signal_indicators"),
            signal_reason: r.get("signal_reason"),
            signal_at: r.get("signal_at"),
            created_at: r.get("created_at"),
        }).collect())
    }

    async fn insert_execution(&self, execution: &BotExecution) -> Result<()> {
        EngineDatabase::insert_execution(self, execution).await
    }

    async fn check_execution_by_idempotency(
        &self,
        bot_id: &str,
        symbol: &str,
        idempotency_key: &str,
    ) -> Result<bool> {
        let row = sqlx::query(
            "SELECT 1 FROM bot_executions WHERE bot_id = $1 AND symbol = $2 AND idempotency_key = $3 LIMIT 1"
        )
        .bind(bot_id)
        .bind(symbol)
        .bind(idempotency_key)
        .fetch_optional(self.pool.as_ref())
        .await?;

        Ok(row.is_some())
    }
}