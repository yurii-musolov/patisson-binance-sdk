// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    Timestamp,
    serde::serialize_option_as_json,
    spot::{
        AccountType, CancelRestrictions, ContingencyType, ExchangeFilter, ExpiryReason,
        KlineInterval, OrderListOrderStatus, OrderListStatus, OrderResponseType, OrderSide,
        OrderStatus, OrderType, PegOffsetType, PegPriceType, RateLimitInterval, RateLimiter,
        STPMode, SymbolStatus, TimeInForce, WorkingFloor,
    },
};

pub use crate::http::{ParsedHeaders as Headers, Response};

#[derive(Debug, Deserialize, PartialEq)]
pub struct TestConnectivity {}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ServerTime {
    pub server_time: Timestamp,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetExchangeInfoParams {
    /// Single symbol: `?symbol=BNBBTC`. Cannot be combined with `symbols`.
    symbol: Option<String>,
    /// Multiple symbols, sent as a JSON-array literal:
    /// `?symbols=["BTCUSDT","BNBBTC"]` (URL-encoded). Cannot be combined with `symbol`.
    #[serde(serialize_with = "serialize_option_as_json")]
    symbols: Option<Vec<String>>,
    /// Permission filter, sent as a JSON-array literal:
    /// `?permissions=["MARGIN","LEVERAGED"]` (URL-encoded). A single
    /// permission may also be sent as a one-element vec.
    #[serde(serialize_with = "serialize_option_as_json")]
    permissions: Option<Vec<String>>,
    /// Controls whether the content of the permissionSets field is populated or not. Defaults to true
    show_permission_sets: Option<bool>,
    /// Filters symbols that have this tradingStatus. Values: TRADING, END_OF_DAY, HALT, BREAK, CANCEL_ONLY
    /// Cannot be used in combination with symbols or symbol.
    symbol_status: Option<SymbolStatus>,
}

impl GetExchangeInfoParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn symbols(mut self, symbols: Vec<String>) -> Self {
        self.symbols = Some(symbols);
        self
    }

    pub fn permissions(mut self, permissions: Vec<String>) -> Self {
        self.permissions = Some(permissions);
        self
    }

