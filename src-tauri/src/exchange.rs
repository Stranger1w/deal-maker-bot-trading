//! Exchange Module - Binance API Integration
//!
//! Provides async Binance REST API client for trading operations.

use anyhow::{Context, Result};
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Sha256, Sha512};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use crate::reconcile::{BinanceExchangeClient, OpenOrder, OrderStatus};

/// Binance API endpoints
const BINANCE_MAINNET_BASE: &str = "https://api.binance.com";
const BINANCE_TESTNET_BASE: &str = "https://testnet.binance.vision";

/// Binance exchange client
pub struct BinanceClient {
    client: Client,
    base_url: String,
    api_key: String,
    api_secret: String,
}

impl BinanceClient {
    /// Create a new Binance client
    pub fn new(env: &str, api_key: String, api_secret: String) -> Result<Self> {
        let base_url = match env {
            "mainnet" | "production" => BINANCE_MAINNET_BASE.to_string(),
            "testnet" => BINANCE_TESTNET_BASE.to_string(),
            _ => BINANCE_TESTNET_BASE.to_string(),
        };

        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            base_url,
            api_key,
            api_secret,
        })
    }

    /// Generate signature for signed requests
    fn sign(&self, query: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.api_secret.as_bytes())
            .expect("HMAC can take key of any size");
        mac.update(query.as_bytes());
        let result = mac.finalize();
        hex::encode(result.into_bytes())
    }

    /// Generate signature for HMAC-SHA512 (used for some endpoints)
    fn sign_sha512(&self, query: &str) -> String {
        let mut mac = Hmac::<Sha512>::new_from_slice(self.api_secret.as_bytes())
            .expect("HMAC can take key of any size");
        mac.update(query.as_bytes());
        let result = mac.finalize();
        hex::encode(result.into_bytes())
    }

    /// Build signed query string
    fn build_signed_query(&self, params: &mut HashMap<String, String>) -> String {
        params.insert("timestamp".to_string(), Utc::now().timestamp_millis().to_string());
        params.insert("recvWindow".to_string(), "5000".to_string());

        let query = serde_urlencoded::to_string(params).unwrap();
        let signature = self.sign(&query);
        format!("{}&signature={}", query, signature)
    }

    /// Make a GET request with signature
    async fn get_signed(&self, endpoint: &str, mut params: HashMap<String, String>) -> Result<reqwest::Response> {
        let query = self.build_signed_query(&mut params);
        let url = format!("{}{}?{}", self.base_url, endpoint, query);

        let response = self.client
            .get(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .send()
            .await
            .context("Failed to send request")?;

        Ok(response)
    }

    /// Make a POST request with signature
    async fn post_signed(&self, endpoint: &str, mut params: HashMap<String, String>) -> Result<reqwest::Response> {
        let query = self.build_signed_query(&mut params);
        let url = format!("{}{}", self.base_url, endpoint);

        let response = self.client
            .post(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(query)
            .send()
            .await
            .context("Failed to send request")?;

        Ok(response)
    }

    /// Make a DELETE request with signature
    async fn delete_signed(&self, endpoint: &str, mut params: HashMap<String, String>) -> Result<reqwest::Response> {
        let query = self.build_signed_query(&mut params);
        let url = format!("{}{}?{}", self.base_url, endpoint, query);

        let response = self.client
            .delete(&url)
            .header("X-MBX-APIKEY", &self.api_key)
            .send()
            .await
            .context("Failed to send request")?;

        Ok(response)
    }

    /// Make a public GET request (no signature)
    async fn get_public(&self, endpoint: &str, params: HashMap<String, String>) -> Result<reqwest::Response> {
        let query = serde_urlencoded::to_string(params).unwrap_or_default();
        let url = if query.is_empty() {
            format!("{}{}", self.base_url, endpoint)
        } else {
            format!("{}{}?{}", self.base_url, endpoint, query)
        };

        let response = self.client
            .get(&url)
            .send()
            .await
            .context("Failed to send request")?;

        Ok(response)
    }

    /// Get exchange info (symbols, filters, etc.)
    pub async fn get_exchange_info(&self) -> Result<ExchangeInfo> {
        let response = self.get_public("/api/v3/exchangeInfo", HashMap::new()).await?;
        let info: ExchangeInfo = response.json().await.context("Failed to parse exchange info")?;
        Ok(info)
    }

    /// Get account information
    pub async fn get_account(&self) -> Result<AccountInfo> {
        let response = self.get_signed("/api/v3/account", HashMap::new()).await?;
        let account: AccountInfo = response.json().await.context("Failed to parse account info")?;
        Ok(account)
    }

    /// Get open orders for a symbol
    pub async fn get_open_orders(&self, symbol: &str) -> Result<Vec<BinanceOpenOrder>> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());

        let response = self.get_signed("/api/v3/openOrders", params).await?;
        let orders: Vec<BinanceOpenOrder> = response.json().await.context("Failed to parse open orders")?;
        Ok(orders)
    }

    /// Get order status
    pub async fn get_order_status(&self, symbol: &str, order_id: &str, client_order_id: &str) -> Result<BinanceOrderStatus> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("orderId".to_string(), order_id.to_string());
        params.insert("origClientOrderId".to_string(), client_order_id.to_string());

        let response = self.get_signed("/api/v3/order", params).await?;
        let status: BinanceOrderStatus = response.json().await.context("Failed to parse order status")?;
        Ok(status)
    }

    /// Cancel order
    pub async fn cancel_order(&self, symbol: &str, order_id: &str, client_order_id: &str) -> Result<BinanceCancelResult> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("orderId".to_string(), order_id.to_string());
        params.insert("origClientOrderId".to_string(), client_order_id.to_string());

        let response = self.delete_signed("/api/v3/order", params).await?;
        let result: BinanceCancelResult = response.json().await.context("Failed to parse cancel result")?;
        Ok(result)
    }

    /// Place market order
    pub async fn place_market_order(
        &self,
        symbol: &str,
        side: &str,
        quantity: f64,
        client_order_id: &str,
    ) -> Result<BinanceOrderResult> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("side".to_string(), side.to_uppercase());
        params.insert("type".to_string(), "MARKET".to_string());
        params.insert("quantity".to_string(), format!("{:.8}", quantity));
        params.insert("newClientOrderId".to_string(), client_order_id.to_string());

        let response = self.post_signed("/api/v3/order", params).await?;
        let result: BinanceOrderResult = response.json().await.context("Failed to parse order result")?;
        Ok(result)
    }

    /// Get ticker price
    pub async fn get_ticker_price(&self, symbol: &str) -> Result<BinanceTickerPrice> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());

        let response = self.get_public("/api/v3/ticker/price", params).await?;
        let ticker: BinanceTickerPrice = response.json().await.context("Failed to parse ticker price")?;
        Ok(ticker)
    }

    /// Get 24hr ticker
    pub async fn get_24hr_ticker(&self, symbol: &str) -> Result<Binance24hrTicker> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());

        let response = self.get_public("/api/v3/ticker/24hr", params).await?;
        let ticker: Binance24hrTicker = response.json().await.context("Failed to parse 24hr ticker")?;
        Ok(ticker)
    }

    /// Get klines/candlesticks
    pub async fn get_klines(
        &self,
        symbol: &str,
        interval: &str,
        limit: u32,
    ) -> Result<Vec<BinanceKline>> {
        let mut params = HashMap::new();
        params.insert("symbol".to_string(), symbol.to_string());
        params.insert("interval".to_string(), interval.to_string());
        params.insert("limit".to_string(), limit.to_string());

        let response = self.get_public("/api/v3/klines", params).await?;
        let klines: Vec<BinanceKline> = response.json().await.context("Failed to parse klines")?;
        Ok(klines)
    }
}

