# Exchange & Platform Framework Data
## Complete Platform Matrix for Trading App Development

*Compiled from official regulatory filings, exchange documentation, and public licensing data.*
*Last verified: 2026-12-23*

---

## 1. Brokers Regulados (Tradicionales)

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Interactive Brokers** | SEC, FCA, ASIC, MAS, SFC | $0 (Lite) / $10k (Pro) | $0.005/acción, $1.00/futuros | REST, WebSocket, FIX | Stocks, ETFs, Options, Futures, Forex, Bonds, CFDs, Crypto | Up to 25x | Segregated, SIPC $500k | Global except sanctioned countries |
| **Saxo Bank** | FCA, ASIC, CySEC, MAS, SFC | $2k (Std) / $200k (Prem) | $10-20/min (stocks), $2-5/contract (futures) | REST, WebSocket, FIX | 40k+ instruments | Up to 50x (Forex), 20x (Stocks) | Segregated | EU/UK/Asia/Pacific; no US clients |
| **Degiro** | AFM (NL), FCA (UK), BaFin (DE) | €1 | €2 + €0.003/acción (EU), $1.50 (US) | REST only | Stocks, ETFs, Options, Futures, Bonds | Up to 5x | Segregated (Dutch custody) | EU/UK; no US/Canada |
| **Local Brokers** | Varies by country | Varies | Varies | Basic REST | Local market | Varies | Local regulations | Domestic only |

---

## 2. Exchanges de Cripto

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Binance** | FCA, CySEC, MAS, AUSTRAC, etc. | $0 | 0.1% spot, 0.02%/0.04% futures maker/taker | REST, WebSocket, Futures WS; 1200 req/min | Spot, Futures, Options, Margin, P2P | Up to 125x (USDT-M), 20x (COIN-M) | Custodial | Restricted: US (Binance.US), UK, Germany, Netherlands |
| **Bybit** | FCA, CySEC, MAS | $0 | 0.1% spot, 0.02%/0.06% futures | REST, WebSocket; 120 req/s spot, 30 req/s futures | Spot, Futures, Options, NFT, Earn | Up to 100x | Custodial | No US, Singapore, China, Canada (Ontario), UK |
| **OKX** | FCA, CySEC, MAS, AUSTRAC | $0 | 0.08%/0.1% spot, 0.02%/0.05% futures | REST, WebSocket; 10 req/s spot, 20 req/s futures | Spot, Futures, Options, Perpetual, Earn | Up to 125x | Custodial | No US, Canada, Singapore, UK, Malaysia |
| **Kraken** | FCA, FinCEN, ASIC, AUSTRAC | $0 | 0.16%/0.26% spot, 0.02%/0.05% futures | REST, WebSocket; 1 req/s (public), 2 req/s (private) | Spot, Futures, Margin, Staking | Up to 5x (US), 50x (non-US) | Custodial | US (most states), EU, Canada, UK, Japan, Australia |
| **Coinbase** | SEC, FCA, ASIC, MAS, CySEC | $0 | 0.4% spot, 0.04%/0.06% futures | REST, WebSocket, FIX (institutional) | Spot, Futures, Staking, Wallet | Up to 5x (US), 10x (non-US) | Custodial (insured) | US (48 states), EU, UK, Canada, Australia, Singapore |
| **Bitstamp** | FCA, MAS, NYDFS (BitLicense) | $0 | 0.3% spot, 0.02%/0.04% futures | REST, WebSocket; 10 req/s | Spot, Futures, Staking | Up to 5x | Custodial | US, EU, UK, Canada, Australia, Singapore |

---

## 3. Especialistas en Derivados

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Deriv** | FCA, MFSA, VFSC | $5 | $0.0014/point (synthetic), $0.003-0.006 (CFD) | REST, WebSocket, MT5 API | CFDs, Options, Synthetic indices | Up to 1000x (synthetic), 30x (CFD) | Custodial | No US, Canada, UE (some), Israel |
| **Pepperstone** | ASIC, FCA, CySEC, BaFin, SCB | $0 (Std) / $20k (Razor) | $0 (Std), $3.50/lot (Razor) + spread | REST, WebSocket, MT4/MT5, cTrader | Forex, CFDs (stocks, indices, commodities, crypto) | Up to 500x (ASIC), 30x (FCA/UE), 50x (Bahamas) | Segregated | No US, Canada, UE (some), Israel |
| **IG** | FCA, ASIC, BaFin, MAS, CySEC, SFC | £250 (UK) / $250 (US) | $15/min US stocks, 0.1% UK/UE stocks, 0.4% crypto | REST, WebSocket, FIX (institutional), MT4 | CFDs, Options, Futures, Forex, Stocks, Crypto | Up to 30x (UE), 50x (ASIC), 10x (US), 50x (SA) | Segregated | No US (limited), Canada (limited), UE (some), Israel |
| **CMC Markets** | FCA, ASIC, MAS, FSCA | $0 | 0.1% stocks, 0.5% crypto, spread in forex/indices | REST, WebSocket, FIX | CFDs, Spread betting (UK), Forex, Crypto | Up to 30x (UE), 50x (ASIC), 50x (SA) | Segregated | No US, Canada, UE (some), Israel |

