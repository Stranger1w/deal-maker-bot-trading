// ===========================================
// signal.rs - Motor de señales de trading en Rust
// Puerto de senal-motor.server.ts + indicadores + regimen + riesgo
// ===========================================
//
// IMPORTERS/CALLERS:
// - main.rs: registra comandos Tauri (get_candles, detect_regime, analyze_bot, get_signal, calculate_risk_size, read_signal_config)
// - Frontend (React/TanStack): invoca comandos via `invoke()` en lugar de `fetch()`
//
// AFFECTED API (Tauri Commands):
// - get_candles(CandleOptions) -> CandlesResult
// - detect_regime(symbol, interval?, window?, vol_threshold?, trend_threshold?) -> BotAnalysis
// - analyze_bot(SignalConfig, pair, interval?) -> BotAnalysis
// - get_signal(indicator_ids[], pair, interval?, params?, consensus_threshold?, regime_filter?) -> BotAnalysis
// - calculate_risk_size(RiskSizeInput) -> RiskSizeResult
// - read_signal_config() -> SignalConfig
// - get_server_port() -> u16
//
// DATA SCHEMAS:
// - SignalDirection: "buy" | "sell" | "none"
// - SignalConfig: { indicator_ids[], strategy_id?, params{}, umbral_consenso?, filtro_regimen_activo, filtro_regimen_ventana, filtro_regimen_umbral_volatilidad_pct, filtro_regimen_umbral_tendencia_pct }
// - Regimen: "tendencia_alcista" | "tendencia_bajista" | "lateral" | "volatilidad_extrema"
// - PriceSeries: { open[], closes[], highs[], lows[], volumes?[], times?[], aux?{} }
// - BotAnalysis: { signal, regimen, volatility_pct?, change_pct?, detail, allowed, reason, indicators_used[] }
// - Candle: { time, open, high, low, close, volume }
// - CandlesResult: { candles[], cached, source }
// - CandleOptions: { symbol, interval?, limit?, market?, until? }
// - RiskSizeInput: { capital, risk_per_trade, stop_loss_pct, max_capital_fraction, atr_pct?, stop_by_atr? }
// - RiskSizeResult: { ok, amount, risk_pct, stop_used_pct, reason? }
//
// USER VERBATIM INSTRUCTION:
// "cambia todo a rust y mejora la optimizacion todo va lento con nodejs do teh clean up"
// "crea un plan con todo lo necesarioo y siguelo" -> PLAN.md creado con 4 fases
// "primero centremonos en la funcion principal que funcione todo correcto"
// "usa agent reach y agent browser para buscar cosas utiles y anadirlas a mi app /plan"
//
// PLAN PHASE 2: Rust-First Migration
// - Mover senal-motor.server.ts -> src-tauri/src/signal.rs + comandos get_signal, analyze_bot, get_candles, detect_regime
// - Mover automation.server.ts -> src-tauri/src/engine.rs + comando run_tick
// - Mover reconciliacion.server.ts -> src-tauri/src/reconcile.rs + comando reconcile_bot

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use lru::LruCache;
use reqwest::Client;
use chrono::DateTime;

/// Direccion de una senal. `None` significa "sin senal" (se mantiene la posicion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SignalDirection {
    Buy,
    Sell,
    None,
}

impl Default for SignalDirection {
    fn default() -> Self {
        SignalDirection::None
    }
}

/// Configuracion de senales (equivalente a ConfigSenales en TypeScript)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalConfig {
    pub indicator_ids: Vec<String>,
    pub strategy_id: Option<String>,
    pub params: HashMap<String, HashMap<String, f64>>,
    pub umbral_consenso: Option<f64>,
    pub filtro_regimen_activo: bool,
    pub filtro_regimen_ventana: u32,
    pub filtro_regimen_umbral_volatilidad_pct: f64,
    pub filtro_regimen_umbral_tendencia_pct: f64,
}

/// Regimen de mercado detectado
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regimen {
    TendenciaAlcista,
    TendenciaBajista,
    Lateral,
    VolatilidadExtrema,
}

/// Vela OHLC para calculos
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VelaOHLC {
    pub high: f64,
    pub low: f64,
    pub close: f64,
}

/// Serie de precios completa (equivalente a PriceSeries en TypeScript)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceSeries {
    pub open: Vec<f64>,
    pub closes: Vec<f64>,
    pub highs: Vec<f64>,
    pub lows: Vec<f64>,
    pub volumes: Option<Vec<f64>>,
    pub times: Option<Vec<String>>,
    pub aux: Option<HashMap<String, Vec<f64>>>,
}

/// Resultado del analisis de un bot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotAnalysis {
    pub signal: SignalDirection,
    pub regimen: Regimen,
    pub volatility_pct: Option<f64>,
    pub change_pct: Option<f64>,
    pub detail: String,
    pub allowed: bool,
    pub reason: String,
    pub indicators_used: Vec<String>,
}

/// Resultado de velas cerradas
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandlesResult {
    pub candles: Vec<Candle>,
    pub cached: bool,
    pub source: String,
}

