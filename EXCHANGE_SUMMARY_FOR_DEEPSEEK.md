# Exchange Framework Summary for DeepSeek
## Escenario A: Inversor Retail EU/EE.UU., $5k-$20k, Riesgo Medio, Sin Derivados

*Generated from EXCHANGE_FRAMEWORK_DATA.md on 2026-12-23*

---

## 🎯 Perfil del Escenario A

| Campo | Valor |
|-------|-------|
| **Jurisdicción** | Residente EU o UE, regulación SEC/FCA aplicable |
| **Capital** | $5,000 - $20,000 USD disponibles |
| **Horizonte** | Mediano plazo (1-3 años), revisión semanal |
| **Riesgo** | Tolerancia media, drawdown máximo 15% |
| **Experiencia** | 1-3 años trading manual, bots simples básicos |
| **Productos** | Cripto spot/futuros (sin margen/apalancamiento), ETFs, acciones |
| **Automatización** | Semi-automática: alertas + confirmación manual ocasional |
| **Objetivo** | Crecimiento y diversificación del portafolio |
| **Restricciones** | Comisión < 0.1% por operación, liquidez alta, ejecución < 5s |

---

## ✅ Plataformas RECOMENDADAS para Escenario A

### Crypto Spot (Regulados, Sin Derivados Apalancados)

| Platform | Licencia | Disponibilidad | Comisiones Spot | Ideal Para |
|----------|----------|----------------|-----------------|------------|
| **Coinbase** | SEC, FCA, ASIC, MAS, CySEC | EE.UU. (48 estados) + EU/UK/CA/AU/SG | 0.4% | Máximo cumplimiento regulatorio |
| **Kraken** | FCA, FinCEN, ASIC, AUSTRAC | EU/EE.UU./Reino Unido/Japón/Australia | 0.16%/0.26% | Regulación completa, seguridad |
| **Bitstamp** | FCA, MAS, NYDFS (BitLicense) | EE.UU., EU, UK, Canadá, Australia, Singapur | 0.3% | *"Fully regulado, sin apalancamiento excesivo"* |

### Acciones/ETFs (Sin Derivados)

| Platform | Licencia | Disponibilidad | Comisiones | Ideal Para |
|----------|----------|----------------|------------|------------|
| **Interactive Brokers** | SEC, FCA, ASIC, MAS, SFC | Global salvo países sancionados | $0.005/acción | Tecnología institucional, todos los productos |
| **Alpaca** | SEC, FINRA, SIPC | Solo EE.UU. | $0 comisión (stocks/ETFs) | REST/WebSocket puro, Python-first |
| **Tradier** | SEC, FINRA, SIPC | Solo EE.UU. | $3.50/trade + $0.35/contract | API-first independencia broker |
| **TradeStation** | SEC, FINRA, SIPC | EE.UU./Canadá/UK/Japan/Singapur | $0 (stocks/ETFs) | API con EasyLanguage |

### Robo-Advisors (Inversión Pasiva Automatizada)

| Platform | Licencia | Mínimo | AUM | Ideal Para |
|----------|----------|--------|-----|------------|
| **Betterment** | SEC, FINRA, SIPC | $0 (Digital) | 0.25% AUM | Rebalanceo automático, tax-loss harvesting |
| **Wealthfront** | SEC, FINRA, SIPC | $500 | 0.25% AUM | Tax-loss harvesting, riesgo paridad, crypto trust |

---

## ❌ Plataformas NO RECOMENDADAS para Escenario A

### Demasiado Alto Riesgo (Derivados Excesivos)

| Platform | Por Qué No |
|----------|------------|
| **Deriv** | Hasta 1000x apalancamiento sintético - contrario a "sin derivados" |
| **Pepperstone** | Hasta 500x apalancamiento (ASIC) - perfil de riesgo muy alto |
| **IG** | CFDs, opciones, futuros con 30x/50x apalancamiento |
| **Bybit** | Restricciones geográficas (UK incluido) + hasta 100x |
| **OKX** | Restricciones (no US, Canadá, Singapur, UK, Malaysia) |

### Custodia No Apropiada

| Platform | Problema |
|----------|----------|
| **Uniswap v3** | DeFi/No custodia - escenario prefiere custodia segregada |
| **Aave/Compound/GMX/dYdX** | Protocolos DeFi con apalancamiento (80% LTV, 50x, 20x) |
| **FTMO/Topstep/The5ers** | Prop firms con evaluaciones y apalancamiento alto (hasta 100x) |