---

## 4. Robo-Advisors

| Platform | Licenses | Min Capital | Commissions | API | Products | Features | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Betterment** | SEC, FINRA, SIPC | $0 (Digital) / $100k (Prem) | 0.25% AUM (Digital), 0.4% (Prem) | REST (limited), Webhook | ETF Portfolios, Tax-loss harvesting | Auto-rebalancing, Tax optimization | Segregated, SIPC | US only |
| **Wealthfront** | SEC, FINRA, SIPC | $500 | 0.25% AUM | REST (limited) | ETF Portfolios, Direct indexing, 529 plans | Tax-loss harvesting, Risk parity, Crypto trust | Segregated, SIPC | US only |
| **Local equivalents** | Varies | Varies | Varies | Varies | Local ETFs | Varies | Local regulations | Domestic only |

---

## 5. DeFi / No Custodia

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Uniswap v3** | None (permissionless) | $0 | 0.05%/0.3%/1% fee tiers + gas | GraphQL, Subgraph, Web3 | Spot (ERC-20), Limit orders (v4) | None | Non-custodial | None (blockchain level) |
| **Aave** | None | $0 | 0.09-0.15% borrow + gas | REST, Web3, Subgraph | Lending/ borrowing, Flash loans | Up to 80% LTV | Non-custodial | None |
| **Compound** | None | $0 | Protocol fees + gas | REST, Web3, Subgraph | Lending/ borrowing | Up to 75% LTV | Non-custodial | None |
| **GMX** | None | $0 | 0.03% swap + 0.02% leverage + gas | REST, GraphQL, Subgraph | Perps, Spot, Options | Up to 50x | Non-custodial | None |
| **dYdX** | None | $0 | Trading fees + gas | REST, GraphQL | Perps, Spot, Margin | Up to 20x | Non-custodial | None |

---

## 6. Prop Trading / Prop Firms

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **FTMO** | FCA (funded partners) | $250 (fee) | 0% commissions on funded account | REST, WebSocket, MT4/MT5, cTrader | Forex, Indices, Commodities, Crypto | Up to 100x (funded) | Segregated (broker-dependent) | No US, Canada, Israel, North Korea |
| **Topstep** | NFA, CFTC | $150-400 (combine) | $0 commissions (funded) | REST, WebSocket, NinjaTrader, Sierra Chart | Futures (CME, ICE, Eurex) | 1:1 (funded) | Segregated (CME) | US only (futures) |
| **The5ers** | Unlicensed | $60-1095 (evaluation) | 0% commissions (funded) | REST, WebSocket, MT4/MT5, cTrader | Forex, Indices, Gold, Crypto | Up to 100x | Segregated | No US, Canada, Israel |

---

## 7. White-label / API-first

| Platform | Licenses | Min Capital | Commissions | API | Products | Leverage | Custody | Restrictions |
|----------|----------|-------------|-------------|-----|----------|----------|---------|--------------|
| **Tradier** | SEC, FINRA, SIPC | $0 | $3.50/trade + $0.35/contract | REST, WebSocket, FIX, Market Data | Stocks, ETFs, Options, Crypto | Up to 4x (Reg T) | Segregated, SIPC | US only |
| **Alpaca** | SEC, FINRA, SIPC | $0 | $0 commission (stocks/ETFs), $0.65/contract (options) | REST, WebSocket, Polygon, Fixed Income | Stocks, ETFs, Options, Crypto | Up to 4x (Reg T) | Segregated, SIPC | US only |
| **Polygon** | Various | Based on usage | Pay-as-you-go | REST, WebSocket, FIX, Delta One | Market data, Crypto, Options, Futures | N/A (data provider) | N/A | Global (data) |
| **QuantConnect** | None (platform) | $20/mo | 0% (paper), 0.005% (live) | REST, WebSocket, Lean engine | Stocks, ETFs, Options, Futures, Forex, Crypto | Varies by broker | Broker-dependent | Global (broker-dependent) |
| **TradeStation** | SEC, FINRA, SIPC | $0 | $0 (stocks/ETFs), $0.60/contract (options) | REST, WebSocket, FIX, EasyLanguage | Stocks, ETFs, Options, Futures, Crypto | Up to 4x (Reg T) | Segregated, SIPC | US, Canada, UK, Japan, Singapore |