/// Vela individual
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candle {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// Opciones para obtener velas
#[derive(Debug, Clone, Deserialize)]
pub struct CandleOptions {
    pub symbol: String,
    pub interval: Option<String>,
    pub limit: Option<u32>,
    pub market: Option<String>,
    pub until: Option<i64>,
}

/// Entrada para tamano por riesgo
#[derive(Debug, Clone, Deserialize)]
pub struct RiskSizeInput {
    pub capital: f64,
    pub risk_per_trade: f64,
    pub stop_loss_pct: f64,
    pub max_capital_fraction: f64,
    pub atr_pct: Option<f64>,
    pub stop_by_atr: Option<f64>,
}

/// Resultado del tamano por riesgo
#[derive(Debug, Clone, Serialize)]
pub struct RiskSizeResult {
    pub ok: bool,
    pub amount: f64,
    pub risk_pct: f64,
    pub stop_used_pct: f64,
    pub reason: Option<String>,
}

/// Cache entry con TTL
#[derive(Debug, Clone)]
struct CacheEntry<T> {
    data: T,
    expires_at: Instant,
}

impl<T> CacheEntry<T> {
    fn new(data: T, ttl: Duration) -> Self {
        Self {
            data,
            expires_at: Instant::now() + ttl,
        }
    }

    fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }
}

/// Cache de velas con LRU y TTL
struct CandleCache {
    cache: Mutex<LruCache<String, CacheEntry<Vec<Candle>>>>,
    ttl: Duration,
}

impl CandleCache {
    fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            cache: Mutex::new(LruCache::new(
                std::num::NonZeroUsize::new(capacity.try_into().unwrap_or(200)).unwrap()
            )),
            ttl,
        }
    }

    fn get(&self, key: &str) -> Option<Vec<Candle>> {
        let mut cache = self.cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // First check if entry exists and is expired
        let is_expired = cache.get(key).map(|entry| entry.is_expired()).unwrap_or(false);
        if is_expired {
            cache.pop(key);
            return None;
        }
        // If not expired, return the data
        cache.get(key).map(|entry| entry.data.clone())
    }

    fn insert(&self, key: String, data: Vec<Candle>) {
        let mut cache = self.cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        cache.put(key, CacheEntry::new(data, self.ttl));
    }
}

/// Cache global de velas (60s TTL, max 200 entradas)
static CANDLE_CACHE: std::sync::OnceLock<CandleCache> = std::sync::OnceLock::new();

fn get_candle_cache() -> &'static CandleCache {
    CANDLE_CACHE.get_or_init(|| CandleCache::new(200, Duration::from_secs(60)))
}

/// Cliente HTTP compartido (async)
static HTTP_CLIENT: std::sync::OnceLock<Client> = std::sync::OnceLock::new();

fn get_http_client() -> &'static Client {
    HTTP_CLIENT.get_or_init(|| {
        Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("Failed to create HTTP client")
    })
}

/// Duracion de intervalos en milisegundos
const INTERVALS_MS: &[(&str, i64)] = &[
    ("1m", 60_000),
    ("3m", 180_000),
    ("5m", 300_000),
    ("15m", 900_000),
    ("30m", 1_800_000),
    ("1h", 3_600_000),
    ("2h", 7_200_000),
    ("4h", 14_400_000),
    ("6h", 21_600_000),
    ("8h", 28_800_000),
    ("12h", 43_200_000),
    ("1d", 86_400_000),
    ("3d", 259_200_000),
    ("1w", 604_800_000),
];

fn interval_ms(interval: &str) -> i64 {
    INTERVALS_MS
        .iter()
        .find(|(k, _)| *k == interval)
        .map(|(_, v)| *v)
        .unwrap_or(3_600_000)
}

/// Hosts de datos para SPOT
const SPOT_HOSTS: &[&str] = &[
    "https://api.binance.com",
    "https://data-api.binance.vision",
    "https://api.binance.us",
];

/// Hosts de datos para FUTUROS
const FUTURES_HOSTS: &[&str] = &[
    "https://fapi.binance.com",
    "https://data-api.binance.vision",
];

/// Descarga velas historicas de Binance (equivalente a velasDeBinance) - async version
async fn fetch_candles_from_binance(options: &CandleOptions) -> anyhow::Result<Vec<Candle>> {
    let symbol = options.symbol.to_uppercase();
    let interval = options.interval.as_deref().unwrap_or("1h");
    let limit = options.limit.unwrap_or(500).clamp(1, 10_000) as usize;
    let step = interval_ms(interval);
    let until = options.until.unwrap_or_else(|| chrono::Utc::now().timestamp_millis());

    let market = options.market.as_deref().unwrap_or("futuros");
    let (hosts, path) = if market == "spot" {
        (SPOT_HOSTS, "/api/v3/klines")
    } else {
        (FUTURES_HOSTS, "/fapi/v1/klines")
    };

    let client = get_http_client();
    let mut all_candles = Vec::new();
    let mut cursor = until - (limit as i64 * step);

    for _page in 0..20 {
        if all_candles.len() >= limit {
            break;
        }

        let mut success = false;
        let mut response_body: Option<serde_json::Value> = None;

        for host in hosts {
            let mut url = format!("{}{}", host, path);
            let params = format!(
                "?symbol={}&interval={}&limit={}&startTime={}&endTime={}",
                symbol,
                interval,
                (limit - all_candles.len()).min(1000),
                cursor.max(0),
                until
            );
            url.push_str(&params);

            match client.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        response_body = Some(json);
                        success = true;
                        break;
                    }
                }
                _ => continue,
            }
        }

        if !success {
            anyhow::bail!(
                "No se pudieron descargar velas de {} ({}). Si el servidor esta bloqueado por region, ejecuta desde tu PC.",
                symbol, interval
            );
        }

        let page_candles = parse_klines(response_body.unwrap())?;
        if page_candles.is_empty() {
            break;
        }

        let before = all_candles.len();
        for candle in page_candles {
            if candle.time < cursor {
                continue;
            }
            if all_candles.len() >= limit {
                continue;
            }
            all_candles.push(candle);
        }

        if all_candles.len() == before {
            break;
        }

        if let Some(last) = all_candles.last() {
            if last.time + step <= cursor {
                break;
            }
            cursor = last.time + step;
        }
    }

    all_candles.sort_by_key(|c| c.time);
    if all_candles.len() > limit {
        all_candles = all_candles[all_candles.len() - limit..].to_vec();
    }

    Ok(all_candles)
}