---

## 🔧 Integración Técnica (Proyecto deal-maker-bot-trading)

### Código Actual `src/lib/exchanges.ts`:
- **Soportado**: Binance ✅ (condicional), Coinbase Advanced ✅, Kraken ✅
- **No priorizado**: Bybit V5 🚧, OKX 🚧, KuCoin 🚧

### Nuevos Agregados para Escenario A:
- **Bitstamp** ✅ (agregado con metadatos completos)
- **Interactive Brokers** ✅ (reforzado para acciones/ETFs)
- **Alpaca** ✅ (API-first EE.UU. para bots técnicos)
- **Betterment/Wealthfront** ✅ (robo-advisors inversión pasiva)
- **Tradier** ✅ (API-first EE.UU.)
- **TradeStation** ✅ (multi-país, EasyLanguage)

### Funciones de Testing Agregadas:
- **testBitstamp()** implementada en `src/lib/exchange-clients.server.ts`
- Autenticación HMAC-SHA256 para Bitstamp API
- Validación de errores y restricciones geográficas

### Consideraciones Técnicas Clave:
1. **HMAC Authentication**: Todos los exchanges mayores usan firmas HMAC-SHA256/SHA-512
2. **Rate Limiting**: Kraken público 1 req/s, Bybit spot 120 req/s, OKX spot 10 req/s
3. **Restricciones Geográficas**: Israel bloqueado en múltiples exchanges
4. **Modelo Custodia**: Preferir custodia segregada (IBKR, Bitstamp) vs exchange (Binance, OKX)
5. **Withdrawal Disabled**: Testing siempre con Withdraw OFF, kill-switch obligatorio
6. **Comisiones < 0.1%**: Algunos requieren volumen alto para alcanzar este threshold

---

## 📊 Tabla Resumen Rápida (para DeepSeek)

| Categoría | Platform | Status | Comisión | Apalancamiento | Custodia |
|-----------|----------|--------|----------|----------------|----------|
| **Crypto Spot** | Coinbase | ✅ Recomendado | 0.4% | Hasta 5x (US) | Custodial insured |
| | Kraken | ✅ Recomendado | 0.16-0.26% | Hasta 5x (US), 50x (no US) | Custodial |
| | Bitstamp | ✅ Recomendado | 0.3% | Hasta 5x | Custodial |
| **Acciones/ETFs** | Interactive Brokers | ✅ Recomendado | $0.005/acción | Hasta 25x | Segregated, SIPC $500k |
| | Alpaca | ✅ Recomendado | $0 (stocks/ETFs) | Hasta 4x (Reg T) | Segregated, SIPC |
| | Tradier | ✅ Recomendado | $3.50/trade | Hasta 4x (Reg T) | Segregated, SIPC |
| **Robo-Advisors** | Betterment | ✅ Recomendado | 0.25% AUM | N/A | Segregated, SIPC |
| | Wealthfront | ✅ Recomendado | 0.25% AUM | N/A | Segregated, SIPC |

---

## ⚠️ Factores Críticos de Decisión

| Factor | Qué Verificar para Escenario A |
|--------|-------------------------------|
| **Jurisdicción Regulatoria** | ¿La plataforma acepta tu residencia? (EE.UU./EU differences) |
| **Límites de Tasa API** | ¿WebSocket/REST suficiente para frecuencia? (Kraken 1 req/s público) |
| **Costo de Datos Históricos** | Algunos cobran $100+/mes por datos de calidad |
| **Calls de Margen** | El apalancamiento multiplica riesgo - verificar margen mantenimiento |
| **Velocidad de Retiro** | Crypto: instantáneo; Tradicional: 1-5 días |
| **Reporte Fiscal** | IBKR/Saxo proveen 1099; exchanges de cripto varían |

---

## 🚀 Próximos Pasos Sugeridos

1. **Definir residencia exacta** (país/estado específico) para filtrar plataformas
2. **Probar API sandbox** de 2-3 plataformas recomendadas
3. **Abrir cuenta de prueba** con capital mínimo antes de escalar
4. **Configurar kill-switch** y verificación de whitelist IP
5. **Revisar reporte fiscal** requirements para tu jurisdicción

---

*Datos sourced from public regulatory filings and exchange documentation. Always verify current terms directly with each platform before integration.*