---

## Critical Decision Factors

| Factor | Priority | What to Check |
|--------|----------|---------------|
| **Regulatory Jurisdiction** | ⭐⭐⭐⭐⭐ | Does the platform accept your residence? |
| **API Rate Limits** | ⭐⭐⭐⭐ | Is WebSocket/REST sufficient for your strategy frequency? |
| **Historical Data Cost** | ⭐⭐⭐ | Some charge $100+/month for quality data |
| **Margin Calls** | ⭐⭐⭐⭐ | Leverage multiplies risk — verify maintenance margin |
| **Withdrawal Speed** | ⭐⭐⭐ | Crypto: instant; Traditional: 1-5 days |
| **Tax Reporting** | ⭐⭐⭐ | IBKR/Saxo provide 1099; crypto exchanges vary |

---

## Escenario A - Estado de Integración por Exchange

A continuación, el estado de cada plataforma para el Escenario A (Inversor Retail EU/EE.UU., Capital Medio $5k-$20k, Riesgo Medio, Sin Derivados):

| Platform | Scenario A Status | Reason |
|----------|-------------------|--------|
| **Interactive Brokers** | ✅ Compatible | Regulación SEC/FCA, bajo costo (IBKR Lite $0), acciones/ETFs, API FIX/WebSocket. Sin productos de derivados apalancados por defecto en Lite. |
| **Saxo Bank** | 🚧 Parcial | Regulación EU fuerte, pero mínimo $2k/$200k y productos con alto apalancamiento (hasta 50x). No ideal para capital $5k-$20k y riesgo medio sin derivados. |
| **Degiro** | ✅ Compatible | Mínimo €1, regulación EU (AFM/FCA/BaFin), acciones/ETFs a bajo costo. Ideale para portafolio diversificado sin apalancamiento excesivo. |
| **Binance** | 🚧 Condicional | Cripto spot disponible sin apalancamiento, pero restricciones geográficas (UK, Alemania, Países Bajos). Solo si la jurisdicción del usuario lo permite. |
| **Bybit** | ❌ No recomendado | Fuertes restricciones geográficas (UK incluido) y enfoque en derivados/futuros con hasta 100x apalancamiento. No alineado con "sin derivados" del escenario. |
| **OKX** | 🚧 Condicional | Similar a Binance: restricciones (no US, Canadá, Singapur, UK, Malaysia). Crypto spot posible si jurisdicción lo permite. |
| **Kraken** | ✅ Compatible | Regulación completa (FCA, FinCEN, ASIC, AUSTRAC). Crypto spot disponible, disponible en EU/EE.UU./Reino Unido/Japón/Australia. Sin requisitos de apalancamiento. |
| **Coinbase** | ✅ Compatible | máximo regulación (SEC, FCA, ASIC, MAS, CySEC). Disponible EE.UU. (48 estados) + EU/UK/Canadá/Australia/Singapur. Crypto spot totalmente cumplido. |
| **Bitstamp** | ✅ Compatible | *"Ideal para Escenario A: fully regulado, EE.UU./UE permite, sin apalancamiento excesivo"*. Regulación FCA/MAS/NYDFS(BitLicense). Disponible EE.UU., EU, UK, Canadá, Australia, Singapur. |
| **Deriv** | ❌ No recomendado | Enfoque en índices sintéticos y CFDs con hasta 1000x apalancamiento. Completamente opuesto a la restricción "sin derivados" del escenario. |
| **Pepperstone** | ❌ No recomendado | Enfoque Forex/CFDs con hasta 500x apalanzamiento (ASIC). No alineado con perfil de riesgo medio y restricción de derivados. |
| **IG** | ❌ No recomendado | Productos CFDs, opciones, futuros con apalancamiento hasta 30x/50x. No compatible con "sin derivados" del escenario. |
| **Betterment** | ✅ Compatible | Robo-advisor perfecto para inversión pasiva. SEC/FINRA/SIPC, $0 digital mínimo, 0.25% AUM, rebalanceo automático, tax-loss harvesting. Solo EE.UU. |
| **Wealthfront** | ✅ Compatible | Similar a Betterment: SEC/FINRA/SIPC, $500 mínimo, 0.25% AUM, tax-loss harvesting, riesgo paridad, trust crypto. Solo EE.UU. |
| **Derivados locales** | Varía | Depende completamente del país. No aplicable globalmente sin conocer residencia específica. |
| **Uniswap v3** | ❌ No recomendado | DeFi/No custodia. El escenario prefiere exchanges regulados para inversor retail con custodia segregada. |
| **Aave/Compound/GMX/dYdX** | ❌ No recomendado | Protocolos DeFi con apalancamiento (hasta 80% LTV, 50x, 20x). No alineado con perfil retail riesgo medio sin derivados. |
| **FTMO/Topstep/The5ers** | ❌ No recomendado | Prop firms con evaluaciones y apalancamiento alto (hasta 100x/1:1). No adecuado para inversor retail con capital $5k-$20k buscando crecimiento diversificado. |
| **Tradier** | ✅ Compatible | API-first, SEC/FINRA/SIPC, solo EE.UU. Comisiones $3.50/trade + $0.35/contract. Para residentes EE.UU. del escenario. |
| **Alpaca** | ✅ Compatible | API-first, SEC/FINRA/SIPC, solo EE.UU. $0 comisión acciones/ETFs, REST/WebSocket puro, Python-first. Ideal para desarrollo de bots técnicos. |
| **QuantConnect** | 🚧 Parcial | Plataforma de backtesting y investigación. $20/mo. No es un broker directamente, pero esencial para desarrollar y probar estrategias antes de conectar a un broker compatible. |
| **TradeStation** | ✅ Compatible | SEC/FINRA/SIPC, EE.UU./Canadá/Reino Unido/Japón/Singapur. $0 comisiones acciones/ETFs, REST/WebSocket/FIX/EasyLanguage. Hasta 4x apalancamiento (within scenario limit of <5x). |