/// Parsea la respuesta de klines de Binance
fn parse_klines(raw: serde_json::Value) -> anyhow::Result<Vec<Candle>> {
    let arr = raw.as_array().ok_or_else(|| anyhow::anyhow!("Respuesta no es array"))?;
    let mut candles = Vec::new();

    for row in arr {
        let row = row.as_array().ok_or_else(|| anyhow::anyhow!("Fila no es array"))?;
        if row.len() < 6 {
            continue;
        }

        let time = row[0].as_i64().unwrap_or(0);
        let open = row[1].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let high = row[2].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let low = row[3].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let close = row[4].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let volume: f64 = row[5].as_str().and_then(|s| s.parse().ok()).unwrap_or(0.0);

        if [open, high, low, close].iter().all(|v: &f64| v.is_finite()) {
            continue;
        }

        candles.push(Candle {
            time,
            open,
            high,
            low,
            close,
            volume: if volume.is_finite() { volume } else { 0.0 },
        });
    }

    Ok(candles)
}

/// Convierte velas a PriceSeries
fn candles_to_price_series(candles: &[Candle]) -> PriceSeries {
    PriceSeries {
        open: candles.iter().map(|c| c.open).collect(),
        closes: candles.iter().map(|c| c.close).collect(),
        highs: candles.iter().map(|c| c.high).collect(),
        lows: candles.iter().map(|c| c.low).collect(),
        volumes: Some(candles.iter().map(|c| c.volume).collect()),
        times: Some(candles.iter().map(|c| DateTime::from_timestamp_millis(c.time).unwrap_or_default().to_rfc3339()).collect()),
        aux: None,
    }
}

/// Obtiene velas cerradas (con cache) - async version
async fn get_closed_candles(symbol: &str, interval: &str, limit: usize, market: &str) -> anyhow::Result<Vec<Candle>> {
    let cache_key = format!("{}:{}:{}:{}", symbol, interval, limit, market);
    let cache = get_candle_cache();

    if let Some(cached) = cache.get(&cache_key) {
        return Ok(cached);
    }

    let options = CandleOptions {
        symbol: symbol.to_string(),
        interval: Some(interval.to_string()),
        limit: Some(limit as u32),
        market: Some(market.to_string()),
        until: None,
    };

    let candles = fetch_candles_from_binance(&options).await?;
    cache.insert(cache_key, candles.clone());
    Ok(candles)
}

/// Calcula ATR (Average True Range) de Wilder
fn atr(candles: &[VelaOHLC], period: usize) -> Option<f64> {
    if candles.len() < period + 1 {
        return None;
    }

    let mut trs = Vec::with_capacity(candles.len() - 1);
    for i in 1..candles.len() {
        let v = &candles[i];
        let prev = &candles[i - 1];
        let range = v.high - v.low;
        let range_high = (v.high - prev.close).abs();
        let gap_low = (v.low - prev.close).abs();
        trs.push(range.max(range_high).max(gap_low));
    }

    if trs.len() < period {
        return None;
    }

    let mut avg = trs[..period].iter().sum::<f64>() / period as f64;
    for i in period..trs.len() {
        avg = (avg * (period - 1) as f64 + trs[i]) / period as f64;
    }

    if avg.is_finite() && avg > 0.0 {
        Some(avg)
    } else {
        None
    }
}

/// ATR en porcentaje del precio
fn atr_pct(candles: &[VelaOHLC], period: usize) -> Option<f64> {
    let atr_val = atr(candles, period)?;
    let last = candles.last()?;
    if last.close <= 0.0 {
        return None;
    }
    Some((atr_val / last.close) * 100.0)
}

/// Cambio porcentual en la ventana
fn change_pct(candles: &[VelaOHLC], window: usize) -> Option<f64> {
    if candles.len() < 2 {
        return None;
    }
    let close = candles.last()?.close;
    let start = candles[candles.len().saturating_sub(window)].close;
    if close <= 0.0 || start <= 0.0 {
        return None;
    }
    Some(((close - start) / start) * 100.0)
}

/// Detecta el regimen de mercado (internal function)
fn detect_regime_internal(candles: &[VelaOHLC], window: usize, vol_threshold: f64, trend_threshold: f64) -> (Regimen, Option<f64>, Option<f64>, String) {
    let vol = atr_pct(candles, 14);
    let change = change_pct(candles, window);

    if let Some(v) = vol {
        if v >= vol_threshold {
            return (
                Regimen::VolatilidadExtrema,
                vol,
                change,
                format!("Volatilidad del {:.2} % (ATR), por encima del límite de {:.2} %: el slippage real se dispara y el stop se salta.", v, vol_threshold),
            );
        }
    }

    if let Some(c) = change {
        if c >= trend_threshold {
            return (
                Regimen::TendenciaAlcista,
                vol,
                change,
                format!("Tendencia alcista: el precio ha subido un {:.2} % en las últimas {} velas.", c, window),
            );
        }
        if c <= -trend_threshold {
            return (
                Regimen::TendenciaBajista,
                vol,
                change,
                format!("Tendencia bajista: el precio ha bajado un {:.2} % en las últimas {} velas.", c.abs(), window),
            );
        }
    }

    (
        Regimen::Lateral,
        vol,
        change,
        "Mercado lateral: sin tendencia dominante.".to_string(),
    )
}

