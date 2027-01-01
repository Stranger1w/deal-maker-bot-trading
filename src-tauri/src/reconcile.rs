//! Reconciliation Module - Local state vs Exchange state
//!
//! Port of reconciliacion.ts and reconciliacion.server.ts to Rust.
//! Pure comparison logic + server-side exchange queries.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Local position according to bot's last execution
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LocalPosition {
    /// Quantity of base asset
    pub cantidad: f64,
    /// Entry price
    pub precio: f64,
}

/// Discrepancy types between local and exchange state
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DiscrepancyType {
    /// Motor believes there's a position but exchange has none
    PosicionSinExchange,
    /// Exchange has a position motor doesn't know about
    SinPosicionLocal,
    /// Quantities don't match
    CantidadDistinta,
}

/// Discrepancy between local and exchange position
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discrepancy {
    pub tipo: DiscrepancyType,
    pub detalle: String,
    /// Local quantity (what motor believes)
    pub local: f64,
    /// Exchange quantity (real)
    pub exchange: f64,
}

/// Tolerance for quantity comparison
pub const TOLERANCIA: f64 = 1e-8;

/// Compare local position with exchange quantity
///
/// Pure function - testable without exchange access
pub fn comparar_posicion(
    local: Option<LocalPosition>,
    exchange: Option<f64>,
) -> Vec<Discrepancy> {
    let exchange = exchange.unwrap_or(0.0);

    if exchange.is_nan() || exchange.is_infinite() {
        return vec![Discrepancy {
            tipo: DiscrepancyType::SinPosicionLocal,
            detalle: "No se pudo consultar el exchange: la posición no se ha comprobado.".to_string(),
            local: local.as_ref().map(|p| p.cantidad).unwrap_or(0.0),
            exchange: 0.0,
        }];
    }

    let mut discrepancias = Vec::new();

    let local_cantidad = local.as_ref().map(|p| p.cantidad).unwrap_or(0.0);

    // No local position but exchange has one
    if local_cantidad <= TOLERANCIA {
        if exchange > TOLERANCIA {
            discrepancias.push(Discrepancy {
                tipo: DiscrepancyType::SinPosicionLocal,
                detalle: format!(
                    "El exchange tiene {} y el motor no registra ninguna posición: puede ser una compra manual.",
                    exchange
                ),
                local: 0.0,
                exchange,
            });
        }
        return discrepancias;
    }

    // Local position exists but exchange has none
    if exchange <= TOLERANCIA {
        discrepancias.push(Discrepancy {
            tipo: DiscrepancyType::PosicionSinExchange,
            detalle: format!(
                "El motor cree que tiene {} y el exchange no tiene nada: la posición ya no existe.",
                local_cantidad
            ),
            local: local_cantidad,
            exchange: 0.0,
        });
        return discrepancias;
    }

    // Both exist but quantities differ
    if (exchange - local_cantidad).abs() > TOLERANCIA {
        discrepancias.push(Discrepancy {
            tipo: DiscrepancyType::CantidadDistinta,
            detalle: format!(
                "El motor cree que tiene {} y el exchange tiene {}: la posición no cuadra.",
                local_cantidad, exchange
            ),
            local: local_cantidad,
            exchange,
        });
    }

    discrepancias
}

/// Bot that can be reconciled
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotReconciliable {
    pub id: String,
    pub name: String,
    pub pair: String,
    pub mode: String,
    pub user_id: Option<String>,
}

/// Reconciliation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationResult {
    pub discrepancias: Vec<Discrepancy>,
    pub local: Option<LocalPosition>,
    pub exchange: Option<f64>,
    pub consultado: bool,
}

/// Pending order discrepancy
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo")]
pub enum PendingOrderDiscrepancy {
    OrdenLlenaNoRegistrada {
        detalle: String,
        order_id: String,
        client_order_id: String,
        lado: String,
        cantidad: f64,
        precio: f64,
        ejecutado: f64,
        quote_qty: f64,
    },
    OrdenCanceladaTimeout {
        detalle: String,
        order_id: String,
        client_order_id: String,
        lado: String,
        cantidad: f64,
        precio: f64,
        ejecutado: f64,
        quote_qty: f64,
    },
    OrdenAbiertaReciente {
        detalle: String,
        order_id: String,
        client_order_id: String,
        lado: String,
        cantidad: f64,
        precio: f64,
        ejecutado: f64,
        quote_qty: f64,
    },
}

