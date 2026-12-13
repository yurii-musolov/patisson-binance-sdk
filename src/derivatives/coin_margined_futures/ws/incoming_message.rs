// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{
    Timestamp,
    derivatives::coin_margined_futures::{
        KlineInterval, OrderSide, OrderStatus, OrderType, TimeInForce,
        http::OrderLevel,
        ws::{MessageID, StreamName},
    },
    ws::ReceivedMessage,
};

#[derive(PartialEq, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum IncomingMessage {
    CombinedStream(CombinedStreamMessage<StreamMessage>),
    Stream(StreamMessage),
    Response(ResponseMessage),
}
crate::serde::untagged!(IncomingMessage {
    CombinedStream(CombinedStreamMessage<StreamMessage>) if "stream",
    Stream(StreamMessage) if "e",
    Response(ResponseMessage),
});

impl ReceivedMessage for IncomingMessage {
    fn server_shutdown_event_time(&self) -> Option<u64> {
        // COIN-M Futures market data streams do not emit an app-level
        // serverShutdown event the way spot does — we rely on the shared
        // driver's heartbeat / close handling.
        None
    }
}

/// Reply to a request (`SUBSCRIBE`, `LIST_SUBSCRIPTIONS`, ...).
///
/// The `id` key is required (it may be `null`): it keeps stream events out,
/// so an event this SDK doesn't model is a parse error rather than an empty
/// `Response`. Other fields Binance adds are ignored.
#[derive(PartialEq, Deserialize, Debug)]
pub struct ResponseMessage {
    #[serde(deserialize_with = "crate::serde::present")]
    pub id: Option<MessageID>,
    pub result: Option<serde_json::Value>,
    pub status: Option<i64>,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct CombinedStreamMessage<T> {
    pub stream: StreamName,
    pub data: T,
}

crate::serde::internally_tagged! {
    tag = "e", remote = "StreamMessage";
    #[derive(PartialEq, Debug)]
    pub enum StreamMessage {
        #[serde(rename = "aggTrade")]
        AggTrade(AggTradeMsg),
        #[serde(rename = "kline")]
        Kline(KlineMsg),
        /// Binance renamed the event to `IndexUpdate` (2026-06); the old name is
        /// still accepted.
        #[serde(rename = "IndexUpdate", alias = "indexPriceUpdate")]
        IndexPriceUpdate(IndexPriceUpdateMsg),
        #[serde(rename = "markPriceUpdate")]
        MarkPriceUpdate(MarkPriceUpdateMsg),
        #[serde(rename = "forceOrder")]
        ForceOrder(ForceOrderMsg),
        #[serde(rename = "depthUpdate")]
        DepthUpdate(DepthUpdateMsg),
        #[serde(rename = "bookTicker")]
        BookTicker(BookTickerMsg),
        #[serde(rename = "24hrMiniTicker")]
        MiniTicker(MiniTickerMsg),
    }
}

/// A symbol's statistics over the last 24 hours (a rolling window, not the
/// UTC day).
#[derive(PartialEq, Deserialize, Debug)]
pub struct MiniTickerMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    /// The symbol's pair (e.g. BTCUSD).
    #[serde(rename = "ps")]
    pub pair: String,
    /// The price 24 hours ago.
    #[serde(rename = "o")]
    pub open_price: Decimal,
    /// The last price.
    #[serde(rename = "c")]
    pub close_price: Decimal,
    #[serde(rename = "h")]
    pub high_price: Decimal,
    #[serde(rename = "l")]
    pub low_price: Decimal,
    /// Traded in the window, in contracts.
    #[serde(rename = "v")]
    pub volume: Decimal,
    /// Traded in the window, in the base asset.
    #[serde(rename = "q")]
    pub base_volume: Decimal,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct AggTradeMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol (e.g. BTCUSD_PERP)
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "a")]
    pub trade_id: i64,
    #[serde(rename = "p")]
    pub price: Decimal,
    #[serde(rename = "q")]
    pub qty: Decimal,
    #[serde(rename = "f")]
    pub first_trade_id: i64,
    #[serde(rename = "l")]
    pub last_trade_id: i64,
    #[serde(rename = "T")]
    pub trade_time: Timestamp,
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
    /// Symbol type, added after the CM migration: `1` = USD-M, `2` = COIN-M.
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct KlineMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "k")]
    pub kline: Kline,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct Kline {
    #[serde(rename = "t")]
    pub start_time: Timestamp,
    #[serde(rename = "T")]
    pub close_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "i")]
    pub interval: KlineInterval,
    #[serde(rename = "f")]
    pub first_trade_id: i64,
    #[serde(rename = "L")]
    pub last_trade_id: i64,
    #[serde(rename = "o")]
    pub open_price: Decimal,
    #[serde(rename = "c")]
    pub close_price: Decimal,
    #[serde(rename = "h")]
    pub high_price: Decimal,
    #[serde(rename = "l")]
    pub low_price: Decimal,
    /// Base asset volume — for COIN-M this is in contracts.
    #[serde(rename = "v")]
    pub base_asset_volume: Decimal,
    #[serde(rename = "n")]
    pub trade_number: i64,
    #[serde(rename = "x")]
    pub is_closed: bool,
    /// Quote asset volume.
    #[serde(rename = "q")]
    pub quote_asset_volume: Decimal,
    #[serde(rename = "V")]
    pub taker_buy_base_asset_volume: Decimal,
    #[serde(rename = "Q")]
    pub taker_buy_quote_asset_volume: Decimal,
    /// Documented as "Ignore".
    #[serde(rename = "B", default)]
    pub ignore: Option<String>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct IndexPriceUpdateMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Pair (e.g. BTCUSD).
    /// `s` since 2026-06 (was `i`).
    #[serde(rename = "s", alias = "i")]
    pub pair: String,
    #[serde(rename = "p")]
    pub index_price: Decimal,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct MarkPriceUpdateMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "p")]
    pub mark_price: Decimal,
    /// Estimated settle price (only useful in the last hour before settlement).
    #[serde(rename = "P")]
    pub estimated_settle_price: Decimal,
    /// Funding rate: only for perpetual contracts; delivery contracts send
    /// `""`, read as `None`.
    #[serde(
        rename = "r",
        default,
        deserialize_with = "crate::serde::decimal_opt_lenient"
    )]
    pub funding_rate: Option<Decimal>,
    /// Next funding time — only meaningful for perpetual contracts.
    #[serde(rename = "T")]
    pub next_funding_time: Option<Timestamp>,
    /// Index price.
    #[serde(rename = "i", default)]
    pub index_price: Option<Decimal>,
    /// Moving average of the mark price.
    #[serde(rename = "ap", default)]
    pub mark_price_moving_average: Option<Decimal>,
    /// Symbol type, added after the CM migration: `1` = USD-M, `2` = COIN-M.
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ForceOrderMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "o")]
    pub order: ForceOrderEntry,
    /// Symbol type: after the CM migration `!forceOrder@arr` carries USD-M
    /// and COIN-M liquidations, told apart by this field.
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ForceOrderEntry {
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "ps", default)]
    pub pair: Option<String>,
    #[serde(rename = "S")]
    pub side: OrderSide,
    #[serde(rename = "o", default)]
    pub order_type: Option<OrderType>,
    #[serde(rename = "f", default)]
    pub time_in_force: Option<TimeInForce>,
    #[serde(rename = "p")]
    pub price: Decimal,
    #[serde(rename = "q")]
    pub orig_qty: Decimal,
    #[serde(rename = "ap")]
    pub avg_price: Decimal,
    #[serde(rename = "X", default)]
    pub status: Option<OrderStatus>,
    #[serde(rename = "l", default)]
    pub last_filled_qty: Option<Decimal>,
    #[serde(rename = "z")]
    pub executed_qty: Decimal,
    #[serde(rename = "T")]
    pub trade_time: Timestamp,
}