/// Binance exchange info response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeInfo {
    pub symbols: Vec<SymbolInfo>,
}

/// Symbol info from exchange info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolInfo {
    pub symbol: String,
    pub status: String,
    pub base_asset: String,
    pub quote_asset: String,
    pub filters: Vec<SymbolFilter>,
}

/// Symbol filter (price, quantity, etc.)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "filterType")]
pub enum SymbolFilter {
    #[serde(rename = "PRICE_FILTER")]
    PriceFilter { min_price: String, max_price: String, tick_size: String },
    #[serde(rename = "LOT_SIZE")]
    LotSize { min_qty: String, max_qty: String, step_size: String },
    #[serde(rename = "MIN_NOTIONAL")]
    MinNotional { min_notional: String },
    #[serde(rename = "OTHER")]
    Other(HashMap<String, serde_json::Value>),
}

/// Account info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountInfo {
    pub can_trade: bool,
    pub can_withdraw: bool,
    pub can_deposit: bool,
    pub balances: Vec<Balance>,
}

/// Balance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub asset: String,
    pub free: String,
    pub locked: String,
}

/// Open order from Binance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceOpenOrder {
    pub order_id: i64,
    pub client_order_id: String,
    pub symbol: String,
    pub side: String,
    pub r#type: String,
    pub price: String,
    pub orig_qty: String,
    pub executed_qty: String,
    pub cummulative_quote_qty: String,
    pub status: String,
    pub time: i64,
    pub update_time: i64,
}