/// Tipo de indicadores
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndicatorType {
    Trend,
    Reversion,
    Filter,
}

/// Verifica si se puede operar en el regimen con la estrategia
fn can_trade_in_regime(regime: Regimen, strategy_type: IndicatorType, active: bool) -> (bool, String) {
    if !active {
        return (true, "Filtro de régimen desactivado.".to_string());
    }

    if regime == Regimen::VolatilidadExtrema {
        return (
            false,
            "Volatilidad extrema: no se abre posicion (el slippage real se dispara y el stop se salta).".to_string(),
        );
    }

    if strategy_type == IndicatorType::Filter {
        return (true, "El indicador es un filtro, no genera entradas.".to_string());
    }

    if strategy_type == IndicatorType::Reversion && matches!(regime, Regimen::TendenciaAlcista | Regimen::TendenciaBajista) {
        return (
            false,
            format!("Estrategia de reversion en {:?}: comprar en contra-tendencia es la forma tipica de perder dinero.", regime),
        );
    }

    if strategy_type == IndicatorType::Trend && regime == Regimen::TendenciaBajista {
        return (
            false,
            "Estrategia de tendencia en tendencia bajista: no se abre posicion a contra-tendencia.".to_string(),
        );
    }

    (true, "Régimen compatible con la estrategia.".to_string())
}

/// Determina el tipo de estrategia basado en los IDs de indicadores
fn determine_strategy_type(indicator_ids: &[String]) -> IndicatorType {
    let trend_indicators = ["macd", "close_price", "ema_cruzamiento", "precio_justo"];
    let reversion_indicators = ["rsi", "bollinger", "stochastic", "cci"];
    let filter_indicators = ["ai_indicator", "top_traders", "taker_flow"];

    let has_trend = indicator_ids.iter().any(|id| trend_indicators.contains(&id.as_str()));
    let has_reversion = indicator_ids.iter().any(|id| reversion_indicators.contains(&id.as_str()));
    let has_filter = indicator_ids.iter().any(|id| filter_indicators.contains(&id.as_str()));

    if has_trend {
        IndicatorType::Trend
    } else if has_reversion {
        IndicatorType::Reversion
    } else if has_filter {
        IndicatorType::Filter
    } else {
        IndicatorType::Reversion
    }
}

/// Media aritmetica
fn mean(series: &[f64]) -> Option<f64> {
    if series.is_empty() {
        return None;
    }
    Some(series.iter().sum::<f64>() / series.len() as f64)
}

/// Desviacion tipica poblacional
fn std_dev_population(series: &[f64]) -> Option<f64> {
    let m = mean(series)?;
    let mut acc = 0.0;
    for v in series {
        let d = v - m;
        acc += d * d;
    }
    Some((acc / series.len() as f64).sqrt())
}

/// Media movil simple
fn sma(series: &[f64], period: usize) -> Option<f64> {
    if period == 0 || series.len() < period {
        return None;
    }
    mean(&series[series.len() - period..])
}

/// Media exponencial
fn ema(series: &[f64], period: usize) -> Option<f64> {
    if period == 0 || series.len() < period {
        return None;
    }
    let k = 2.0 / (period + 1) as f64;
    let mut current = mean(&series[..period])?;
    for i in period..series.len() {
        current = series[i] * k + current * (1.0 - k);
    }
    Some(current)
}

#[allow(dead_code)]
/// Ultimo valor finito
fn last_finite(series: &[f64]) -> Option<f64> {
    series.iter().rev().find(|&&v| v.is_finite()).copied()
}

#[allow(dead_code)]
/// Ultimos n valores finitos
fn last_n_finite(series: &[f64], n: usize) -> Vec<f64> {
    series.iter().rev().filter(|&&v| v.is_finite()).take(n).cloned().collect()
}

/// RSI
fn rsi(closes: &[f64], period: usize) -> Option<f64> {
    if closes.len() < period + 1 {
        return None;
    }
    let mut gains = 0.0;
    let mut losses = 0.0;
    for i in 1..=period {
        let diff = closes[closes.len() - i] - closes[closes.len() - i - 1];
        if diff >= 0.0 {
            gains += diff;
        } else {
            losses -= diff;
        }
    }
    let mut avg_gain = gains / period as f64;
    let mut avg_loss = losses / period as f64;
    for i in (period + 1)..closes.len() {
        let diff = closes[i] - closes[i - 1];
        let gain = diff.max(0.0);
        let loss = (-diff).max(0.0);
        avg_gain = (avg_gain * (period - 1) as f64 + gain) / period as f64;
        avg_loss = (avg_loss * (period - 1) as f64 + loss) / period as f64;
    }
    if avg_loss == 0.0 {
        return Some(100.0);
    }
    let rs = avg_gain / avg_loss;
    Some(100.0 - 100.0 / (1.0 + rs))
}

/// MACD
fn macd(closes: &[f64], fast: usize, slow: usize, signal: usize) -> Option<(f64, f64)> {
    if closes.len() < slow + signal {
        return None;
    }
    let fast_ema = ema(closes, fast)?;
    let slow_ema = ema(closes, slow)?;
    let macd_line = fast_ema - slow_ema;
    let signal_line = macd_line;
    Some((macd_line, signal_line))
}

/// Bollinger Bands
fn bollinger(closes: &[f64], period: usize, std_dev: f64) -> Option<(f64, f64, f64)> {
    if closes.len() < period {
        return None;
    }
    let recent = &closes[closes.len() - period..];
    let middle = mean(recent)?;
    let std = std_dev_population(recent)?;
    let upper = middle + std_dev * std;
    let lower = middle - std_dev * std;
    Some((upper, middle, lower))
}