    pub fn show_permission_sets(mut self, value: bool) -> Self {
        self.show_permission_sets = Some(value);
        self
    }

    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeInfo {
    pub timezone: String,
    pub server_time: Timestamp,
    pub rate_limits: Vec<RateLimit>,
    pub exchange_filters: Vec<ExchangeFilter>,
    pub symbols: Vec<SymbolInfo>,
    /// Optional field. Present only when SOR is available.
    /// LINK: <https://github.com/binance/binance-spot-api-docs/blob/master/faqs/sor_faq.md>
    pub sors: Option<Vec<SOR>>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RateLimit {
    pub rate_limit_type: RateLimiter,
    pub interval: RateLimitInterval,
    pub interval_num: u64,
    pub limit: u64,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SymbolInfo {
    pub symbol: String,
    pub status: SymbolStatus,
    pub base_asset: String,
    pub base_asset_precision: u8, // value range: [0:8]
    pub quote_asset: String,
    /// Same as `quote_asset_precision`; Binance will remove it in API v4.
    pub quote_precision: Option<u8>,
    pub quote_asset_precision: u8,      // value range: [0:8]
    pub base_commission_precision: u8,  // value range: [0:8]
    pub quote_commission_precision: u8, // value range: [0:8]
    pub order_types: Vec<OrderType>,
    pub iceberg_allowed: bool,
    pub oco_allowed: bool,
    pub oto_allowed: bool,
    /// One-Pays-the-Other order lists are supported.
    pub opo_allowed: Option<bool>,
    pub quote_order_qty_market_allowed: bool,
    pub allow_trailing_stop: bool,
    pub cancel_replace_allowed: bool,
    pub amend_allowed: bool,
    /// Pegged orders (`pegPriceType`, ...) are supported.
    pub peg_instructions_allowed: Option<bool>,
    /// `MARKET` orders accept `quoteNotionalLimit`. Absent in responses
    /// from before Binance added the field.
    pub market_quote_notional_limit_allowed: Option<bool>,
    /// `LIMIT` orders accept `quoteNotionalLimit`. Absent in responses
    /// from before Binance added the field.
    pub limit_quote_notional_limit_allowed: Option<bool>,
    pub is_spot_trading_allowed: bool,
    pub is_margin_trading_allowed: bool,
    pub filters: Vec<Filter>,
    pub permissions: Vec<String>,
    pub permission_sets: Vec<Vec<String>>,
    pub default_self_trade_prevention_mode: STPMode,
    pub allowed_self_trade_prevention_modes: Vec<STPMode>,
}

crate::serde::internally_tagged! {
    tag = "filterType", remote = "Filter";
    /// Per-symbol trading filters from `/api/v3/exchangeInfo`.
    ///
    /// Reference: <https://developers.binance.com/docs/binance-spot-api-docs/filters>
    #[derive(Debug, PartialEq)]
    pub enum Filter {
        #[serde(rename = "PRICE_FILTER", rename_all = "camelCase")]
        PriceFilter {
            min_price: Decimal,
            max_price: Decimal,
            tick_size: Decimal,
        },
        #[serde(rename = "PERCENT_PRICE_BY_SIDE", rename_all = "camelCase")]
        PercentPriceBySide {
            bid_multiplier_up: Decimal,
            bid_multiplier_down: Decimal,
            ask_multiplier_up: Decimal,
            ask_multiplier_down: Decimal,
            avg_price_mins: u64,
        },
        #[serde(rename = "LOT_SIZE", rename_all = "camelCase")]
        LotSize {
            min_qty: Decimal,
            max_qty: Decimal,
            step_size: Decimal,
        },
        #[serde(rename = "MIN_NOTIONAL", rename_all = "camelCase")]
        MinNotional {
            min_notional: Decimal,
            apply_to_market: bool,
            avg_price_mins: u64,
        },
        #[serde(rename = "NOTIONAL", rename_all = "camelCase")]
        Notional {
            min_notional: Decimal,
            apply_min_to_market: bool,
            max_notional: Decimal,
            apply_max_to_market: bool,
            avg_price_mins: u64,
        },
        #[serde(rename = "ICEBERG_PARTS", rename_all = "camelCase")]
        IcebergParts { limit: u64 },
        #[serde(rename = "MARKET_LOT_SIZE", rename_all = "camelCase")]
        MarketLotSize {
            min_qty: Decimal,
            max_qty: Decimal,
            step_size: Decimal,
        },
        #[serde(rename = "MAX_NUM_ORDERS", rename_all = "camelCase")]
        MaxNumOrders { max_num_orders: u64 },
        #[serde(rename = "MAX_NUM_ALGO_ORDERS", rename_all = "camelCase")]
        MaxNumAlgoOrders { max_num_algo_orders: u64 },
        #[serde(rename = "MAX_NUM_ICEBERG_ORDERS", rename_all = "camelCase")]
        MaxNumIcebergOrders { max_num_iceberg_orders: u64 },
        #[serde(rename = "MAX_POSITION", rename_all = "camelCase")]
        MaxPosition { max_position: Decimal },
        #[serde(rename = "PERCENT_PRICE", rename_all = "camelCase")]
        PercentPrice {
            multiplier_up: Decimal,
            multiplier_down: Decimal,
            avg_price_mins: u64,
        },
        #[serde(rename = "MAX_NUM_ORDER_AMENDS", rename_all = "camelCase")]
        MaxNumOrderAmends { max_num_order_amends: u64 },
        #[serde(rename = "MAX_NUM_ORDER_LISTS", rename_all = "camelCase")]
        MaxNumOrderLists { max_num_order_lists: u64 },
        #[serde(rename = "MAX_ASSET", rename_all = "camelCase")]
        MaxAsset { asset: String, limit: Decimal },
        #[serde(rename = "TRAILING_DELTA", rename_all = "camelCase")]
        TrailingDelta {
            min_trailing_above_delta: u64,
            max_trailing_above_delta: u64,
            min_trailing_below_delta: u64,
            max_trailing_below_delta: u64,
        },
        /// Catch-all for filter types not yet modelled. Lets new Binance filter
        /// types deserialize without breaking existing callers.
        #[serde(other)]
        Unknown,
    }
}

/// Smart Order Routing (SOR).
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SOR {
    pub base_asset: String,
    pub symbols: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetOrderBookParams {
    symbol: String,
    /// Default: 100; Maximum: 7500.
    /// If limit > 7500, only 7500 entries will be returned.
    pub(super) limit: Option<u64>,
    /// Fail with `-1220` unless the symbol has this status
    /// (`TRADING`, `HALT` or `BREAK`).
    symbol_status: Option<SymbolStatus>,
}

impl GetOrderBookParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            limit: None,
            symbol_status: None,
        }
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OrderBook {
    pub last_update_id: i64,
    pub bids: Vec<OrderLevel>,
    pub asks: Vec<OrderLevel>,
}

#[derive(Debug, Deserialize, PartialEq, Clone)]
pub struct OrderLevel(Decimal, Decimal);

impl OrderLevel {
    pub fn price(&self) -> Decimal {
        self.0
    }
    pub fn qty(&self) -> Decimal {
        self.1
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetRecentTradesParams {
    symbol: String,
    /// Default: 500; Maximum: 1000.
    limit: Option<u64>,
}

impl GetRecentTradesParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            limit: None,
        }
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecentTrade {
    pub id: i64,
    pub price: Decimal,
    pub qty: Decimal,
    pub quote_qty: Decimal,
    pub time: Timestamp,
    pub is_buyer_maker: bool,
    pub is_best_match: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetOlderTradesParams {
    symbol: String,
    /// Default: 500; Maximum: 1000.
    limit: Option<u64>,
    /// TradeId to fetch from. Default gets most recent trades.
    from_id: Option<i64>,
}

impl GetOlderTradesParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            limit: None,
            from_id: None,
        }
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn from_id(mut self, from_id: i64) -> Self {
        self.from_id = Some(from_id);
        self
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetAggregateTradesParams {
    symbol: String,
    /// ID to get aggregate trades from INCLUSIVE.
    from_id: Option<i64>,
    /// Timestamp in ms to get aggregate trades from INCLUSIVE.
    start_time: Option<Timestamp>,
    /// Timestamp in ms to get aggregate trades until INCLUSIVE.
    end_time: Option<Timestamp>,
    /// Default: 500; Maximum: 1000.
    limit: Option<u64>,
}

impl GetAggregateTradesParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            from_id: None,
            start_time: None,
            end_time: None,
            limit: None,
        }
    }

    pub fn from_id(mut self, from_id: i64) -> Self {
        self.from_id = Some(from_id);
        self
    }

    pub fn start_time(mut self, start_time: Timestamp) -> Self {
        self.start_time = Some(start_time);
        self
    }

    pub fn end_time(mut self, end_time: Timestamp) -> Self {
        self.end_time = Some(end_time);
        self
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct AggregateTrade {
    /// Aggregate tradeId
    #[serde(rename = "a")]
    pub id: i64,
    /// Price
    #[serde(rename = "p")]
    pub price: Decimal,
    /// Quantity
    #[serde(rename = "q")]
    pub qty: Decimal,
    /// First tradeId
    #[serde(rename = "f")]
    pub first_trade_id: i64,
    /// Last tradeId
    #[serde(rename = "l")]
    pub last_trade_id: i64,
    /// Timestamp
    #[serde(rename = "T")]
    pub time: Timestamp,
    /// Was the buyer the maker?
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
    /// Was the trade the best price match?
    #[serde(rename = "M")]
    pub is_best_match: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetKlineListParams {
    symbol: String,
    interval: KlineInterval,
    start_time: Option<Timestamp>,
    end_time: Option<Timestamp>,
    time_zone: Option<String>,
    /// Default: 500; Maximum: 1000.
    limit: Option<u64>,
}

impl GetKlineListParams {
    pub fn new(symbol: impl Into<String>, interval: KlineInterval) -> Self {
        Self {
            symbol: symbol.into(),
            interval,
            start_time: None,
            end_time: None,
            time_zone: None,
            limit: None,
        }
    }

    pub fn start_time(mut self, start_time: Timestamp) -> Self {
        self.start_time = Some(start_time);
        self
    }

    pub fn end_time(mut self, end_time: Timestamp) -> Self {
        self.end_time = Some(end_time);
        self
    }

    pub fn time_zone(mut self, time_zone: impl Into<String>) -> Self {
        self.time_zone = Some(time_zone.into());
        self
    }

    pub fn limit(mut self, limit: u64) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Kline(
    Timestamp, // Kline open time
    Decimal,   // Open price
    Decimal,   // High price
    Decimal,   // Low price
    Decimal,   // Close price
    Decimal,   // Volume
    Timestamp, // Kline Close time
    Decimal,   // Quote asset volume
    u64,       // Number of trades
    Decimal,   // Taker buy base asset volume
    Decimal,   // Taker buy quote asset volume
    String,    // DEPRECATED: Unused field, ignore.
);

impl Kline {
    /// Kline open time
    pub fn time_open(&self) -> Timestamp {
        self.0
    }
    /// Open price
    pub fn open(&self) -> Decimal {
        self.1
    }
    /// High price
    pub fn high(&self) -> Decimal {
        self.2
    }
    /// Low price
    pub fn low(&self) -> Decimal {
        self.3
    }
    /// Close price
    pub fn close(&self) -> Decimal {
        self.4
    }
    /// Volume
    pub fn volume(&self) -> Decimal {
        self.5
    }
    /// Kline Close time
    pub fn time_close(&self) -> Timestamp {
        self.6
    }
    /// Quote asset volume
    pub fn quote_asset_volume(&self) -> Decimal {
        self.7
    }
    /// Number of trades
    pub fn trade_count(&self) -> u64 {
        self.8
    }
    /// Number of trades.
    #[deprecated(note = "it is the number of trades, not an id: use `trade_count`")]
    pub fn id(&self) -> u64 {
        self.8
    }
    /// Taker buy base asset volume
    pub fn taker_buy_base_asset_volume(&self) -> Decimal {
        self.9
    }
    /// Taker buy quote asset volume
    pub fn taker_buy_quote_asset_volume(&self) -> Decimal {
        self.10
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetCurrentAveragePriceParams {
    symbol: String,
}

impl GetCurrentAveragePriceParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CurrentAveragePrice {
    /// Average price interval (in minutes)
    pub mins: u64,
    /// Average price
    pub price: Decimal,
    /// Last trade time
    pub close_time: Timestamp,
}

/// Supported values: FULL or MINI.
/// If none provided, the default is FULL
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GetTickerPriceChangeStatisticsParams {
    Mini(SymbolOrSymbols),
    Full(SymbolOrSymbols),
}

impl GetTickerPriceChangeStatisticsParams {
    /// Number of symbols requested; `None` means all symbols.
    pub(crate) fn symbol_count(&self) -> Option<usize> {
        match self {
            Self::Mini(s) | Self::Full(s) => s.symbol_count(),
        }
    }
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct SymbolOrSymbols {
    /// Parameter symbol and symbols cannot be used in combination.
    /// If neither parameter is sent, tickers for all symbols will be returned in an array.
    symbol: Option<String>,
    /// Sent as a JSON array: `symbols=["BTCUSDT","BNBUSDT"]` (URL-encoded).
    #[serde(serialize_with = "serialize_option_as_json")]
    symbols: Option<Vec<String>>,
    /// Only symbols with this status: for one symbol a mismatch fails with
    /// `-1220`; with several (or all) symbols the others are left out.
    #[serde(rename = "symbolStatus")]
    symbol_status: Option<SymbolStatus>,
}

impl SymbolOrSymbols {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of symbols requested; `None` means all symbols.
    pub(crate) fn symbol_count(&self) -> Option<usize> {
        match (&self.symbol, &self.symbols) {
            (Some(_), _) => Some(1),
            (None, Some(symbols)) => Some(symbols.len()),
            (None, None) => None,
        }
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn symbols(mut self, symbols: Vec<String>) -> Self {
        self.symbols = Some(symbols);
        self
    }

    /// Only symbols with this status (`symbolStatus`).
    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

/// Response of `GET /api/v3/ticker/24hr`.
///
/// The `Full` variants are tried first: serde ignores unknown fields, so a
/// FULL response would otherwise also match the `Mini` shape and silently
/// lose the FULL-only fields.
#[derive(Debug, PartialEq)]
pub enum TickerPriceChangeStatistic {
    FullElement(TickerPriceChangeStatisticFull),
    FullList(Vec<TickerPriceChangeStatisticFull>),
    MiniElement(TickerPriceChangeStatisticMini),
    MiniList(Vec<TickerPriceChangeStatisticMini>),
}
crate::serde::untagged!(TickerPriceChangeStatistic {
    FullElement(TickerPriceChangeStatisticFull),
    FullList(Vec<TickerPriceChangeStatisticFull>),
    MiniElement(TickerPriceChangeStatisticMini),
    MiniList(Vec<TickerPriceChangeStatisticMini>),
});

/// Response of `GET /api/v3/ticker/tradingDay`. Its FULL shape lacks the
/// `prevClosePrice`, `lastQty` and bid/ask fields of the 24hr ticker; the
/// MINI shape is the same as the 24hr one. `Full` variants are tried first
/// for the same reason as in [`TickerPriceChangeStatistic`].
#[derive(Debug, PartialEq)]
pub enum TickerTradingDay {
    FullElement(TickerTradingDayFull),
    FullList(Vec<TickerTradingDayFull>),
    MiniElement(TickerPriceChangeStatisticMini),
    MiniList(Vec<TickerPriceChangeStatisticMini>),
}
crate::serde::untagged!(TickerTradingDay {
    FullElement(TickerTradingDayFull),
    FullList(Vec<TickerTradingDayFull>),
    MiniElement(TickerPriceChangeStatisticMini),
    MiniList(Vec<TickerPriceChangeStatisticMini>),
});

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TickerTradingDayFull {
    pub symbol: String,
    pub price_change: Decimal,
    pub price_change_percent: Decimal,
    pub weighted_avg_price: Decimal,
    pub open_price: Decimal,
    pub high_price: Decimal,
    pub low_price: Decimal,
    pub last_price: Decimal,
    pub volume: Decimal,
    pub quote_volume: Decimal,
    pub open_time: Timestamp,
    pub close_time: Timestamp,
    /// First trade id
    pub first_id: i64,
    /// Last trade id
    pub last_id: i64,
    /// Trade count
    pub count: u64,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TickerPriceChangeStatisticFull {
    pub symbol: String,
    pub price_change: Decimal,
    pub price_change_percent: Decimal,
    pub weighted_avg_price: Decimal,
    pub prev_close_price: Decimal,
    pub last_price: Decimal,
    pub last_qty: Decimal,
    pub bid_price: Decimal,
    pub bid_qty: Decimal,
    pub ask_price: Decimal,
    pub ask_qty: Decimal,
    pub open_price: Decimal,
    pub high_price: Decimal,
    pub low_price: Decimal,
    pub volume: Decimal,
    pub quote_volume: Decimal,
    pub open_time: Timestamp,
    pub close_time: Timestamp,
    /// First traded
    pub first_id: i64,
    /// Last traded
    pub last_id: i64,
    /// Trade count
    pub count: u64,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TickerPriceChangeStatisticMini {
    /// Symbol Name
    pub symbol: String,
    /// Opening price of the Interval
    pub open_price: Decimal,
    /// Highest price in the interval
    pub high_price: Decimal,
    /// Lowest  price in the interval
    pub low_price: Decimal,
    /// Closing price of the interval
    pub last_price: Decimal,
    /// Total trade volume (in base asset)
    pub volume: Decimal,
    /// Total trade volume (in quote asset)
    pub quote_volume: Decimal,
    /// Start of the ticker interval
    pub open_time: Timestamp,
    /// End of the ticker interval
    pub close_time: Timestamp,
    /// First tradeId considered
    pub first_id: i64,
    /// Last tradeId considered
    pub last_id: i64,
    /// Total trade count
    pub count: u64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewOrderRequest {
    symbol: String,
    side: OrderSide,
    #[serde(rename = "type")]
    order_type: OrderType,
    time_in_force: Option<TimeInForce>,
    quantity: Option<Decimal>,
    quote_order_qty: Option<Decimal>,
    price: Option<Decimal>,
    /// A unique id among open orders. Automatically generated if not sent.
    /// Orders with the same newClientOrderID can be accepted only when the previous one is filled, otherwise the order will be rejected.
    new_client_order_id: Option<String>,
    strategy_id: Option<i64>,
    /// The value cannot be less than 1000000.
    strategy_type: Option<i64>,
    /// Used with STOP_LOSS, STOP_LOSS_LIMIT, TAKE_PROFIT, and TAKE_PROFIT_LIMIT orders.
    stop_price: Option<Decimal>,
    /// See Trailing Stop order FAQ.
    trailing_delta: Option<i64>,
    /// Used with LIMIT, STOP_LOSS_LIMIT, and TAKE_PROFIT_LIMIT to create an iceberg order.
    iceberg_qty: Option<Decimal>,
    /// Set the response JSON. ACK, RESULT, or FULL; MARKET and LIMIT order types default to FULL, all other orders default to ACK.
    /// Mandatory - because there is a problem with deserialization of untagged enum Order
    new_order_resp_type: OrderResponseType,
    /// The allowed enums is dependent on what is configured on the symbol. The possible supported values are: STP Modes.
    self_trade_prevention_mode: Option<STPMode>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
    /// Pegged orders: `PRIMARY_PEG` or `MARKET_PEG`.
    peg_price_type: Option<PegPriceType>,
    /// Pegged orders: price level to peg to (max 100).
    peg_offset_value: Option<i64>,
    /// Pegged orders: only `PRICE_LEVEL` is supported.
    peg_offset_type: Option<PegOffsetType>,
    /// Only for test endpoint to place a new order.
    compute_commission_rates: Option<bool>,
    /// BUY only: the most quote asset the order may spend. Not with
    /// `quoteOrderQty` or `LIMIT_MAKER`; see `marketQuoteNotionalLimitAllowed`
    /// / `limitQuoteNotionalLimitAllowed` in `exchangeInfo`.
    quote_notional_limit: Option<Decimal>,
}

impl NewOrderRequest {
    pub fn new(
        symbol: impl Into<String>,
        side: OrderSide,
        order_type: OrderType,
        new_order_resp_type: OrderResponseType,
    ) -> Self {
        Self {
            symbol: symbol.into(),
            side,
            order_type,
            new_order_resp_type,
            time_in_force: None,
            quantity: None,
            quote_order_qty: None,
            price: None,
            new_client_order_id: None,
            strategy_id: None,
            strategy_type: None,
            stop_price: None,
            trailing_delta: None,
            iceberg_qty: None,
            self_trade_prevention_mode: None,
            recv_window: None,
            peg_price_type: None,
            peg_offset_value: None,
            peg_offset_type: None,
            compute_commission_rates: None,
            quote_notional_limit: None,
        }
    }

    /// BUY only: the most quote asset the order may spend
    /// (`quoteNotionalLimit`).
    pub fn quote_notional_limit(mut self, value: Decimal) -> Self {
        self.quote_notional_limit = Some(value);
        self
    }

    pub fn peg_price_type(mut self, value: PegPriceType) -> Self {
        self.peg_price_type = Some(value);
        self
    }

    pub fn peg_offset_value(mut self, value: i64) -> Self {
        self.peg_offset_value = Some(value);
        self
    }

    pub fn peg_offset_type(mut self, value: PegOffsetType) -> Self {
        self.peg_offset_type = Some(value);
        self
    }

    pub fn time_in_force(mut self, value: TimeInForce) -> Self {
        self.time_in_force = Some(value);
        self
    }

    pub fn quantity(mut self, value: Decimal) -> Self {
        self.quantity = Some(value);
        self
    }

    pub fn quote_order_qty(mut self, value: Decimal) -> Self {
        self.quote_order_qty = Some(value);
        self
    }

    pub fn price(mut self, value: Decimal) -> Self {
        self.price = Some(value);
        self
    }

    pub fn new_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.new_client_order_id = Some(value.into());
        self
    }

    pub fn strategy_id(mut self, value: i64) -> Self {
        self.strategy_id = Some(value);
        self
    }

    pub fn strategy_type(mut self, value: i64) -> Self {
        self.strategy_type = Some(value);
        self
    }

    pub fn stop_price(mut self, value: Decimal) -> Self {
        self.stop_price = Some(value);
        self
    }

    pub fn trailing_delta(mut self, value: i64) -> Self {
        self.trailing_delta = Some(value);
        self
    }

    pub fn iceberg_qty(mut self, value: Decimal) -> Self {
        self.iceberg_qty = Some(value);
        self
    }

    pub fn self_trade_prevention_mode(mut self, value: STPMode) -> Self {
        self.self_trade_prevention_mode = Some(value);
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }

    pub fn compute_commission_rates(mut self, value: bool) -> Self {
        self.compute_commission_rates = Some(value);
        self
    }

    pub(crate) fn computes_commission_rates(&self) -> bool {
        self.compute_commission_rates == Some(true)
    }

    pub fn is_valid(&self) -> bool {
        match self.order_type {
            OrderType::Limit => {
                self.time_in_force.is_some() && self.quantity.is_some() && self.price.is_some()
            }
            OrderType::Market => {
                // MARKET orders using the quantity field specifies the amount of the base asset the user wants to buy or sell at the market price.
                // E.g. MARKET order on BTCUSDT will specify how much BTC the user is buying or selling.

                // MARKET orders using quoteOrderQty specifies the amount the user wants to spend (when buying) or receive (when selling) the quote asset; the correct quantity will be determined based on the market liquidity and quoteOrderQty.
                // E.g. Using the symbol BTCUSDT:
                // BUY side, the order will buy as many BTC as quoteOrderQty USDT can.
                // SELL side, the order will sell as much BTC needed to receive quoteOrderQty USDT.
                self.quantity.is_some() || self.quote_order_qty.is_some()
            }
            OrderType::StopLoss => {
                // This will execute a MARKET order when the conditions are met. (e.g. stopPrice is met or trailingDelta is activated)
                self.quantity.is_some()
                    && (self.stop_price.is_some() || self.trailing_delta.is_some())
            }
            OrderType::StopLossLimit => {
                self.time_in_force.is_some()
                    && self.quantity.is_some()
                    && self.price.is_some()
                    && (self.stop_price.is_some() || self.trailing_delta.is_some())
            }
            OrderType::TakeProfit => {
                // This will execute a MARKET order when the conditions are met. (e.g. stopPrice is met or trailingDelta is activated)
                self.quantity.is_some()
                    && (self.stop_price.is_some() || self.trailing_delta.is_some())
            }
            OrderType::TakeProfitLimit => {
                self.time_in_force.is_some()
                    && self.quantity.is_some()
                    && self.price.is_some()
                    && (self.stop_price.is_some() || self.trailing_delta.is_some())
            }
            OrderType::LimitMaker => {
                // This is a LIMIT order that will be rejected if the order immediately matches and trades as a taker.
                // This is also known as a POST-ONLY order.
                self.quantity.is_some() && self.price.is_some()
            }
            // Can't be sent: `Unknown` only exists for responses.
            OrderType::Unknown => false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum NewOrderResponse {
    Full(NewOrderResponseFull),
    Result(NewOrderResponseResult),
    Ack(NewOrderResponseAck),
}
crate::serde::untagged!(NewOrderResponse {
    Full(NewOrderResponseFull),
    Result(NewOrderResponseResult),
    Ack(NewOrderResponseAck),
});

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewOrderResponseAck {
    pub symbol: String,
    pub order_id: i64,
    /// Unless it's part of an order list, value will be -1
    pub order_list_id: i64,
    pub client_order_id: String,
    pub transact_time: Timestamp,
    /// Quantity for the iceberg order
    /// Appears only if the parameter icebergQty was sent in the request.
    pub iceberg_qty: Option<Decimal>,
    /// When used in combination with symbol, can be used to query a prevented match.
    /// Appears only if the order expired due to STP.
    pub prevented_match_id: Option<i64>,
    /// Order quantity that expired due to STP
    /// Appears only if the order expired due to STP.
    pub prevented_quantity: Option<Decimal>,
    /// Price when the algorithmic order will be triggered
    /// Appears for STOP_LOSS. TAKE_PROFIT, STOP_LOSS_LIMIT and TAKE_PROFIT_LIMIT orders.
    pub stop_price: Option<Decimal>,
    /// Can be used to label an order that's part of an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_id: Option<i64>,
    /// Can be used to label an order that is using an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_type: Option<i64>,
    /// Delta price change required before order activation
    /// Appears for Trailing Stop Orders.
    pub trailing_delta: Option<i64>,
    /// Time when the trailing order is now active and tracking price changes
    /// Appears only for Trailing Stop Orders.
    pub trailing_time: Option<i64>,
    /// Field that determines whether order used SOR
    /// Appears when placing orders using SOR
    pub used_sor: Option<bool>,
    /// Field that determines whether the order is being filled by the SOR or by the order book the order was submitted to.
    /// Appears when placing orders using SOR
    pub working_floor: Option<WorkingFloor>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewOrderResponseResult {
    pub symbol: String,
    pub order_id: i64,
    /// Unless it's part of an order list, value will be -1
    pub order_list_id: i64,
    pub client_order_id: String,
    pub transact_time: Timestamp,
    pub price: Decimal,
    pub orig_qty: Decimal,
    pub executed_qty: Decimal,
    pub orig_quote_order_qty: Decimal,
    pub cummulative_quote_qty: Decimal,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    /// When the order started working on the book; `None` while it isn't
    /// yet (Binance sends `-1`, e.g. an untriggered stop or a pending
    /// order-list leg).
    #[serde(deserialize_with = "crate::serde::timestamp_or_unset")]
    pub working_time: Option<Timestamp>,
    pub self_trade_prevention_mode: STPMode,
    /// Quantity for the iceberg order
    /// Appears only if the parameter icebergQty was sent in the request.
    pub iceberg_qty: Option<Decimal>,
    /// When used in combination with symbol, can be used to query a prevented match.
    /// Appears only if the order expired due to STP.
    pub prevented_match_id: Option<i64>,
    /// Order quantity that expired due to STP
    /// Appears only if the order expired due to STP.
    pub prevented_quantity: Option<Decimal>,
    /// Price when the algorithmic order will be triggered
    /// Appears for STOP_LOSS. TAKE_PROFIT, STOP_LOSS_LIMIT and TAKE_PROFIT_LIMIT orders.
    pub stop_price: Option<Decimal>,
    /// Can be used to label an order that's part of an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_id: Option<i64>,
    /// Can be used to label an order that is using an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_type: Option<i64>,
    /// Delta price change required before order activation
    /// Appears for Trailing Stop Orders.
    pub trailing_delta: Option<i64>,
    /// Time when the trailing order is now active and tracking price changes
    /// Appears only for Trailing Stop Orders.
    pub trailing_time: Option<i64>,
    /// Field that determines whether order used SOR
    /// Appears when placing orders using SOR
    pub used_sor: Option<bool>,
    /// Field that determines whether the order is being filled by the SOR or by the order book the order was submitted to.
    /// Appears when placing orders using SOR
    pub working_floor: Option<WorkingFloor>,
    /// Only for expired orders.
    pub expiry_reason: Option<ExpiryReason>,
    /// Only for pegged orders.
    pub peg_price_type: Option<PegPriceType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_type: Option<PegOffsetType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_value: Option<i64>,
    /// Only for pegged orders, once determined.
    pub pegged_price: Option<Decimal>,
    /// Maximum quote-asset notional the order may consume. Appears only if
    /// the order was placed with `quoteNotionalLimit`.
    pub quote_notional_limit: Option<Decimal>,
    /// Appears if the account is in a trade group and there was a prevented
    /// match.
    pub trade_group_id: Option<i64>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewOrderResponseFull {
    pub symbol: String,
    pub order_id: i64,
    /// Unless it's part of an order list, value will be -1
    pub order_list_id: i64,
    pub client_order_id: String,
    pub transact_time: Timestamp,
    pub price: Decimal,
    pub orig_qty: Decimal,
    pub executed_qty: Decimal,
    pub orig_quote_order_qty: Decimal,
    pub cummulative_quote_qty: Decimal,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    /// When the order started working on the book; `None` while it isn't
    /// yet (Binance sends `-1`, e.g. an untriggered stop or a pending
    /// order-list leg).
    #[serde(deserialize_with = "crate::serde::timestamp_or_unset")]
    pub working_time: Option<Timestamp>,
    pub self_trade_prevention_mode: STPMode,
    pub fills: Vec<OrderFill>,
    /// Quantity for the iceberg order
    /// Appears only if the parameter icebergQty was sent in the request.
    pub iceberg_qty: Option<Decimal>,
    /// When used in combination with symbol, can be used to query a prevented match.
    /// Appears only if the order expired due to STP.
    pub prevented_match_id: Option<i64>,
    /// Order quantity that expired due to STP
    /// Appears only if the order expired due to STP.
    pub prevented_quantity: Option<Decimal>,
    /// Price when the algorithmic order will be triggered
    /// Appears for STOP_LOSS. TAKE_PROFIT, STOP_LOSS_LIMIT and TAKE_PROFIT_LIMIT orders.
    pub stop_price: Option<Decimal>,
    /// Can be used to label an order that's part of an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_id: Option<i64>,
    /// Can be used to label an order that is using an order strategy.
    /// Appears if the parameter was populated in the request.
    pub strategy_type: Option<i64>,
    /// Delta price change required before order activation
    /// Appears for Trailing Stop Orders.
    pub trailing_delta: Option<i64>,
    /// Time when the trailing order is now active and tracking price changes
    /// Appears only for Trailing Stop Orders.
    pub trailing_time: Option<i64>,
    /// Field that determines whether order used SOR
    /// Appears when placing orders using SOR
    pub used_sor: Option<bool>,
    /// Field that determines whether the order is being filled by the SOR or by the order book the order was submitted to.
    /// Appears when placing orders using SOR
    pub working_floor: Option<WorkingFloor>,
    /// Only for expired orders.
    pub expiry_reason: Option<ExpiryReason>,
    /// Only for pegged orders.
    pub peg_price_type: Option<PegPriceType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_type: Option<PegOffsetType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_value: Option<i64>,
    /// Only for pegged orders, once determined.
    pub pegged_price: Option<Decimal>,
    /// Maximum quote-asset notional the order may consume. Appears only if
    /// the order was placed with `quoteNotionalLimit`.
    pub quote_notional_limit: Option<Decimal>,
    /// Appears if the account is in a trade group and there was a prevented
    /// match.
    pub trade_group_id: Option<i64>,
    /// Matches prevented by self-trade prevention; appears only if there
    /// was one.
    pub prevented_matches: Option<Vec<PreventedMatch>>,
}

/// One entry of a FULL order response's `preventedMatches`.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreventedMatch {
    pub prevented_match_id: i64,
    pub maker_order_id: i64,
    pub price: Decimal,
    /// Appears if the STP mode is `EXPIRE_TAKER` or `EXPIRE_BOTH`.
    pub taker_prevented_quantity: Option<Decimal>,
    /// Appears if the STP mode is `EXPIRE_MAKER` or `EXPIRE_BOTH`.
    pub maker_prevented_quantity: Option<Decimal>,
    /// The STP mode the engine applied, when it differs from the order's
    /// own `selfTradePreventionMode`.
    pub effective_self_trade_prevention_mode: Option<STPMode>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrderFill {
    pub price: Decimal,
    pub qty: Decimal,
    pub commission: Decimal,
    pub commission_asset: String,
    pub trade_id: i64,
}

#[derive(Debug, PartialEq)]
pub enum TestCommissionRates {
    Full(TestCommissionRatesFull),
    Empty(TestCommissionRatesEmpty),
}
crate::serde::untagged!(TestCommissionRates {
    Full(TestCommissionRatesFull),
    Empty(TestCommissionRatesEmpty),
});

#[derive(Debug, Deserialize, PartialEq)]
pub struct TestCommissionRatesEmpty {}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TestCommissionRatesFull {
    /// Standard commission rates on trades from the order.
    pub standard_commission_for_order: CommissionForOrder,
    /// Special commission rates on trades from the order; absent for
    /// regular symbols.
    pub special_commission_for_order: Option<CommissionForOrder>,
    /// Tax commission rates for trades from the order.
    pub tax_commission_for_order: CommissionForOrder,
    /// Discount on standard commissions when paying in BNB.
    pub discount: Discount,
}
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommissionForOrder {
    pub maker: Decimal,
    pub taker: Decimal,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Discount {
    pub enabled_for_account: bool,
    pub enabled_for_symbol: bool,
    pub discount_asset: String,
    /// Multiplier on the standard commission when paying it in BNB
    /// (`0.75`: 75% of the standard commission is charged).
    pub discount: Decimal,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetAccountInformationParams {
    /// When set to true, emits only the non-zero balances of an account.
    /// Default value: false
    omit_zero_balances: Option<bool>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl GetAccountInformationParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn omit_zero_balances(mut self, value: bool) -> Self {
        self.omit_zero_balances = Some(value);
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountInformation {
    /// Commission in basis points (Binance sends a JSON number). Prefer
    /// `commission_rates`, which carries the same values as fractions.
    #[serde(deserialize_with = "crate::serde::decimal_from_number")]
    pub maker_commission: Decimal,
    #[serde(deserialize_with = "crate::serde::decimal_from_number")]
    pub taker_commission: Decimal,
    #[serde(deserialize_with = "crate::serde::decimal_from_number")]
    pub buyer_commission: Decimal,
    #[serde(deserialize_with = "crate::serde::decimal_from_number")]
    pub seller_commission: Decimal,
    pub commission_rates: CommissionRates,
    pub can_trade: bool,
    pub can_withdraw: bool,
    pub can_deposit: bool,
    pub brokered: bool,
    pub require_self_trade_prevention: bool,
    pub prevent_sor: bool,
    pub update_time: Timestamp,
    pub account_type: AccountType,
    pub balances: Vec<Balance>,
    pub permissions: Option<Vec<String>>,
    pub permission_sets: Option<Vec<Vec<String>>>,
    pub uid: i64,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CommissionRates {
    pub maker: Decimal,
    pub taker: Decimal,
    pub buyer: Decimal,
    pub seller: Decimal,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub asset: String,
    pub free: Decimal,
    pub locked: Decimal,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueryOrderParams {
    symbol: String,
    order_id: Option<i64>,
    orig_client_order_id: Option<String>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl QueryOrderParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            order_id: None,
            orig_client_order_id: None,
            recv_window: None,
        }
    }

    pub fn order_id(mut self, value: i64) -> Self {
        self.order_id = Some(value);
        self
    }

    pub fn orig_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.orig_client_order_id = Some(value.into());
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    pub symbol: String,
    pub order_id: i64,
    /// This field will always have a value of -1 if not an order list.
    pub order_list_id: i64,
    pub client_order_id: String,
    pub price: Decimal,
    pub orig_qty: Decimal,
    pub executed_qty: Decimal,
    pub cummulative_quote_qty: Decimal,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    /// Price when the algorithmic order will be triggered
    /// Appears for STOP_LOSS. TAKE_PROFIT, STOP_LOSS_LIMIT and TAKE_PROFIT_LIMIT orders.
    pub stop_price: Option<Decimal>,
    /// Quantity for the iceberg order
    /// Appears only if the parameter icebergQty was sent in the request.
    pub iceberg_qty: Option<Decimal>,
    pub time: Timestamp,
    pub update_time: Timestamp,
    pub is_working: bool,
    /// When the order started working on the book; `None` while it isn't
    /// yet (Binance sends `-1`, e.g. an untriggered stop or a pending
    /// order-list leg).
    #[serde(deserialize_with = "crate::serde::timestamp_or_unset")]
    pub working_time: Option<Timestamp>,
    pub orig_quote_order_qty: Decimal,
    pub self_trade_prevention_mode: STPMode,
    /// Only for expired orders.
    pub expiry_reason: Option<ExpiryReason>,
    /// Only for pegged orders.
    pub peg_price_type: Option<PegPriceType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_type: Option<PegOffsetType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_value: Option<i64>,
    /// Only for pegged orders, once determined.
    pub pegged_price: Option<Decimal>,
    /// Appears only if the order expired due to STP.
    pub prevented_match_id: Option<i64>,
    /// Appears only if the order expired due to STP.
    pub prevented_quantity: Option<Decimal>,
    /// Appears if the parameter was populated in the request.
    pub strategy_id: Option<i64>,
    /// Appears if the parameter was populated in the request.
    pub strategy_type: Option<i64>,
    /// Appears for trailing stop orders.
    pub trailing_delta: Option<i64>,
    /// Appears only for trailing stop orders (`-1` until active).
    pub trailing_time: Option<i64>,
    /// Appears for orders placed with SOR.
    pub used_sor: Option<bool>,
    /// Appears for orders placed with SOR.
    pub working_floor: Option<WorkingFloor>,
    /// Maximum quote-asset notional the order may consume. Appears only if
    /// the order was placed with `quoteNotionalLimit`.
    pub quote_notional_limit: Option<Decimal>,
}

/// Lower an open order's quantity, keeping its id and its place in the
/// queue (`PUT /api/v3/order/amend/keepPriority`): the only change Binance
/// allows on spot. `new_qty` must be above 0 and below the order's current
/// quantity. Name the order by [`order_id`](Self::order_id) or
/// [`orig_client_order_id`](Self::orig_client_order_id). The symbol must
/// allow it (`amendAllowed` in the exchange information).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AmendOrderParams {
    symbol: String,
    order_id: Option<i64>,
    orig_client_order_id: Option<String>,
    /// The order's client id after the amend; random if omitted (the
    /// current one may be reused).
    new_client_order_id: Option<String>,
    new_qty: Decimal,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl AmendOrderParams {
    pub fn new(symbol: impl Into<String>, new_qty: Decimal) -> Self {
        Self {
            symbol: symbol.into(),
            order_id: None,
            orig_client_order_id: None,
            new_client_order_id: None,
            new_qty,
            recv_window: None,
        }
    }

    pub fn order_id(mut self, value: i64) -> Self {
        self.order_id = Some(value);
        self
    }

    pub fn orig_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.orig_client_order_id = Some(value.into());
        self
    }

    pub fn new_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.new_client_order_id = Some(value.into());
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

/// Response from `PUT /api/v3/order/amend/keepPriority`.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AmendedOrderResponse {
    pub transact_time: Timestamp,
    pub execution_id: i64,
    pub amended_order: AmendedOrder,
}

/// The order as amended.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AmendedOrder {
    pub symbol: String,
    pub order_id: i64,
    /// This field will always have a value of -1 if not an order list.
    pub order_list_id: i64,
    pub orig_client_order_id: String,
    pub client_order_id: String,
    pub price: Decimal,
    /// The new quantity.
    pub qty: Decimal,
    pub executed_qty: Decimal,
    pub prevented_qty: Decimal,
    pub quote_order_qty: Decimal,
    pub cumulative_quote_qty: Decimal,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    pub working_time: Option<Timestamp>,
    pub self_trade_prevention_mode: STPMode,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CancelOrderParams {
    symbol: String,
    order_id: Option<i64>,
    orig_client_order_id: Option<String>,
    new_client_order_id: Option<String>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
    /// Cancel only if the order is in the given status.
    cancel_restrictions: Option<CancelRestrictions>,
}

impl CancelOrderParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            order_id: None,
            orig_client_order_id: None,
            new_client_order_id: None,
            recv_window: None,
            cancel_restrictions: None,
        }
    }

    pub fn cancel_restrictions(mut self, value: CancelRestrictions) -> Self {
        self.cancel_restrictions = Some(value);
        self
    }

    pub fn order_id(mut self, value: i64) -> Self {
        self.order_id = Some(value);
        self
    }

    pub fn orig_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.orig_client_order_id = Some(value.into());
        self
    }

    pub fn new_client_order_id(mut self, value: impl Into<String>) -> Self {
        self.new_client_order_id = Some(value.into());
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

/// Response of `DELETE /api/v3/order`. Shaped like [`Order`] but carries the
/// original client order id and the cancel's own `transactTime` instead of
/// the order's placement/update timestamps.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanceledOrder {
    pub symbol: String,
    pub orig_client_order_id: String,
    pub order_id: i64,
    /// This field will always have a value of -1 if not an order list.
    pub order_list_id: i64,
    pub client_order_id: String,
    pub transact_time: Timestamp,
    pub price: Decimal,
    pub orig_qty: Decimal,
    pub executed_qty: Decimal,
    /// Present in current responses; older ones may omit it.
    pub orig_quote_order_qty: Option<Decimal>,
    pub cummulative_quote_qty: Decimal,
    pub status: OrderStatus,
    pub time_in_force: TimeInForce,
    #[serde(rename = "type")]
    pub order_type: OrderType,
    pub side: OrderSide,
    pub stop_price: Option<Decimal>,
    pub trailing_delta: Option<i64>,
    pub iceberg_qty: Option<Decimal>,
    pub self_trade_prevention_mode: Option<STPMode>,
    /// Appears only if the order expired due to STP.
    pub prevented_match_id: Option<i64>,
    /// Appears only if the order expired due to STP.
    pub prevented_quantity: Option<Decimal>,
    /// Appears if the parameter was populated in the request.
    pub strategy_id: Option<i64>,
    /// Appears if the parameter was populated in the request.
    pub strategy_type: Option<i64>,
    /// Appears only for trailing stop orders (`-1` until active).
    pub trailing_time: Option<i64>,
    /// Appears for orders placed with SOR.
    pub used_sor: Option<bool>,
    /// Appears for orders placed with SOR.
    pub working_floor: Option<WorkingFloor>,
    /// Only for expired orders.
    pub expiry_reason: Option<ExpiryReason>,
    /// Only for pegged orders.
    pub peg_price_type: Option<PegPriceType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_type: Option<PegOffsetType>,
    /// Only for pegged orders, if requested.
    pub peg_offset_value: Option<i64>,
    /// Only for pegged orders, once determined.
    pub pegged_price: Option<Decimal>,
    /// Maximum quote-asset notional the order may consume. Appears only if
    /// the order was placed with `quoteNotionalLimit`.
    pub quote_notional_limit: Option<Decimal>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CancelOpenOrdersParams {
    symbol: String,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl CancelOpenOrdersParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            recv_window: None,
        }
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

/// Response element of `DELETE /api/v3/openOrders`. Unlike the single-order
/// cancel, bulk-cancelling can sweep up an OCO order list — Binance reports
/// that case as an order-list-shaped object instead of a plain order, with no
/// `orderId`/`price`/`status` at the top level.
#[derive(Debug, PartialEq)]
#[allow(clippy::large_enum_variant)]
pub enum CanceledOrderOrList {
    Order(CanceledOrder),
    OrderList(CanceledOrderList),
}
crate::serde::untagged!(CanceledOrderOrList {
    Order(CanceledOrder),
    OrderList(CanceledOrderList),
});

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanceledOrderList {
    pub order_list_id: i64,
    pub contingency_type: ContingencyType,
    pub list_status_type: OrderListStatus,
    pub list_order_status: OrderListOrderStatus,
    pub list_client_order_id: String,
    pub transaction_time: Timestamp,
    pub symbol: String,
    pub orders: Vec<OrderListOrderRef>,
    pub order_reports: Vec<CanceledOrder>,
}

/// Minimal per-leg reference inside a [`CanceledOrderList`]'s `orders` array
/// — the full per-leg detail lives in `order_reports` instead.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrderListOrderRef {
    pub symbol: String,
    pub order_id: i64,
    pub client_order_id: String,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetOpenOrdersParams {
    /// If omitted, open orders for all symbols are returned — much heavier;
    /// see `COST_OPEN_ORDERS_ALL` at the call site.
    pub(super) symbol: Option<String>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl GetOpenOrdersParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GetAllOrdersParams {
    symbol: String,
    pub(super) order_id: Option<i64>,
    start_time: Option<Timestamp>,
    end_time: Option<Timestamp>,
    /// Default: 500; Maximum: 1000.
    pub(super) limit: Option<u64>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl GetAllOrdersParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            order_id: None,
            start_time: None,
            end_time: None,
            limit: None,
            recv_window: None,
        }
    }

    pub fn order_id(mut self, value: i64) -> Self {
        self.order_id = Some(value);
        self
    }

    pub fn start_time(mut self, value: Timestamp) -> Self {
        self.start_time = Some(value);
        self
    }

    pub fn end_time(mut self, value: Timestamp) -> Self {
        self.end_time = Some(value);
        self
    }

    pub fn limit(mut self, value: u64) -> Self {
        self.limit = Some(value);
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

#[derive(Debug, Serialize, PartialEq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GetAccountTradeListParams {
    symbol: String,
    order_id: Option<i64>,
    start_time: Option<Timestamp>,
    end_time: Option<Timestamp>,
    /// TradeId to fetch from. Default gets most recent trades.
    pub(super) from_id: Option<i64>,
    /// Default: 500; Maximum: 1000.
    pub(super) limit: Option<u64>,
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl GetAccountTradeListParams {
    pub(crate) fn has_order_id(&self) -> bool {
        self.order_id.is_some()
    }

    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            order_id: None,
            start_time: None,
            end_time: None,
            from_id: None,
            limit: None,
            recv_window: None,
        }
    }

    pub fn order_id(mut self, value: i64) -> Self {
        self.order_id = Some(value);
        self
    }

    pub fn start_time(mut self, value: Timestamp) -> Self {
        self.start_time = Some(value);
        self
    }

    pub fn end_time(mut self, value: Timestamp) -> Self {
        self.end_time = Some(value);
        self
    }

    pub fn from_id(mut self, value: i64) -> Self {
        self.from_id = Some(value);
        self
    }

    pub fn limit(mut self, value: u64) -> Self {
        self.limit = Some(value);
        self
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountTrade {
    pub symbol: String,
    pub id: i64,
    pub order_id: i64,
    /// This field will always have a value of -1 if not an order list.
    pub order_list_id: i64,
    pub price: Decimal,
    pub qty: Decimal,
    pub quote_qty: Decimal,
    pub commission: Decimal,
    pub commission_asset: String,
    pub time: Timestamp,
    pub is_buyer: bool,
    pub is_maker: bool,
    pub is_best_match: bool,
}

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct GetSymbolPriceTickerParams {
    /// Parameter symbol and symbols cannot be used in combination.
    /// If neither parameter is sent, prices for all symbols will be returned in an array.
    pub(super) symbol: Option<String>,
    #[serde(serialize_with = "serialize_option_as_json")]
    symbols: Option<Vec<String>>,
    /// Only symbols with this status: for one symbol a mismatch fails with
    /// `-1220`; with several (or all) symbols the others are left out.
    #[serde(rename = "symbolStatus")]
    symbol_status: Option<SymbolStatus>,
}

impl GetSymbolPriceTickerParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn symbols(mut self, symbols: Vec<String>) -> Self {
        self.symbols = Some(symbols);
        self
    }

    /// Only symbols with this status (`symbolStatus`).
    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SymbolPriceTicker {
    pub symbol: String,
    pub price: Decimal,
}

#[derive(Debug, PartialEq)]
pub enum SymbolPriceTickers {
    One(SymbolPriceTicker),
    Many(Vec<SymbolPriceTicker>),
}
crate::serde::untagged!(SymbolPriceTickers {
    One(SymbolPriceTicker),
    Many(Vec<SymbolPriceTicker>),
});

#[derive(Debug, Default, Serialize, PartialEq)]
pub struct GetSymbolOrderBookTickerParams {
    /// Parameter symbol and symbols cannot be used in combination.
    /// If neither parameter is sent, book tickers for all symbols will be returned in an array.
    pub(super) symbol: Option<String>,
    #[serde(serialize_with = "serialize_option_as_json")]
    symbols: Option<Vec<String>>,
    /// Only symbols with this status: for one symbol a mismatch fails with
    /// `-1220`; with several (or all) symbols the others are left out.
    #[serde(rename = "symbolStatus")]
    symbol_status: Option<SymbolStatus>,
}

impl GetSymbolOrderBookTickerParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn symbols(mut self, symbols: Vec<String>) -> Self {
        self.symbols = Some(symbols);
        self
    }

    /// Only symbols with this status (`symbolStatus`).
    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SymbolOrderBookTicker {
    pub symbol: String,
    pub bid_price: Decimal,
    pub bid_qty: Decimal,
    pub ask_price: Decimal,
    pub ask_qty: Decimal,
}

#[derive(Debug, PartialEq)]
pub enum SymbolOrderBookTickers {
    One(SymbolOrderBookTicker),
    Many(Vec<SymbolOrderBookTicker>),
}
crate::serde::untagged!(SymbolOrderBookTickers {
    One(SymbolOrderBookTicker),
    Many(Vec<SymbolOrderBookTicker>),
});

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetAccountCommissionParams {
    symbol: String,
}

impl GetAccountCommissionParams {
    pub fn new(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountCommission {
    pub symbol: String,
    pub standard_commission: CommissionRates,
    /// Additional commission for special symbols; absent for regular ones.
    pub special_commission: Option<CommissionRates>,
    pub tax_commission: CommissionRates,
    pub discount: Discount,
}

/// Supported values: FULL or MINI. If none provided, the default is FULL.
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GetTickerTradingDayParams {
    Mini(TickerTradingDaySymbols),
    Full(TickerTradingDaySymbols),
}

impl GetTickerTradingDayParams {
    /// Number of symbols requested (`symbol` or `symbols` is mandatory).
    pub(crate) fn symbol_count(&self) -> usize {
        let s = match self {
            Self::Mini(s) | Self::Full(s) => s,
        };
        match (&s.symbol, &s.symbols) {
            (None, Some(symbols)) => symbols.len(),
            _ => 1,
        }
    }
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TickerTradingDaySymbols {
    /// Parameter symbol and symbols cannot be used in combination.
    symbol: Option<String>,
    #[serde(serialize_with = "serialize_option_as_json")]
    symbols: Option<Vec<String>>,
    /// Default: 0 (UTC). Same format as `GetKlineListParams::time_zone`.
    time_zone: Option<String>,
    /// Only symbols with this status: for one symbol a mismatch fails with
    /// `-1220`; with several (or all) symbols the others are left out.
    #[serde(rename = "symbolStatus")]
    symbol_status: Option<SymbolStatus>,
}

impl TickerTradingDaySymbols {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn symbol(mut self, symbol: impl Into<String>) -> Self {
        self.symbol = Some(symbol.into());
        self
    }

    pub fn symbols(mut self, symbols: Vec<String>) -> Self {
        self.symbols = Some(symbols);
        self
    }

    pub fn time_zone(mut self, time_zone: impl Into<String>) -> Self {
        self.time_zone = Some(time_zone.into());
        self
    }

    /// Only symbols with this status (`symbolStatus`).
    pub fn symbol_status(mut self, value: SymbolStatus) -> Self {
        self.symbol_status = Some(value);
        self
    }
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GetOrderRateLimitParams {
    /// The value cannot be greater than 60000
    recv_window: Option<Decimal>,
}

impl GetOrderRateLimitParams {
    pub fn new() -> Self {
        Self::default()
    }

    /// Milliseconds, at most 60000; up to three decimals (microseconds),
    /// e.g. `dec!(6000.346)`.
    pub fn recv_window(mut self, value: impl Into<Decimal>) -> Self {
        self.recv_window = Some(value.into().round_dp(3));
        self
    }
}

/// Element of `GET /api/v3/rateLimit/order` — same shape as [`RateLimit`]
/// plus the caller's current `count` against that window.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OrderRateLimit {
    pub rate_limit_type: RateLimiter,
    pub interval: RateLimitInterval,
    pub interval_num: u64,
    pub limit: u64,
    pub count: u64,
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use crate::serde::deserialize_json;

    use super::*;

    #[test]
    fn recv_window_takes_integers_and_microseconds() {
        use crate::serde::serialize_query;
        let whole = GetOrderRateLimitParams::new().recv_window(5000u64);
        assert_eq!(serialize_query(&whole).unwrap(), "recvWindow=5000");
        let micros = GetOrderRateLimitParams::new().recv_window(dec!(6000.3466));
        assert_eq!(serialize_query(&micros).unwrap(), "recvWindow=6000.347");
    }

    #[test]
    fn ticker_symbol_status_is_sent() {
        use crate::serde::serialize_query;
        let params = GetSymbolPriceTickerParams::new().symbol_status(SymbolStatus::Trading);
        assert_eq!(serialize_query(&params).unwrap(), "symbolStatus=TRADING");
    }

    #[test]
    fn deserialize_response_server_time() {
        let json = r#"{
            "serverTime": 1499827319559
        }"#;
        let expected = ServerTime {
            server_time: 1499827319559,
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_exchange_info() {
        let json = r#"{
            "timezone": "UTC",
            "serverTime": 1565246363776,
            "rateLimits": [],
            "exchangeFilters": [],
            "symbols": [
                {
                    "symbol": "ETHBTC",
                    "status": "TRADING",
                    "baseAsset": "ETH",
                    "baseAssetPrecision": 8,
                    "quoteAsset": "BTC",
                    "quotePrecision": 8,
                    "quoteAssetPrecision": 8,
                    "baseCommissionPrecision": 8,
                    "quoteCommissionPrecision": 8,
                    "orderTypes": [
                        "LIMIT",
                        "LIMIT_MAKER",
                        "MARKET",
                        "STOP_LOSS",
                        "STOP_LOSS_LIMIT",
                        "TAKE_PROFIT",
                        "TAKE_PROFIT_LIMIT"
                    ],
                    "icebergAllowed": true,
                    "ocoAllowed": true,
                    "otoAllowed": true,
                    "quoteOrderQtyMarketAllowed": true,
                    "allowTrailingStop": false,
                    "cancelReplaceAllowed":false,
                    "amendAllowed":false,
                    "isSpotTradingAllowed": true,
                    "isMarginTradingAllowed": true,
                    "filters": [],
                    "permissions": [],
                    "permissionSets": [
                        [
                            "SPOT",
                            "MARGIN"
                        ]
                    ],
                    "defaultSelfTradePreventionMode": "NONE",
                    "allowedSelfTradePreventionModes": [
                        "NONE"
                    ]
                }
            ],
            "sors": [
                {
                    "baseAsset": "BTC",
                    "symbols": [
                        "BTCUSDT",
                        "BTCUSDC"
                    ]
                }
            ]
        }"#;
        let expected = ExchangeInfo {
            timezone: String::from("UTC"),
            server_time: 1565246363776,
            rate_limits: vec![],
            exchange_filters: vec![],
            symbols: vec![SymbolInfo {
                quote_precision: Some(8),
                opo_allowed: None,
                peg_instructions_allowed: None,
                market_quote_notional_limit_allowed: None,
                limit_quote_notional_limit_allowed: None,
                symbol: String::from("ETHBTC"),
                status: SymbolStatus::Trading,
                base_asset: String::from("ETH"),
                base_asset_precision: 8,
                quote_asset: String::from("BTC"),
                quote_asset_precision: 8,
                base_commission_precision: 8,
                quote_commission_precision: 8,
                order_types: vec![
                    OrderType::Limit,
                    OrderType::LimitMaker,
                    OrderType::Market,
                    OrderType::StopLoss,
                    OrderType::StopLossLimit,
                    OrderType::TakeProfit,
                    OrderType::TakeProfitLimit,
                ],
                iceberg_allowed: true,
                oco_allowed: true,
                oto_allowed: true,
                quote_order_qty_market_allowed: true,
                allow_trailing_stop: false,
                cancel_replace_allowed: false,
                amend_allowed: false,
                is_spot_trading_allowed: true,
                is_margin_trading_allowed: true,
                filters: vec![],
                permissions: vec![],
                permission_sets: vec![vec![String::from("SPOT"), String::from("MARGIN")]],
                default_self_trade_prevention_mode: STPMode::None,
                allowed_self_trade_prevention_modes: vec![STPMode::None],
            }],
            sors: Some(vec![SOR {
                base_asset: String::from("BTC"),
                symbols: vec![String::from("BTCUSDT"), String::from("BTCUSDC")],
            }]),
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_order_book() {
        let json = r#"{
            "lastUpdateId": 1027024,
            "bids": [
                [
                "4.00000000",
                "431.00000000"
                ]
            ],
            "asks": [
                [
                "4.00000200",
                "12.00000000"
                ]
            ]
        }"#;
        let expected = OrderBook {
            last_update_id: 1027024,
            bids: vec![OrderLevel(dec!(4.00000000), dec!(431.00000000))],
            asks: vec![OrderLevel(dec!(4.00000200), dec!(12.00000000))],
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_order_ack() {
        let json = r#"{
            "symbol": "BTCUSDT",
            "orderId": 28,
            "orderListId": -1,
            "clientOrderId": "6gCrw2kRUAF9CvJDGP16IP",
            "transactTime": 1507725176595
        }"#;
        let response = NewOrderResponseAck {
            symbol: String::from("BTCUSDT"),
            order_id: 28,
            order_list_id: -1,
            client_order_id: String::from("6gCrw2kRUAF9CvJDGP16IP"),
            transact_time: 1507725176595,
            iceberg_qty: None,
            prevented_match_id: None,
            prevented_quantity: None,
            stop_price: None,
            strategy_id: None,
            strategy_type: None,
            trailing_delta: None,
            trailing_time: None,
            used_sor: None,
            working_floor: None,
        };
        let expected = NewOrderResponse::Ack(response);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_order_result() {
        let json = r#"{
            "symbol": "BTCUSDT",
            "orderId": 28,
            "orderListId": -1,
            "clientOrderId": "6gCrw2kRUAF9CvJDGP16IP",
            "transactTime": 1507725176595,
            "price": "0.00000000",
            "origQty": "10.00000000",
            "executedQty": "10.00000000",
            "origQuoteOrderQty": "0.000000",
            "cummulativeQuoteQty": "10.00000000",
            "status": "FILLED",
            "timeInForce": "GTC",
            "type": "MARKET",
            "side": "SELL",
            "workingTime": 1507725176595,
            "selfTradePreventionMode": "NONE"
        }"#;
        let response = NewOrderResponseResult {
            quote_notional_limit: None,
            trade_group_id: None,
            expiry_reason: None,
            peg_price_type: None,
            peg_offset_type: None,
            peg_offset_value: None,
            pegged_price: None,
            symbol: String::from("BTCUSDT"),
            order_id: 28,
            order_list_id: -1,
            client_order_id: String::from("6gCrw2kRUAF9CvJDGP16IP"),
            transact_time: 1507725176595,
            price: dec!(0.00000000),
            orig_qty: dec!(10.00000000),
            executed_qty: dec!(10.00000000),
            orig_quote_order_qty: dec!(0.00000000),
            cummulative_quote_qty: dec!(10.00000000),
            status: OrderStatus::Filled,
            time_in_force: TimeInForce::GTC,
            order_type: OrderType::Market,
            side: OrderSide::SELL,
            working_time: Some(1507725176595),
            self_trade_prevention_mode: STPMode::None,
            iceberg_qty: None,
            prevented_match_id: None,
            prevented_quantity: None,
            stop_price: None,
            strategy_id: None,
            strategy_type: None,
            trailing_delta: None,
            trailing_time: None,
            used_sor: None,
            working_floor: None,
        };
        let expected = NewOrderResponse::Result(response);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_order_full() {
        let json = r#"{
            "symbol": "BTCUSDT",
            "orderId": 28,
            "orderListId": -1,
            "clientOrderId": "6gCrw2kRUAF9CvJDGP16IP",
            "transactTime": 1507725176595,
            "price": "0.00000000",
            "origQty": "10.00000000",
            "executedQty": "10.00000000",
            "origQuoteOrderQty": "0.000000",
            "cummulativeQuoteQty": "10.00000000",
            "status": "FILLED",
            "timeInForce": "GTC",
            "type": "MARKET",
            "side": "SELL",
            "workingTime": 1507725176595,
            "selfTradePreventionMode": "NONE",
            "fills": [
                {
                    "price": "4000.00000000",
                    "qty": "1.00000000",
                    "commission": "4.00000000",
                    "commissionAsset": "USDT",
                    "tradeId": 56
                },
                {
                    "price": "3999.00000000",
                    "qty": "5.00000000",
                    "commission": "19.99500000",
                    "commissionAsset": "USDT",
                    "tradeId": 57
                },
                {
                    "price": "3998.00000000",
                    "qty": "2.00000000",
                    "commission": "7.99600000",
                    "commissionAsset": "USDT",
                    "tradeId": 58
                },
                {
                    "price": "3997.00000000",
                    "qty": "1.00000000",
                    "commission": "3.99700000",
                    "commissionAsset": "USDT",
                    "tradeId": 59
                },
                {
                    "price": "3995.00000000",
                    "qty": "1.00000000",
                    "commission": "3.99500000",
                    "commissionAsset": "USDT",
                    "tradeId": 60
                }
            ]
        }"#;
        let response = NewOrderResponseFull {
            prevented_matches: None,
            quote_notional_limit: None,
            trade_group_id: None,
            expiry_reason: None,
            peg_price_type: None,
            peg_offset_type: None,
            peg_offset_value: None,
            pegged_price: None,
            symbol: String::from("BTCUSDT"),
            order_id: 28,
            order_list_id: -1,
            client_order_id: String::from("6gCrw2kRUAF9CvJDGP16IP"),
            transact_time: 1507725176595,
            price: dec!(0.00000000),
            orig_qty: dec!(10.00000000),
            executed_qty: dec!(10.00000000),
            orig_quote_order_qty: dec!(0.00000000),
            cummulative_quote_qty: dec!(10.00000000),
            status: OrderStatus::Filled,
            time_in_force: TimeInForce::GTC,
            order_type: OrderType::Market,
            side: OrderSide::SELL,
            working_time: Some(1507725176595),
            self_trade_prevention_mode: STPMode::None,
            fills: vec![
                OrderFill {
                    price: dec!(4000.00000000),
                    qty: dec!(1.00000000),
                    commission: dec!(4.00000000),
                    commission_asset: String::from("USDT"),
                    trade_id: 56,
                },
                OrderFill {
                    price: dec!(3999.00000000),
                    qty: dec!(5.00000000),
                    commission: dec!(19.99500000),
                    commission_asset: String::from("USDT"),
                    trade_id: 57,
                },
                OrderFill {
                    price: dec!(3998.00000000),
                    qty: dec!(2.00000000),
                    commission: dec!(7.99600000),
                    commission_asset: String::from("USDT"),
                    trade_id: 58,
                },
                OrderFill {
                    price: dec!(3997.00000000),
                    qty: dec!(1.00000000),
                    commission: dec!(3.99700000),
                    commission_asset: String::from("USDT"),
                    trade_id: 59,
                },
                OrderFill {
                    price: dec!(3995.00000000),
                    qty: dec!(1.00000000),
                    commission: dec!(3.99500000),
                    commission_asset: String::from("USDT"),
                    trade_id: 60,
                },
            ],
            iceberg_qty: None,
            prevented_match_id: None,
            prevented_quantity: None,
            stop_price: None,
            strategy_id: None,
            strategy_type: None,
            trailing_delta: None,
            trailing_time: None,
            used_sor: None,
            working_floor: None,
        };
        let expected = NewOrderResponse::Full(response);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_test_order_commission_rates_empty() {
        let json = r#"{}"#;
        let expected = TestCommissionRates::Empty(TestCommissionRatesEmpty {});

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_test_order_commission_rates_full() {
        let json = r#"{
            "standardCommissionForOrder": {
                "maker": "0.00000112",
                "taker": "0.00000114"
            },
            "taxCommissionForOrder": {
                "maker": "0.00000112",
                "taker": "0.00000114"
            },
            "discount": {
                "enabledForAccount": true,
                "enabledForSymbol": true,
                "discountAsset": "BNB",
                "discount": "0.25000000"
            }
        }"#;
        let rates = TestCommissionRatesFull {
            standard_commission_for_order: CommissionForOrder {
                maker: dec!(0.00000112),
                taker: dec!(0.00000114),
            },
            special_commission_for_order: None,
            tax_commission_for_order: CommissionForOrder {
                maker: dec!(0.00000112),
                taker: dec!(0.00000114),
            },
            discount: Discount {
                enabled_for_account: true,
                enabled_for_symbol: true,
                discount_asset: String::from("BNB"),
                discount: dec!(0.25000000),
            },
        };
        let expected = TestCommissionRates::Full(rates);

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_account_information() {
        let json = r#"{
            "makerCommission": 15,
            "takerCommission": 15,
            "buyerCommission": 0,
            "sellerCommission": 0,
            "commissionRates": {
                "maker": "0.00150000",
                "taker": "0.00150000",
                "buyer": "0.00000000",
                "seller": "0.00000000"
            },
            "canTrade": true,
            "canWithdraw": true,
            "canDeposit": true,
            "brokered": false,
            "requireSelfTradePrevention": false,
            "preventSor": false,
            "updateTime": 123456789,
            "accountType": "SPOT",
            "balances": [
                {
                "asset": "BTC",
                "free": "4723846.89208129",
                "locked": "0.00000000"
                },
                {
                "asset": "LTC",
                "free": "4763368.68006011",
                "locked": "0.00000000"
                }
            ],
            "permissions": [
                "SPOT"
            ],
            "uid": 354937868
        }"#;
        let expected = AccountInformation {
            maker_commission: dec!(15),
            taker_commission: dec!(15),
            buyer_commission: dec!(0),
            seller_commission: dec!(0),
            commission_rates: CommissionRates {
                maker: dec!(0.00150000),
                taker: dec!(0.00150000),
                buyer: dec!(0.00000000),
                seller: dec!(0.00000000),
            },
            can_trade: true,
            can_withdraw: true,
            can_deposit: true,
            brokered: false,
            require_self_trade_prevention: false,
            prevent_sor: false,
            update_time: 123456789,
            account_type: AccountType::Spot,
            balances: vec![
                Balance {
                    asset: String::from("BTC"),
                    free: dec!(4723846.89208129),
                    locked: dec!(0.00000000),
                },
                Balance {
                    asset: String::from("LTC"),
                    free: dec!(4763368.68006011),
                    locked: dec!(0.00000000),
                },
            ],
            permissions: Some(vec![String::from("SPOT")]),
            permission_sets: None,
            uid: 354937868,
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_query_order() {
        let json = r#"{
            "symbol": "LTCBTC",
            "orderId": 1,
            "orderListId": -1,
            "clientOrderId": "myOrder1",
            "price": "0.1",
            "origQty": "1.0",
            "executedQty": "0.0",
            "cummulativeQuoteQty": "0.0",
            "status": "NEW",
            "timeInForce": "GTC",
            "type": "LIMIT",
            "side": "BUY",
            "stopPrice": "0.0",
            "icebergQty": "0.0",
            "time": 1499827319559,
            "updateTime": 1499827319559,
            "isWorking": true,
            "workingTime":1499827319559,
            "origQuoteOrderQty": "0.000000",
            "selfTradePreventionMode": "NONE"
        }"#;
        let expected = Order {
            prevented_match_id: None,
            prevented_quantity: None,
            strategy_id: None,
            strategy_type: None,
            trailing_delta: None,
            trailing_time: None,
            used_sor: None,
            working_floor: None,
            quote_notional_limit: None,
            expiry_reason: None,
            peg_price_type: None,
            peg_offset_type: None,
            peg_offset_value: None,
            pegged_price: None,
            symbol: String::from("LTCBTC"),
            order_id: 1,
            order_list_id: -1,
            client_order_id: String::from("myOrder1"),
            price: dec!(0.1),
            orig_qty: dec!(1.0),
            executed_qty: dec!(0.0),
            cummulative_quote_qty: dec!(0.0),
            status: OrderStatus::New,
            time_in_force: TimeInForce::GTC,
            order_type: OrderType::Limit,
            side: OrderSide::BUY,
            stop_price: Some(dec!(0.0)),
            iceberg_qty: Some(dec!(0.0)),
            time: 1499827319559,
            update_time: 1499827319559,
            is_working: true,
            working_time: Some(1499827319559),
            orig_quote_order_qty: dec!(0.000000),
            self_trade_prevention_mode: STPMode::None,
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_cancel_open_orders_mixed_array() {
        // DELETE /api/v3/openOrders can sweep up both plain orders and OCO
        // order lists in the same response array.
        let json = r#"[
            {
                "symbol": "BTCUSDT",
                "origClientOrderId": "E6APeyTJvkMvLMYMqu1KQ4",
                "orderId": 11,
                "orderListId": -1,
                "clientOrderId": "pXLV6Hz6mprAcVYpVMTGgx",
                "transactTime": 1684804350068,
                "price": "0.089853",
                "origQty": "0.178622",
                "executedQty": "0.000000",
                "cummulativeQuoteQty": "0.000000",
                "status": "CANCELED",
                "timeInForce": "GTC",
                "type": "LIMIT",
                "side": "BUY"
            },
            {
                "orderListId": 1929,
                "contingencyType": "OCO",
                "listStatusType": "ALL_DONE",
                "listOrderStatus": "ALL_DONE",
                "listClientOrderId": "2inzWQdDvZLHbbAmAozX2N",
                "transactionTime": 1585230948299,
                "symbol": "BTCUSDT",
                "orders": [
                    {"symbol": "BTCUSDT", "orderId": 20, "clientOrderId": "CwOOIPHSmYywx6jZX77TdL"},
                    {"symbol": "BTCUSDT", "orderId": 21, "clientOrderId": "461cPg51vQjV3zIMOXNz39"}
                ],
                "orderReports": [
                    {
                        "symbol": "BTCUSDT",
                        "origClientOrderId": "CwOOIPHSmYywx6jZX77TdL",
                        "orderId": 20,
                        "orderListId": 1929,
                        "clientOrderId": "pXLV6Hz6mprAcVYpVMTGgx",
                        "transactTime": 1585230948299,
                        "price": "0.668611",
                        "origQty": "0.690354",
                        "executedQty": "0.000000",
                        "cummulativeQuoteQty": "0.000000",
                        "status": "CANCELED",
                        "timeInForce": "GTC",
                        "type": "STOP_LOSS_LIMIT",
                        "side": "SELL",
                        "stopPrice": "0.378131"
                    },
                    {
                        "symbol": "BTCUSDT",
                        "origClientOrderId": "461cPg51vQjV3zIMOXNz39",
                        "orderId": 21,
                        "orderListId": 1929,
                        "clientOrderId": "pXLV6Hz6mprAcVYpVMTGgx",
                        "transactTime": 1585230948299,
                        "price": "0.008791",
                        "origQty": "0.690354",
                        "executedQty": "0.000000",
                        "cummulativeQuoteQty": "0.000000",
                        "status": "CANCELED",
                        "timeInForce": "GTC",
                        "type": "LIMIT_MAKER",
                        "side": "SELL"
                    }
                ]
            }
        ]"#;

        let current: Vec<CanceledOrderOrList> = deserialize_json(json).unwrap();

        assert!(matches!(current[0], CanceledOrderOrList::Order(_)));
        assert!(matches!(current[1], CanceledOrderOrList::OrderList(_)));
        let CanceledOrderOrList::OrderList(list) = &current[1] else {
            panic!("expected an order list");
        };
        assert_eq!(list.order_list_id, 1929);
        assert_eq!(list.contingency_type, ContingencyType::OCO);
        assert_eq!(list.list_status_type, OrderListStatus::AllDone);
        assert_eq!(list.list_order_status, OrderListOrderStatus::AllDone);
        assert_eq!(list.orders.len(), 2);
        assert_eq!(list.order_reports.len(), 2);
        assert_eq!(list.order_reports[0].order_type, OrderType::StopLossLimit);
    }

    #[test]
    fn amend_order_params_name_the_order_and_its_new_quantity() {
        let params = AmendOrderParams::new("BTCUSDT", dec!(5)).order_id(33);
        assert_eq!(
            crate::serde::serialize_query(&params).unwrap(),
            "symbol=BTCUSDT&orderId=33&newQty=5"
        );
        let by_client_id = AmendOrderParams::new("BTCUSDT", dec!(0.5))
            .orig_client_order_id("mine")
            .new_client_order_id("mine");
        assert_eq!(
            crate::serde::serialize_query(&by_client_id).unwrap(),
            "symbol=BTCUSDT&origClientOrderId=mine&newClientOrderId=mine&newQty=0.5"
        );
    }

    #[test]
    fn deserialize_response_canceled_order() {
        let json = r#"{
            "symbol": "LTCBTC",
            "origClientOrderId": "myOrder1",
            "orderId": 4,
            "orderListId": -1,
            "clientOrderId": "cancelMyOrder1",
            "transactTime": 1684804350068,
            "price": "2.00000000",
            "origQty": "1.00000000",
            "executedQty": "0.00000000",
            "cummulativeQuoteQty": "0.00000000",
            "status": "CANCELED",
            "timeInForce": "GTC",
            "type": "LIMIT",
            "side": "BUY",
            "selfTradePreventionMode": "NONE"
        }"#;
        let expected = CanceledOrder {
            prevented_match_id: None,
            prevented_quantity: None,
            strategy_id: None,
            strategy_type: None,
            trailing_time: None,
            used_sor: None,
            working_floor: None,
            expiry_reason: None,
            peg_price_type: None,
            peg_offset_type: None,
            peg_offset_value: None,
            pegged_price: None,
            quote_notional_limit: None,
            orig_quote_order_qty: None,
            symbol: String::from("LTCBTC"),
            orig_client_order_id: String::from("myOrder1"),
            order_id: 4,
            order_list_id: -1,
            client_order_id: String::from("cancelMyOrder1"),
            transact_time: 1684804350068,
            price: dec!(2.00000000),
            orig_qty: dec!(1.00000000),
            executed_qty: dec!(0.00000000),
            cummulative_quote_qty: dec!(0.00000000),
            status: OrderStatus::Canceled,
            time_in_force: TimeInForce::GTC,
            order_type: OrderType::Limit,
            side: OrderSide::BUY,
            stop_price: None,
            trailing_delta: None,
            iceberg_qty: None,
            self_trade_prevention_mode: Some(STPMode::None),
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_account_trade() {
        let json = r#"[
            {
                "symbol": "BNBBTC",
                "id": 28457,
                "orderId": 100234,
                "orderListId": -1,
                "price": "4.00000100",
                "qty": "12.00000000",
                "quoteQty": "48.000012",
                "commission": "10.10000000",
                "commissionAsset": "BNB",
                "time": 1499865549590,
                "isBuyer": true,
                "isMaker": false,
                "isBestMatch": true
            }
        ]"#;
        let expected = vec![AccountTrade {
            symbol: String::from("BNBBTC"),
            id: 28457,
            order_id: 100234,
            order_list_id: -1,
            price: dec!(4.00000100),
            qty: dec!(12.00000000),
            quote_qty: dec!(48.000012),
            commission: dec!(10.10000000),
            commission_asset: String::from("BNB"),
            time: 1499865549590,
            is_buyer: true,
            is_maker: false,
            is_best_match: true,
        }];

        let current: Vec<AccountTrade> = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_symbol_price_ticker_one_and_many() {
        let json = r#"{"symbol":"LTCBTC","price":"4.00000200"}"#;
        let expected = SymbolPriceTickers::One(SymbolPriceTicker {
            symbol: String::from("LTCBTC"),
            price: dec!(4.00000200),
        });
        let current = deserialize_json(json).unwrap();
        assert_eq!(expected, current);

        let json = r#"[{"symbol":"LTCBTC","price":"4.00000200"},{"symbol":"ETHBTC","price":"0.07946600"}]"#;
        let expected = SymbolPriceTickers::Many(vec![
            SymbolPriceTicker {
                symbol: String::from("LTCBTC"),
                price: dec!(4.00000200),
            },
            SymbolPriceTicker {
                symbol: String::from("ETHBTC"),
                price: dec!(0.07946600),
            },
        ]);
        let current = deserialize_json(json).unwrap();
        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_symbol_order_book_ticker() {
        let json = r#"{
            "symbol": "LTCBTC",
            "bidPrice": "4.00000000",
            "bidQty": "431.00000000",
            "askPrice": "4.00000200",
            "askQty": "9.00000000"
        }"#;
        let expected = SymbolOrderBookTickers::One(SymbolOrderBookTicker {
            symbol: String::from("LTCBTC"),
            bid_price: dec!(4.00000000),
            bid_qty: dec!(431.00000000),
            ask_price: dec!(4.00000200),
            ask_qty: dec!(9.00000000),
        });

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_account_commission() {
        let json = r#"{
            "symbol": "BTCUSDT",
            "standardCommission": {
                "maker": "0.00000010",
                "taker": "0.00000020",
                "buyer": "0.00000000",
                "seller": "0.00000000"
            },
            "taxCommission": {
                "maker": "0.00000000",
                "taker": "0.00000000",
                "buyer": "0.00000000",
                "seller": "0.00000000"
            },
            "discount": {
                "enabledForAccount": true,
                "enabledForSymbol": true,
                "discountAsset": "BNB",
                "discount": "0.25000000"
            }
        }"#;
        let expected = AccountCommission {
            special_commission: None,
            symbol: String::from("BTCUSDT"),
            standard_commission: CommissionRates {
                maker: dec!(0.00000010),
                taker: dec!(0.00000020),
                buyer: dec!(0.00000000),
                seller: dec!(0.00000000),
            },
            tax_commission: CommissionRates {
                maker: dec!(0.00000000),
                taker: dec!(0.00000000),
                buyer: dec!(0.00000000),
                seller: dec!(0.00000000),
            },
            discount: Discount {
                enabled_for_account: true,
                enabled_for_symbol: true,
                discount_asset: String::from("BNB"),
                discount: dec!(0.25000000),
            },
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn deserialize_response_order_rate_limit() {
        let json = r#"[
            {
                "rateLimitType": "ORDERS",
                "interval": "SECOND",
                "intervalNum": 10,
                "limit": 50,
                "count": 0
            },
            {
                "rateLimitType": "ORDERS",
                "interval": "DAY",
                "intervalNum": 1,
                "limit": 160000,
                "count": 0
            }
        ]"#;
        let expected = vec![
            OrderRateLimit {
                rate_limit_type: RateLimiter::Orders,
                interval: RateLimitInterval::Second,
                interval_num: 10,
                limit: 50,
                count: 0,
            },
            OrderRateLimit {
                rate_limit_type: RateLimiter::Orders,
                interval: RateLimitInterval::Day,
                interval_num: 1,
                limit: 160000,
                count: 0,
            },
        ];

        let current: Vec<OrderRateLimit> = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }
}