#[derive(PartialEq, Deserialize, Debug, Clone)]
pub struct DepthUpdateMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "T")]
    pub transaction_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    /// Pair (e.g. BTCUSD).
    #[serde(rename = "ps")]
    pub pair: String,
    #[serde(rename = "U")]
    pub first_update_id: i64,
    #[serde(rename = "u")]
    pub final_update_id: i64,
    /// Final update id in the previous stream event (i.e. `u` of the prior
    /// event). Used to verify the diff-stream chain has no gaps.
    #[serde(rename = "pu")]
    pub previous_final_update_id: i64,
    #[serde(rename = "b")]
    pub bids: Vec<OrderLevel>,
    #[serde(rename = "a")]
    pub asks: Vec<OrderLevel>,
    /// Symbol type, added after the CM migration: `1` = USD-M, `2` = COIN-M.
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

/// Best bid and ask of a symbol (`<symbol>@bookTicker`).
#[derive(PartialEq, Deserialize, Debug)]
pub struct BookTickerMsg {
    /// Order book update id
    #[serde(rename = "u")]
    pub update_id: u64,
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Transaction time
    #[serde(rename = "T")]
    pub transaction_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// Pair (sent since the CM migration)
    #[serde(rename = "ps", default)]
    pub pair: Option<String>,
    /// Best bid price
    #[serde(rename = "b")]
    pub bid_price: Decimal,
    /// Best bid quantity
    #[serde(rename = "B")]
    pub bid_qty: Decimal,
    /// Best ask price
    #[serde(rename = "a")]
    pub ask_price: Decimal,
    /// Best ask quantity
    #[serde(rename = "A")]
    pub ask_qty: Decimal,
    /// Symbol type, 1 = USD-M, 2 = COIN-M (sent since the CM migration)
    #[serde(rename = "st", default)]
    pub symbol_type: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_price_update_accepts_the_current_and_the_old_format() {
        // Live payload from wss://dstream.binance.com/ws/btcusd@indexPrice (2026-10-04).
        let current = r#"{"E":1791139959000,"s":"BTCUSD","p":"85331.64268507","e":"IndexUpdate"}"#;
        let old = r#"{"e":"indexPriceUpdate","E":1791139959000,"i":"BTCUSD","p":"85331.64268507"}"#;
        for json in [current, old] {
            match crate::serde::deserialize_json::<IncomingMessage>(json).unwrap() {
                IncomingMessage::Stream(StreamMessage::IndexPriceUpdate(msg)) => {
                    assert_eq!(msg.pair, "BTCUSD");
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    }
    #[test]
    fn replies_parse_as_responses_even_with_new_fields() {
        for json in [
            r#"{"result":null,"id":1}"#,
            r#"{"result":null,"id":1,"newField":true}"#,
        ] {
            let msg = crate::serde::deserialize_json::<IncomingMessage>(json).unwrap();
            assert!(matches!(msg, IncomingMessage::Response(_)), "{json}");
        }
    }

    #[test]
    fn unmodelled_event_is_a_parse_error_not_an_empty_response() {
        let json = r#"{"e":"somethingNew","E":1,"s":"BTCUSDT"}"#;
        assert!(crate::serde::deserialize_json::<IncomingMessage>(json).is_err());
    }

    #[test]
    fn delivery_contract_mark_price_has_no_funding_rate() {
        // Specification example for a quarterly contract: `"r": ""`.
        let json = r#"{"e":"markPriceUpdate","E":1596095725000,"s":"BTCUSD_201225","p":"10934.62615417","P":"10962.17178236","r":"","T":0}"#;
        match crate::serde::deserialize_json::<IncomingMessage>(json).unwrap() {
            IncomingMessage::Stream(StreamMessage::MarkPriceUpdate(msg)) => {
                assert_eq!(msg.funding_rate, None)
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn a_mini_ticker_is_read() {
        let json = r#"{"e":"24hrMiniTicker","E":1523454000000,"s":"BTCUSD_PERP","ps":"BTCUSD","c":"9561.7","o":"9561.3","h":"9700","l":"9400","v":"197","q":"2.05"}"#;
        match crate::serde::deserialize_json::<IncomingMessage>(json).unwrap() {
            IncomingMessage::Stream(StreamMessage::MiniTicker(msg)) => {
                assert_eq!(msg.pair, "BTCUSD");
                assert_eq!(msg.close_price, "9561.7".parse().unwrap());
                assert_eq!(msg.base_volume, "2.05".parse().unwrap());
            }
            other => panic!("not a mini ticker: {other:?}"),
        }
    }
}