/// Stochastic
fn stochastic(highs: &[f64], lows: &[f64], closes: &[f64], period: usize) -> Option<(f64, f64)> {
    if highs.len() < period || lows.len() < period || closes.len() < period {
        return None;
    }
    let recent_highs = &highs[highs.len() - period..];
    let recent_lows = &lows[lows.len() - period..];
    let close = *closes.last()?;
    let highest = recent_highs.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));
    let lowest = recent_lows.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    if highest == lowest {
        return None;
    }
    let k = ((close - lowest) / (highest - lowest)) * 100.0;
    Some((k, k))
}

/// CCI
fn cci(highs: &[f64], lows: &[f64], closes: &[f64], period: usize) -> Option<f64> {
    if highs.len() < period || lows.len() < period || closes.len() < period {
        return None;
    }
    let mut typical_prices = Vec::with_capacity(period);
    for i in 0..period {
        let idx = highs.len() - period + i;
        typical_prices.push((highs[idx] + lows[idx] + closes[idx]) / 3.0);
    }
    let mean_tp = mean(&typical_prices)?;
    let mut mean_dev = 0.0;
    for tp in &typical_prices {
        mean_dev += (tp - mean_tp).abs();
    }
    mean_dev /= period as f64;
    if mean_dev == 0.0 {
        return None;
    }
    let last_tp = (highs.last()? + lows.last()? + closes.last()?) / 3.0;
    Some((last_tp - mean_tp) / (0.015 * mean_dev))
}

/// EMA Cruzamiento
fn ema_cross(closes: &[f64], fast: usize, slow: usize) -> Option<SignalDirection> {
    if closes.len() < slow + 1 {
        return None;
    }
    let fast_ema_now = ema(closes, fast)?;
    let slow_ema_now = ema(closes, slow)?;
    let fast_ema_prev = ema(&closes[..closes.len() - 1], fast)?;
    let slow_ema_prev = ema(&closes[..closes.len() - 1], slow)?;

    let cross_up = fast_ema_prev <= slow_ema_prev && fast_ema_now > slow_ema_now;
    let cross_down = fast_ema_prev >= slow_ema_prev && fast_ema_now < slow_ema_now;

    if cross_up {
        Some(SignalDirection::Buy)
    } else if cross_down {
        Some(SignalDirection::Sell)
    } else {
        None
    }
}

/// Precio Justo
fn fair_price(closes: &[f64], period: usize) -> Option<f64> {
    sma(closes, period)
}

/// Close Price indicator
fn close_price_signal(closes: &[f64], period: usize) -> Option<SignalDirection> {
    if closes.len() < period + 1 {
        return None;
    }
    let sma_val = sma(closes, period)?;
    let close = *closes.last()?;
    if close > sma_val {
        Some(SignalDirection::Buy)
    } else if close < sma_val {
        Some(SignalDirection::Sell)
    } else {
        None
    }
}

/// Combina senales (AND estricto)
fn combine_signals(signals: &[SignalDirection]) -> SignalDirection {
    if signals.is_empty() {
        return SignalDirection::None;
    }
    let all_buy = signals.iter().all(|&s| s == SignalDirection::Buy);
    let all_sell = signals.iter().all(|&s| s == SignalDirection::Sell);
    if all_buy {
        SignalDirection::Buy
    } else if all_sell {
        SignalDirection::Sell
    } else {
        SignalDirection::None
    }
}

/// Combina senales con umbral de consenso
fn combine_signals_with_threshold(signals: &[SignalDirection], threshold: f64) -> SignalDirection {
    if signals.is_empty() || threshold <= 0.0 || threshold > 1.0 {
        return SignalDirection::None;
    }
    let with_signal: Vec<_> = signals.iter().filter(|&&s| s != SignalDirection::None).collect();
    if with_signal.is_empty() {
        return SignalDirection::None;
    }
    let total = with_signal.len();
    let buy_count = with_signal.iter().filter(|&&s| *s == SignalDirection::Buy).count();
    let sell_count = with_signal.iter().filter(|&&s| *s == SignalDirection::Sell).count();
    let threshold_count = ((total as f64) * threshold).ceil() as usize;

    // Require clear majority: one side meets threshold AND exceeds the other side
    let buy_wins = buy_count >= threshold_count && buy_count > sell_count;
    let sell_wins = sell_count >= threshold_count && sell_count > buy_count;

    if buy_wins {
        SignalDirection::Buy
    } else if sell_wins {
        SignalDirection::Sell
    } else {
        SignalDirection::None
    }
}