/// Order status from Binance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceOrderStatus {
    pub order_id: i64,
    pub client_order_id: String,
    pub symbol: String,
    pub side: String,
    pub r#type: String,
    pub price: String,
    pub orig_qty: String,
    pub executed_qty: String,
    pub cummulative_quote_qty: String,
    pub status: String,
    pub time: i64,
    pub update_time: i64,
}

/// Cancel result from Binance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceCancelResult {
    pub order_id: i64,
    pub client_order_id: String,
    pub symbol: String,
    pub status: String,
}

/// Order result from Binance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceOrderResult {
    pub order_id: i64,
    pub client_order_id: String,
    pub symbol: String,
    pub side: String,
    pub r#type: String,
    pub price: String,
    pub orig_qty: String,
    pub executed_qty: String,
    pub cummulative_quote_qty: String,
    pub status: String,
    pub time: i64,
    pub update_time: i64,
}

/// Ticker price
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceTickerPrice {
    pub symbol: String,
    pub price: String,
}

/// 24hr ticker
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Binance24hrTicker {
    pub symbol: String,
    pub price_change: String,
    pub price_change_percent: String,
    pub weighted_avg_price: String,
    pub prev_close_price: String,
    pub last_price: String,
    pub bid_price: String,
    pub ask_price: String,
    pub open_price: String,
    pub high_price: String,
    pub low_price: String,
    pub volume: String,
    pub quote_volume: String,
    pub open_time: i64,
    pub close_time: i64,
}

/// Kline/candlestick
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BinanceKline(
    pub i64,    // Open time
    pub String, // Open
    pub String, // High
    pub String, // Low
    pub String, // Close
    pub String, // Volume
    pub i64,    // Close time
    pub String, // Quote asset volume
    pub i32,    // Number of trades
    pub String, // Taker buy base asset volume
    pub String, // Taker buy quote asset volume
    pub String, // Ignore
);

/// Convert BinanceClient to trait object
#[async_trait]
impl BinanceExchangeClient for BinanceClient {
    async fn get_open_orders(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
    ) -> Result<Option<Vec<OpenOrder>>> {
        // Create a new client with the provided credentials
        let client = BinanceClient::new(env, api_key.to_string(), api_secret.to_string())?;
        let orders = client.get_open_orders(symbol).await?;

        let open_orders: Vec<OpenOrder> = orders
            .into_iter()
            .map(|o| OpenOrder {
                order_id: o.order_id.to_string(),
                client_order_id: Some(o.client_order_id),
                side: o.side,
                quantity: o.orig_qty.parse().unwrap_or(0.0),
                price: o.price.parse().unwrap_or(0.0),
                time: o.time,
            })
            .collect();

        Ok(Some(open_orders))
    }

    async fn get_order_status(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
        order_id: &str,
        client_order_id: &str,
    ) -> Result<Option<OrderStatus>> {
        let client = BinanceClient::new(env, api_key.to_string(), api_secret.to_string())?;
        let status = client.get_order_status(symbol, order_id, client_order_id).await?;

        Ok(Some(OrderStatus {
            order_id: status.order_id.to_string(),
            client_order_id: status.client_order_id,
            status: status.status,
            executed_qty: status.executed_qty.parse().unwrap_or(0.0),
            cummulative_quote_qty: status.cummulative_quote_qty.parse().unwrap_or(0.0),
        }))
    }

    async fn cancel_order(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        symbol: &str,
        order_id: &str,
        client_order_id: &str,
    ) -> Result<bool> {
        let client = BinanceClient::new(env, api_key.to_string(), api_secret.to_string())?;
        let result = client.cancel_order(symbol, order_id, client_order_id).await?;

        Ok(result.status == "CANCELED")
    }

    async fn get_balance(
        &self,
        env: &str,
        api_key: &str,
        api_secret: &str,
        asset: &str,
    ) -> Result<Option<f64>> {
        let client = BinanceClient::new(env, api_key.to_string(), api_secret.to_string())?;
        let account = client.get_account().await?;

        for balance in account.balances {
            if balance.asset == asset {
                let free: f64 = balance.free.parse().unwrap_or(0.0);
                let locked: f64 = balance.locked.parse().unwrap_or(0.0);
                return Ok(Some(free + locked));
            }
        }

        Ok(None)
    }
}