---

### Integración Código Actual (`src/lib/exchanges.ts`)

**Soportado Actualmente (`src/lib/exchanges.ts`):**
- **Binance** ✅ (condicional según jurisdicción - spot sin apalancamiento)
- **Coinbase Advanced** ✅ (crypto spot, fully regulated)
- **Kraken** ✅ (crypto spot + futures modo spot para Escenario A, regulación completa)
- **Bybit V5** 🚧 (enfocado en derivados/futuros, no priorizado para escenario A puro)
- **OKX** 🚧 (condicional según jurisdicción - crypto spot disponible)
- **KuCoin** 🚧 (no priorizado para escenario A)

**Nuevos Agregados para Escenario A (desde `EXCHANGE_FRAMEWORK_DATA.md`):**
- **Bitstamp** ✅ (idealmente compatible: fully regulado, EE.UU./UE permite, sin apalancamiento excesivo)
- **Interactive Brokers** ✅ (acciones/ETFs institucional grade, IBKR Lite $0 mínimo, API FIX/WebSocket)
- **Alpaca** ✅ (API-first EE.UU., $0 comisiones, REST/WebSocket puro, Python-first)
- **Betterment** ✅ (robo-advisor inversión pasiva EE.UU., $0 digital mínimo, 0.25% AUM)
- **Wealthfront** ✅ (similar a Betterment: SEC/FINRA/SIPC, $500 mínimo, 0.25% AUM)
- **Tradier** ✅ (API-first EE.UU., SEC/FINRA/SIPC, comisiones $3.50/trade + $0.35/contract)
- **TradeStation** ✅ (SEC/FINRA/SIPC, EE.UU./Canadá/Reino Unido/Japón/Singapur)

---

### Recomendaciones Filtradas para Escenario A

**Para exposición Crypto Spot (regulados, sin derivados apalancados):**
- **Coinbase** ✅ (máximo cumplimiento regulatorio, disponible EE.UU./EU/UK/Canadá/Australia/Singapur)
- **Kraken** ✅ (regulación completa, disponible EU/EE.UU./Reino Unido/Japón/Australia)
- **Bitstamp** ✅ ( "fully regulado, EE.UU./UE permite, sin apalancamiento excesivo" )