/// Ejecuta un indicador especifico
fn run_indicator(
    id: &str,
    series: &PriceSeries,
    params: &HashMap<String, f64>,
) -> Option<SignalDirection> {
    let closes = &series.closes;
    let highs = &series.highs;
    let lows = &series.lows;

    match id {
        "rsi" => {
            let period = *params.get("periodo").unwrap_or(&14.0) as usize;
            rsi(closes, period).map(|v| {
                let overbought = *params.get("sobrecompra").unwrap_or(&70.0);
                let oversold = *params.get("sobreventa").unwrap_or(&30.0);
                if v > overbought {
                    SignalDirection::Sell
                } else if v < oversold {
                    SignalDirection::Buy
                } else {
                    SignalDirection::None
                }
            })
        }
        "macd" => {
            let fast = *params.get("rapida").unwrap_or(&12.0) as usize;
            let slow = *params.get("lenta").unwrap_or(&26.0) as usize;
            let signal = *params.get("senal").unwrap_or(&9.0) as usize;
            macd(closes, fast, slow, signal).map(|(macd_line, signal_line)| {
                if macd_line > signal_line {
                    SignalDirection::Buy
                } else if macd_line < signal_line {
                    SignalDirection::Sell
                } else {
                    SignalDirection::None
                }
            })
        }
        "bollinger" => {
            let period = *params.get("periodo").unwrap_or(&20.0) as usize;
            let std_dev = *params.get("desviacion").unwrap_or(&2.0);
            bollinger(closes, period, std_dev).map(|(upper, _, lower)| {
                let close = *closes.last().unwrap_or(&0.0);
                if close > upper {
                    SignalDirection::Sell
                } else if close < lower {
                    SignalDirection::Buy
                } else {
                    SignalDirection::None
                }
            })
        }
        "stochastic" => {
            let period = *params.get("periodo").unwrap_or(&14.0) as usize;
            stochastic(highs, lows, closes, period).map(|(k, _)| {
                let overbought = *params.get("sobrecompra").unwrap_or(&80.0);
                let oversold = *params.get("sobreventa").unwrap_or(&20.0);
                if k > overbought {
                    SignalDirection::Sell
                } else if k < oversold {
                    SignalDirection::Buy
                } else {
                    SignalDirection::None
                }
            })
        }
        "cci" => {
            let period = *params.get("periodo").unwrap_or(&20.0) as usize;
            cci(highs, lows, closes, period).map(|v| {
                let overbought = *params.get("sobrecompra").unwrap_or(&100.0);
                let oversold = *params.get("sobreventa").unwrap_or(&-100.0);
                if v > overbought {
                    SignalDirection::Sell
                } else if v < oversold {
                    SignalDirection::Buy
                } else {
                    SignalDirection::None
                }
            })
        }
        "ema_cruzamiento" => {
            let fast = *params.get("rapida").unwrap_or(&9.0) as usize;
            let slow = *params.get("lenta").unwrap_or(&21.0) as usize;
            ema_cross(closes, fast, slow)
        }
        "close_price" => {
            let period = *params.get("periodo").unwrap_or(&20.0) as usize;
            close_price_signal(closes, period)
        }
        "precio_justo" => {
            let period = *params.get("periodo").unwrap_or(&20.0) as usize;
            fair_price(closes, period).map(|fp| {
                let close = *closes.last().unwrap_or(&0.0);
                let threshold = *params.get("umbral").unwrap_or(&0.5);
                let diff_pct = ((close - fp) / fp) * 100.0;
                if diff_pct > threshold {
                    SignalDirection::Sell
                } else if diff_pct < -threshold {
                    SignalDirection::Buy
                } else {
                    SignalDirection::None
                }
            })
        }
        "top_traders" | "taker_flow" => None,
        "ai_indicator" => None,
        _ => None,
    }
}

/// Analiza un bot y genera la senal (equivalente a analizarBot en senal-motor.server.ts)
async fn analyze_bot_internal(
    config: &SignalConfig,
    pair: &str,
    interval: &str,
) -> anyhow::Result<BotAnalysis> {
    let candles = get_closed_candles(pair, interval, 500, "futuros").await?;

    if candles.len() < 50 {
        return Ok(BotAnalysis {
            signal: SignalDirection::None,
            regimen: Regimen::Lateral,
            volatility_pct: None,
            change_pct: None,
            detail: "Datos insuficientes".to_string(),
            allowed: false,
            reason: "No hay suficientes velas para analizar".to_string(),
            indicators_used: vec![],
        });
    }

    let ohlc_candles: Vec<VelaOHLC> = candles.iter().map(|c| VelaOHLC {
        high: c.high,
        low: c.low,
        close: c.close,
    }).collect();

    let (regimen, vol_pct, change_pct, detail) = detect_regime_internal(
        &ohlc_candles,
        config.filtro_regimen_ventana as usize,
        config.filtro_regimen_umbral_volatilidad_pct,
        config.filtro_regimen_umbral_tendencia_pct,
    );

    let strategy_type = determine_strategy_type(&config.indicator_ids);
    let (allowed, reason) = can_trade_in_regime(regimen, strategy_type, config.filtro_regimen_activo);

    if !allowed {
        return Ok(BotAnalysis {
            signal: SignalDirection::None,
            regimen,
            volatility_pct: vol_pct,
            change_pct: change_pct,
            detail,
            allowed: false,
            reason,
            indicators_used: config.indicator_ids.clone(),
        });
    }

    let price_series = candles_to_price_series(&candles);
    let mut signals = Vec::new();
    let mut used_indicators = Vec::new();

    for id in &config.indicator_ids {
        let params = config.params.get(id).cloned().unwrap_or_default();
        if let Some(signal) = run_indicator(id, &price_series, &params) {
            signals.push(signal);
            used_indicators.push(id.clone());
        }
    }

    let final_signal = if let Some(threshold) = config.umbral_consenso {
        combine_signals_with_threshold(&signals, threshold)
    } else {
        combine_signals(&signals)
    };

    Ok(BotAnalysis {
        signal: final_signal,
        regimen,
        volatility_pct: vol_pct,
        change_pct: change_pct,
        detail,
        allowed: true,
        reason: "Analisis completado".to_string(),
        indicators_used: used_indicators,
    })
}

// ===========================================
// COMANDOS TAURI
// ===========================================