/// Symbol restrictions for rounding
#[derive(Debug, Clone)]
pub struct SymbolRestrictions {
    pub step_size: f64,
    pub min_qty: f64,
    pub min_notional: f64,
}

/// Get symbol restrictions from exchange info
pub async fn get_symbol_restrictions(env: &str) -> Result<HashMap<String, SymbolRestrictions>> {
    // Create a temporary client for public endpoints
    let client = BinanceClient::new(env, String::new(), String::new())?;
    let info = client.get_exchange_info().await?;

    let mut restrictions = HashMap::new();

    for symbol_info in info.symbols {
        if symbol_info.status != "TRADING" {
            continue;
        }

        let mut step_size = 0.00001;
        let mut min_qty = 0.00001;
        let mut min_notional = 10.0;

        for filter in symbol_info.filters {
            match filter {
                SymbolFilter::LotSize { step_size: s, min_qty: m, .. } => {
                    step_size = s.parse().unwrap_or(0.00001);
                    min_qty = m.parse().unwrap_or(0.00001);
                }
                SymbolFilter::MinNotional { min_notional: m } => {
                    min_notional = m.parse().unwrap_or(10.0);
                }
                _ => {}
            }
        }

        restrictions.insert(symbol_info.symbol, SymbolRestrictions {
            step_size,
            min_qty,
            min_notional,
        });
    }

    Ok(restrictions)
}

/// Round quantity to step size
pub fn round_quantity(qty: f64, step_size: f64) -> f64 {
    if step_size <= 0.0 {
        return qty;
    }
    (qty / step_size).floor() * step_size
}

/// Binance provider that implements the ExchangeProvider trait
pub struct BinanceProvider {
    client: Arc<BinanceClient>,
    restrictions: HashMap<String, SymbolRestrictions>,
}

impl BinanceProvider {
    pub async fn new(env: &str, api_key: String, api_secret: String) -> Result<Self> {
        let client = Arc::new(BinanceClient::new(env, api_key, api_secret)?);
        let restrictions = get_symbol_restrictions(env).await?;

        Ok(Self {
            client,
            restrictions,
        })
    }
}

#[async_trait]
impl crate::engine::ExchangeProvider for BinanceProvider {
    async fn get_restrictions(&self) -> Result<crate::engine::SymbolRestrictions> {
        let mut qty_precisions = HashMap::new();
        let mut min_order_sizes = HashMap::new();
        let mut price_precisions = HashMap::new();

        for (symbol, restr) in &self.restrictions {
            qty_precisions.insert(symbol.clone(), restr.step_size);
            min_order_sizes.insert(symbol.clone(), restr.min_qty);
            // Price precision would need to be derived from PRICE_FILTER
            price_precisions.insert(symbol.clone(), 8); // Default
        }

        Ok(crate::engine::SymbolRestrictions {
            quantity_precisions: qty_precisions,
            min_order_sizes: min_order_sizes,
            price_precisions,
        })
    }

    async fn get_ticker(&self, symbol: &str) -> Result<crate::engine::TickerData> {
        let ticker = self.client.get_24hr_ticker(symbol).await?;

        Ok(crate::engine::TickerData {
            symbol: ticker.symbol,
            last_price: ticker.last_price.parse().unwrap_or(0.0),
            bid_price: ticker.bid_price.parse().unwrap_or(0.0),
            ask_price: ticker.ask_price.parse().unwrap_or(0.0),
        })
    }

    async fn place_order(&self, order: &crate::engine::ExchangeOrder) -> Result<crate::engine::ExchangeOrder> {
        let side = match order.side {
            crate::engine::OrderSide::Buy => "BUY",
            crate::engine::OrderSide::Sell => "SELL",
        };

        let result = self.client.place_market_order(
            &order.symbol,
            side,
            order.quantity,
            &order.order_id,
        ).await?;

        let mut placed_order = order.clone();
        placed_order.executed_quantity = result.executed_qty.parse().unwrap_or(0.0);
        placed_order.cummulative_quote_qty = result.cummulative_quote_qty.parse().unwrap_or(0.0);
        placed_order.status = result.status;
        placed_order.update_time = result.update_time;

        Ok(placed_order)
    }

    fn round_quantity(&self, symbol: &str, qty: f64) -> f64 {
        if let Some(restr) = self.restrictions.get(symbol) {
            round_quantity(qty, restr.step_size)
        } else {
            qty
        }
    }
}