/// Pending orders reconciliation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingOrdersResult {
    pub consultado: bool,
    pub discrepancias: Vec<PendingOrderDiscrepancy>,
}

/// Open order from exchange
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenOrder {
    pub order_id: String,
    pub client_order_id: Option<String>,
    pub side: String,
    pub quantity: f64,
    pub price: f64,
    pub time: i64,
}

/// Order status from exchange
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderStatus {
    pub order_id: String,
    pub client_order_id: String,
    pub status: String,
    pub executed_qty: f64,
    pub cummulative_quote_qty: f64,
}

/// Exchange client trait for Binance operations
#[async_trait::async_trait]
pub trait BinanceExchangeClient: Send + Sync {
    async fn get_open_orders(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
    ) -> Result<Option<Vec<OpenOrder>>>;

    async fn get_order_status(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
        order_id: &str,
        client_order_id: &str,
    ) -> Result<Option<OrderStatus>>;

    async fn cancel_order(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
        order_id: &str,
        client_order_id: &str,
    ) -> Result<bool>;

    async fn get_balance(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        asset: &str,
    ) -> Result<Option<f64>>;
}

/// Extract base asset from trading pair (e.g., BTCUSDT -> BTC)
pub fn base_asset_de(pair: &str) -> String {
    let pair = pair.to_uppercase();
    // Remove common quote assets to get base asset
    let quote_assets = ["USDT", "USDC", "BUSD", "FDUSD", "TUSD", "BTC", "ETH", "BNB", "EUR"];
    for quote in quote_assets {
        if pair.ends_with(quote) {
            return pair[..pair.len() - quote.len()].to_string();
        }
    }
    // Fallback: assume last 4 chars are quote (e.g., USDT)
    if pair.len() > 4 {
        pair[..pair.len() - 4].to_string()
    } else {
        pair
    }
}

/// Read local position from database
#[async_trait::async_trait]
pub trait ReconciliationDatabase: Send + Sync {
    async fn get_local_position(
        &self,
        bot_id: &str,
        pair: &str,
    ) -> Result<Option<LocalPosition>>;

    async fn get_recent_executions(
        &self,
        bot_id: &str,
        symbol: &str,
        limit: usize,
    ) -> Result<Vec<BotExecution>>;

    async fn insert_execution(&self, execution: &BotExecution) -> Result<()>;

    async fn check_execution_by_idempotency(
        &self,
        bot_id: &str,
        symbol: &str,
        idempotency_key: &str,
    ) -> Result<bool>;
}

use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotExecution {
    pub bot_id: String,
    pub bot_name: String,
    pub idempotency_key: String,
    pub mode: String,
    pub side: String,
    pub symbol: String,
    pub quantity: f64,
    pub price: f64,
    pub pnl: f64,
    pub status: String,
    pub attempts: u32,
    pub error: Option<String>,
    pub exchange_order_id: Option<String>,
    pub signal_indicators: Vec<String>,
    pub signal_reason: String,
    pub signal_at: String,
    pub created_at: DateTime<Utc>,
}

/// Binance credentials
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceCredentials {
    pub api_key: String,
    pub api_secret: String,
}

/// Reconcile a single bot's position against exchange
pub async fn reconciliar_bot<D: ReconciliationDatabase, C: BinanceExchangeClient>(
    db: &D,
    exchange: &C,
    bot: &BotReconciliable,
    env: &str,
    credentials: &BinanceCredentials,
) -> Result<ReconciliationResult> {
    // Read local position
    let local = db.get_local_position(&bot.id, &bot.pair).await?;

    // Only meaningful in real mode
    if bot.mode != "real" {
        return Ok(ReconciliationResult {
            discrepancias: vec![],
            local,
            exchange: None,
            consultado: false,
        });
    }

    if bot.user_id.is_none() {
        return Ok(ReconciliationResult {
            discrepancias: vec![],
            local,
            exchange: None,
            consultado: false,
        });
    }

    // Get base asset from pair
    let asset = base_asset_de(&bot.pair);

    // Query exchange balance
    let exchange_balance = exchange
        .get_balance(env, &credentials.api_key, &credentials.api_secret, &asset)
        .await?;

    // Compare positions
    let discrepancias = comparar_posicion(local.clone(), exchange_balance);

    Ok(ReconciliationResult {
        discrepancias,
        local,
        exchange: exchange_balance,
        consultado: exchange_balance.is_some(),
    })
}