/// Obtiene velas cerradas para un simbolo
#[tauri::command]
pub async fn get_candles(options: CandleOptions) -> Result<CandlesResult, String> {
    let market = options.market.as_deref().unwrap_or("futuros");
    let interval = options.interval.as_deref().unwrap_or("1h");
    let limit = options.limit.unwrap_or(500) as usize;
    let symbol = options.symbol.to_uppercase();

    let cache_key = format!("{}:{}:{}:{}", symbol, interval, limit, market);
    let cache = get_candle_cache();

    if let Some(cached) = cache.get(&cache_key) {
        return Ok(CandlesResult {
            candles: cached,
            cached: true,
            source: "cache".to_string(),
        });
    }

    match fetch_candles_from_binance(&options).await {
        Ok(candles) => {
            cache.insert(cache_key, candles.clone());
            Ok(CandlesResult {
                candles,
                cached: false,
                source: "binance".to_string(),
            })
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Detecta el regimen de mercado para un par
#[tauri::command]
pub async fn detect_regime(
    symbol: String,
    interval: Option<String>,
    window: Option<u32>,
    vol_threshold: Option<f64>,
    trend_threshold: Option<f64>,
) -> Result<BotAnalysis, String> {
    let interval = interval.as_deref().unwrap_or("1h");
    let window = window.unwrap_or(20) as usize;
    let vol_threshold = vol_threshold.unwrap_or(4.0);
    let trend_threshold = trend_threshold.unwrap_or(1.5);

    let candles = get_closed_candles(&symbol, interval, 500, "futuros").await
        .map_err(|e| e.to_string())?;

    if candles.len() < 50 {
        return Err("Datos insuficientes".to_string());
    }

    let ohlc: Vec<VelaOHLC> = candles.iter().map(|c| VelaOHLC {
        high: c.high,
        low: c.low,
        close: c.close,
    }).collect();

    let (regimen, vol_pct, change_pct, detail) = detect_regime_internal(&ohlc, window, vol_threshold, trend_threshold);

    Ok(BotAnalysis {
        signal: SignalDirection::None,
        regimen,
        volatility_pct: vol_pct,
        change_pct: change_pct,
        detail,
        allowed: true,
        reason: "Regimen detectado".to_string(),
        indicators_used: vec![],
    })
}

/// Analiza un bot y devuelve la senal completa
#[tauri::command]
pub async fn analyze_bot(
    config: SignalConfig,
    pair: String,
    interval: Option<String>,
) -> Result<BotAnalysis, String> {
    let interval = interval.as_deref().unwrap_or("1h");
    analyze_bot_internal(&config, &pair, interval).await.map_err(|e| e.to_string())
}

/// Obtiene la senal directa para un par (version simplificada)
#[tauri::command]
pub async fn get_signal(
    indicator_ids: Vec<String>,
    pair: String,
    interval: Option<String>,
    params: Option<HashMap<String, HashMap<String, f64>>>,
    consensus_threshold: Option<f64>,
    regime_filter: Option<bool>,
) -> Result<BotAnalysis, String> {
    let interval = interval.as_deref().unwrap_or("1h");
    let config = SignalConfig {
        indicator_ids,
        strategy_id: None,
        params: params.unwrap_or_default(),
        umbral_consenso: consensus_threshold,
        filtro_regimen_activo: regime_filter.unwrap_or(true),
        filtro_regimen_ventana: 20,
        filtro_regimen_umbral_volatilidad_pct: 4.0,
        filtro_regimen_umbral_tendencia_pct: 1.5,
    };

    analyze_bot_internal(&config, &pair, interval).await.map_err(|e| e.to_string())
}

/// Calcula tamano de posicion por riesgo
#[tauri::command]
pub async fn calculate_risk_size(input: RiskSizeInput) -> Result<RiskSizeResult, String> {
    let capital = input.capital;
    let risk_per_trade = input.risk_per_trade;
    let stop_loss_pct = input.stop_loss_pct;
    let max_capital_fraction = input.max_capital_fraction;
    let atr_pct = input.atr_pct;
    let stop_by_atr = input.stop_by_atr;

    if capital <= 0.0 {
        return Ok(RiskSizeResult {
            ok: false,
            amount: 0.0,
            risk_pct: 0.0,
            stop_used_pct: 0.0,
            reason: Some("Sin capital.".to_string()),
        });
    }
    if risk_per_trade <= 0.0 {
        return Ok(RiskSizeResult {
            ok: false,
            amount: 0.0,
            risk_pct: 0.0,
            stop_used_pct: 0.0,
            reason: Some("El riesgo por operación debe ser mayor que cero.".to_string()),
        });
    }

    let mut stop = stop_loss_pct;
    if let (Some(stop_atr), Some(atr_pct_val)) = (stop_by_atr, atr_pct) {
        let stop_atr_calc = stop_atr * atr_pct_val;
        if stop_atr_calc > stop {
            stop = stop_atr_calc;
        }
    }
    if stop <= 0.0 {
        return Ok(RiskSizeResult {
            ok: false,
            amount: 0.0,
            risk_pct: 0.0,
            stop_used_pct: 0.0,
            reason: Some("Falta stop-loss: sin stop no se puede calcular el riesgo.".to_string()),
        });
    }

    let by_risk = (capital * risk_per_trade) / (stop / 100.0);
    let by_cap = capital * max_capital_fraction.max(0.0);
    let amount = by_risk.min(by_cap);
    let effective_risk = (amount * (stop / 100.0)) / capital;

    Ok(RiskSizeResult {
        ok: true,
        amount: (amount * 1e8).round() / 1e8,
        risk_pct: (effective_risk * 10000.0).round() / 10000.0,
        stop_used_pct: (stop * 10000.0).round() / 10000.0,
        reason: None,
    })
}

/// Lee la configuracion de senales (placeholder - en produccion vendria de BD)
#[tauri::command]
pub async fn read_signal_config() -> Result<SignalConfig, String> {
    let mut m = HashMap::new();
    m.insert("rsi".to_string(), {
        let mut p = HashMap::new();
        p.insert("periodo".to_string(), 14.0);
        p.insert("sobrecompra".to_string(), 70.0);
        p.insert("sobreventa".to_string(), 30.0);
        p
    });
    m.insert("macd".to_string(), {
        let mut p = HashMap::new();
        p.insert("rapida".to_string(), 12.0);
        p.insert("lenta".to_string(), 26.0);
        p.insert("senal".to_string(), 9.0);
        p
    });

    Ok(SignalConfig {
        indicator_ids: vec!["rsi".to_string(), "macd".to_string()],
        strategy_id: None,
        params: m,
        umbral_consenso: Some(0.66),
        filtro_regimen_activo: true,
        filtro_regimen_ventana: 20,
        filtro_regimen_umbral_volatilidad_pct: 4.0,
        filtro_regimen_umbral_tendencia_pct: 1.5,
    })
}

#[tauri::command]
pub async fn get_server_port() -> u16 {
    std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3127)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_atr() {
        let candles = vec![
            VelaOHLC { high: 105.0, low: 95.0, close: 100.0 },
            VelaOHLC { high: 110.0, low: 100.0, close: 105.0 },
            VelaOHLC { high: 115.0, low: 105.0, close: 110.0 },
            VelaOHLC { high: 112.0, low: 108.0, close: 110.0 },
            VelaOHLC { high: 118.0, low: 110.0, close: 115.0 },
        ];
        let result = atr(&candles, 3);
        assert!(result.is_some());
        assert!(result.unwrap() > 0.0);
    }

    #[test]
    fn test_atr_pct() {
        let candles = vec![
            VelaOHLC { high: 105.0, low: 95.0, close: 100.0 },
            VelaOHLC { high: 110.0, low: 100.0, close: 105.0 },
            VelaOHLC { high: 115.0, low: 105.0, close: 110.0 },
        ];
        let result = atr_pct(&candles, 2);
        assert!(result.is_some());
    }

    #[test]
    fn test_rsi() {
        let closes = vec![100.0, 102.0, 101.0, 105.0, 107.0, 106.0, 110.0, 112.0, 111.0, 115.0, 117.0, 116.0, 120.0, 122.0, 121.0];
        let result = rsi(&closes, 14);
        assert!(result.is_some());
        let rsi_val = result.unwrap();
        assert!(rsi_val >= 0.0 && rsi_val <= 100.0);
    }

    #[test]
    fn test_sma() {
        let series = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(sma(&series, 3), Some(4.0));
        assert_eq!(sma(&series, 10), None);
    }

    #[test]
    fn test_ema() {
        let series = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = ema(&series, 3);
        assert!(result.is_some());
    }

    #[test]
    fn test_combine_signals() {
        assert_eq!(
            combine_signals(&[SignalDirection::Buy, SignalDirection::Buy]),
            SignalDirection::Buy
        );
        assert_eq!(
            combine_signals(&[SignalDirection::Buy, SignalDirection::Sell]),
            SignalDirection::None
        );
        assert_eq!(
            combine_signals(&[SignalDirection::Sell, SignalDirection::Sell]),
            SignalDirection::Sell
        );
        assert_eq!(combine_signals(&[]), SignalDirection::None);
    }

    #[test]
    fn test_combine_signals_threshold() {
        assert_eq!(
            combine_signals_with_threshold(&[SignalDirection::Buy, SignalDirection::Buy, SignalDirection::Sell], 0.66),
            SignalDirection::Buy
        );
        assert_eq!(
            combine_signals_with_threshold(&[SignalDirection::Buy, SignalDirection::Sell, SignalDirection::None], 0.5),
            SignalDirection::None
        );
    }

    #[test]
    fn test_detect_regime() {
        let candles: Vec<VelaOHLC> = (0..30).map(|i| VelaOHLC {
            high: 100.0 + i as f64 * 2.0,
            low: 99.0 + i as f64 * 2.0,
            close: 100.0 + i as f64 * 2.0,
        }).collect();
        let (regime, _, _, _) = detect_regime_internal(&candles, 20, 4.0, 1.5);
        assert_eq!(regime, Regimen::TendenciaAlcista);

        let candles: Vec<VelaOHLC> = (0..30).map(|i| VelaOHLC {
            high: 101.0,
            low: 99.0,
            close: 100.0 + (i % 2) as f64 * 0.5,
        }).collect();
        let (regime, _, _, _) = detect_regime_internal(&candles, 20, 4.0, 1.5);
        assert_eq!(regime, Regimen::Lateral);
    }

    #[test]
    fn test_can_trade_in_regime() {
        assert_eq!(
            can_trade_in_regime(Regimen::VolatilidadExtrema, IndicatorType::Trend, true),
            (false, "Volatilidad extrema: no se abre posicion (el slippage real se dispara y el stop se salta).".to_string())
        );
        assert_eq!(
            can_trade_in_regime(Regimen::TendenciaAlcista, IndicatorType::Reversion, true),
            (false, "Estrategia de reversion en TendenciaAlcista: comprar en contra-tendencia es la forma tipica de perder dinero.".to_string())
        );
        assert_eq!(
            can_trade_in_regime(Regimen::Lateral, IndicatorType::Reversion, true),
            (true, "Régimen compatible con la estrategia.".to_string())
        );
    }
}