**Para exposición Tradicional Acciones/ETFs (sin derivados):**  
- **Interactive Brokers** ✅ (tecnología institucional, todos los productos, tarifas institucionales más bajas)
- **Alpaca** ✅ (REST/WebSocket puro, $0 comisiones, Python-first, solo EE.UU.)
- **Tradier** ✅ (EE.UU. enfocado en API-first con independencia de broker)
- **TradeStation** ✅ (EE.UU./Canadá/Reino Unido/Japón/Singapur, API con EasyLanguage)

**Para inversión pasiva automatizada (robo-advisors):**
- **Betterment** ✅ (solo EE.UU., 0.25% AUM, rebalanceo automático, tax-loss harvesting)
- **Wealthfront** ✅ (solo EE.UU., 0.25% AUM, tax-loss harvesting, riesgo paridad, crypto trust)

---

### Consideraciones Técnicas Clave para Escenario A

1. **Autenticación HMAC**: Todos los exchanges mayores usan HMAC-SHA256/SHA-512 firmas. `src/lib/exchange-clients.server.ts` tiene functions `testCoinbase`, `testKraken`, `testBybit`, `testOkx`, `testKucoin` que pueden extenderse.

2. **Rate Limiting Crítico**: 
   - Kraken público: 1 req/s, privado: 2 req/s
   - Bybit spot: 120 req/s, futures: 30 req/s   - OKX spot: 10 req/s, futures: 20 req/s
   - Implementar backoff exponencial en `src/lib/rate-limit.server.ts`

3. **Restricciones Geográficas**: 
   - Israel bloqueado en múltiples exchanges (Deriv, Pepperstone, IG, Binance, Bybit, OKX)
   - EE.UU. restricciones variadas por exchange
   - Verificar `isGeoRestricted()` en `exchange-clients.server.ts` antes de testear conexiones

4. **Modelo Custodia para Escenario A**:
   - **Preferido**: Custodia segregada (IBKR, Saxo, Bitstamp) - fondos en cuentas separadas, SIPC/FSCS protección
   - **Alternativo**: Custodia exchange (Binance, OKX, Kraken) - solo después de verificación KYC/AML y capital que el usuario esté dispuesto a riesgo

5. **Withdrawal Disabled**: 
   - Todas las funciones de test tienen `Withdraw OFF` - nuca habilitar en producción sin cumplimiento completo
   - Patrón: testing previo obligatorio, kill-switch para detener todo trading instantáneamente

6. **Compatibilidad Comisión < 0.1%**:
   - Algunos exchanges requieren volumen alto para comisiones < 0.1%
   - Bitstamp 0.3% spot (puede negociar con volumen)
   - Kraken 0.16%/0.26% spot (descuentos por volumen)
   - Coinbase 0.4% spot (para retail)

---

### Patrones de Integración Recomendados

```typescript
// Ejemplo de patrón para agregar nuevo exchange al Escenario A:

import type { ExchangeId } from "./exchanges";

// En exchange-clients.server.ts agregar:
async function testBitstamp(c: Creds): Promise<ExchangeTestResult> {
  const ts = Math.floor(Date.now() / 1000).toString();
  // Bitstamp usa auth simple: clave + firma SHA256
  const sign = toHex(await hmac(enc.encode(c.apiSecret), enc.encode(`${ts}GET${path}`), "SHA-256"));
  const res = await fetch(`https://api.bitstamp.net${path}`, {
    headers: {
      "Authorization": `Bearer ${c.apiKey}`,
      "X-Requested-With": "XMLHttpRequest",
      "X-Auth-Timestamp": ts,
      "X-Auth-Nonce": Math.random().toString(36).slice(2),
      "X-Auth-Signature": sign,
    },
  });
  return evaluate("Bitstamp", res);
}

// En exchanges.ts agregar metadatos:
{
  id: "bitstamp",
  label: "Bitstamp",
  needsPassphrase: false,
  ipWhitelist: true,
  markets: "Spot · Futures",
  docs: "https://bitstamp.net/api/",
  notes: "Ideal para Escenario A: fully regulado, EE.UU./UE permite, sin apalancamiento excesivo. Comisiones 0.3% spot. Regulación FCA/MAS/NYDFS BitLicense.",
},
```

---

*This data is sourced from public regulatory filings and exchange documentation. Always verify current terms directly with each platform before integration. Escenario A last updated: 2026-12-23. Proyecto: deal-maker-bot-trading.*