/// Reconcile pending orders for a bot
pub async fn reconciliar_ordenes_pendientes_bot<D: ReconciliationDatabase, C: BinanceExchangeClient>(
    db: &D,
    exchange: &C,
    bot: &BotReconciliable,
    env: &str,
    credentials: &BinanceCredentials,
    timeout_horas: u64,
) -> Result<PendingOrdersResult> {
    // Only meaningful in real mode
    if bot.mode != "real" || bot.user_id.is_none() {
        return Ok(PendingOrdersResult {
            consultado: false,
            discrepancias: vec![],
        });
    }

    let simbolo = bot.pair.to_uppercase();
    let bot_prefix = format!("dm-{}-", &bot.id[..8.min(bot.id.len())]);

    // Get open orders from exchange
    let open_orders = match exchange
        .get_open_orders(env, &credentials.api_key, &credentials.api_secret, &simbolo)
        .await?
    {
        Some(orders) => orders,
        None => {
            return Ok(PendingOrdersResult {
                consultado: false,
                discrepancias: vec![],
            });
        }
    };

    // Filter orders belonging to this bot
    let bot_orders: Vec<_> = open_orders
        .into_iter()
        .filter(|o| {
            o.client_order_id
                .as_ref()
                .map(|cid| cid.starts_with(&bot_prefix))
                .unwrap_or(false)
        })
        .collect();

    let mut discrepancias = Vec::new();
    let now = chrono::Utc::now().timestamp_millis();
    let timeout_ms = timeout_horas * 60 * 60 * 1000;

    for order in &bot_orders {
        let side = order.side.to_lowercase();
        let cantidad = order.quantity;
        let precio = order.price;
        let client_order_id = order.client_order_id.clone().unwrap_or_default();

        // Check current order status
        let status = match exchange
            .get_order_status(
                env,
                &credentials.api_key,
                &credentials.api_secret,
                &simbolo,
                &order.order_id,
                &client_order_id,
            )
            .await?
        {
            Some(s) => s,
            None => continue,
        };

        if status.status == "FILLED" || status.status == "PARTIALLY_FILLED" {
            // Check if already registered in local DB
            let already_registered = db
                .check_execution_by_idempotency(&bot.id, &simbolo, &client_order_id)
                .await?;

            if !already_registered {
                // Register the execution
                let created_at = chrono::DateTime::from_timestamp_millis(order.time)
                    .unwrap_or_else(|| Utc::now());
                let execution = BotExecution {
                    bot_id: bot.id.clone(),
                    bot_name: bot.name.clone(),
                    idempotency_key: client_order_id.clone(),
                    mode: bot.mode.clone(),
                    side: side.clone(),
                    symbol: simbolo.clone(),
                    quantity: order.quantity,
                    price: order.price,
                    pnl: 0.0,
                    status: if status.status == "FILLED" {
                        "filled"
                    } else {
                        "partially_filled"
                    }
                    .to_string(),
                    attempts: 1,
                    error: None,
                    exchange_order_id: Some(order.order_id.clone()),
                    signal_indicators: vec![],
                    signal_reason: "orden_pendiente_reconciliada".to_string(),
                    signal_at: created_at.to_rfc3339(),
                    created_at,
                };

                db.insert_execution(&execution).await?;

                discrepancias.push(PendingOrderDiscrepancy::OrdenLlenaNoRegistrada {
                    detalle: format!(
                        "Orden {} ({}) {} pero no estaba registrada en bot_executions",
                        order.order_id, client_order_id, status.status
                    ),
                    order_id: order.order_id.clone(),
                    client_order_id,
                    lado: side,
                    cantidad,
                    precio,
                    ejecutado: status.executed_qty,
                    quote_qty: status.cummulative_quote_qty,
                });
            }
        } else if status.status == "NEW" || status.status == "PARTIALLY_FILLED" {
            let age_ms = now - order.time;
            if age_ms > timeout_ms as i64 {
                // Cancel old order
                let cancelled = exchange
                    .cancel_order(
                        env,
                        &credentials.api_key,
                        &credentials.api_secret,
                        &simbolo,
                        &order.order_id,
                        &client_order_id,
                    )
                    .await?;

                if cancelled {
                    discrepancias.push(PendingOrderDiscrepancy::OrdenCanceladaTimeout {
                        detalle: format!(
                            "Orden {} ({}) cancelada por timeout ({}h)",
                            order.order_id, client_order_id, timeout_horas
                        ),
                        order_id: order.order_id.clone(),
                        client_order_id,
                        lado: side,
                        cantidad,
                        precio,
                        ejecutado: status.executed_qty,
                        quote_qty: status.cummulative_quote_qty,
                    });
                }
            } else {
                // Recent open order - leave as is
                discrepancias.push(PendingOrderDiscrepancy::OrdenAbiertaReciente {
                    detalle: format!(
                        "Orden {} ({}) abierta y reciente ({}h)",
                        order.order_id,
                        client_order_id,
                        age_ms / 3_600_000
                    ),
                    order_id: order.order_id.clone(),
                    client_order_id,
                    lado: side,
                    cantidad,
                    precio,
                    ejecutado: status.executed_qty,
                    quote_qty: status.cummulative_quote_qty,
                });
            }
        }
    }

    // Check for local executions that don't exist on exchange
    let local_executions = db.get_recent_executions(&bot.id, &simbolo, 100).await?;
    let exchange_order_ids: HashSet<_> = bot_orders.iter().map(|o| o.order_id.clone()).collect();

    for exec in local_executions {
        if let Some(exchange_order_id) = &exec.exchange_order_id {
            if !exchange_order_ids.contains(exchange_order_id) {
                // Local order doesn't exist on exchange
                // Only flag if recent (last 24h)
                let created = chrono::DateTime::parse_from_rfc3339(&exec.signal_at)
                    .map(|dt| dt.timestamp_millis())
                    .unwrap_or(0);
                if now - created < 24 * 60 * 60 * 1000 {
                    discrepancias.push(PendingOrderDiscrepancy::OrdenLlenaNoRegistrada {
                        detalle: format!(
                            "Orden local {} (orderId: {}) no existe en exchange (posible fallo RPC)",
                            exec.bot_id, exchange_order_id
                        ),
                        order_id: exchange_order_id.clone(),
                        client_order_id: String::new(),
                        lado: exec.side,
                        cantidad: exec.quantity,
                        precio: exec.price,
                        ejecutado: exec.quantity,
                        quote_qty: exec.quantity * exec.price,
                    });
                }
            }
        }
    }

    Ok(PendingOrdersResult {
        consultado: true,
        discrepancias,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_comparar_posicion_both_none() {
        let result = comparar_posicion(None, None);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].tipo, DiscrepancyType::SinPosicionLocal);
    }

    #[test]
    fn test_comparar_posicion_local_none_exchange_has() {
        let result = comparar_posicion(None, Some(1.5));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].tipo, DiscrepancyType::SinPosicionLocal);
        assert_eq!(result[0].local, 0.0);
        assert_eq!(result[0].exchange, 1.5);
    }

    #[test]
    fn test_comparar_posicion_local_has_exchange_none() {
        let local = LocalPosition {
            cantidad: 1.0,
            precio: 50000.0,
        };
        let result = comparar_posicion(Some(local), None);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].tipo, DiscrepancyType::SinPosicionLocal);
    }

    #[test]
    fn test_comparar_posicion_local_has_exchange_zero() {
        let local = LocalPosition {
            cantidad: 1.0,
            precio: 50000.0,
        };
        let result = comparar_posicion(Some(local), Some(0.0));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].tipo, DiscrepancyType::PosicionSinExchange);
    }

    #[test]
    fn test_comparar_posicion_match() {
        let local = LocalPosition {
            cantidad: 1.0,
            precio: 50000.0,
        };
        let result = comparar_posicion(Some(local), Some(1.0));
        assert_eq!(result.len(), 0);
    }

    #[test]
    fn test_comparar_posicion_mismatch() {
        let local = LocalPosition {
            cantidad: 1.0,
            precio: 50000.0,
        };
        let result = comparar_posicion(Some(local), Some(1.5));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].tipo, DiscrepancyType::CantidadDistinta);
        assert_eq!(result[0].local, 1.0);
        assert_eq!(result[0].exchange, 1.5);
    }

    #[test]
    fn test_base_asset_de() {
        assert_eq!(base_asset_de("BTCUSDT"), "BTC");
        assert_eq!(base_asset_de("ETHUSDC"), "ETH");
        assert_eq!(base_asset_de("BNBUSDT"), "BNB");
        assert_eq!(base_asset_de("btcusdt"), "BTC"); // case insensitive
    }

    #[test]
    fn test_discrepancy_serialization() {
        let disc = Discrepancy {
            tipo: DiscrepancyType::CantidadDistinta,
            detalle: "test".to_string(),
            local: 1.0,
            exchange: 1.5,
        };
        let json = serde_json::to_string(&disc).unwrap();
        assert!(json.contains("cantidad_distinta"));
        assert!(json.contains("1.5"));
    }
}