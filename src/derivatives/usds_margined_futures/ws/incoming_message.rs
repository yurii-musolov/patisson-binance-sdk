// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{
    Timestamp,
    derivatives::usds_margined_futures::{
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
        // USDⓈ-M Futures market data streams do not currently emit a
        // serverShutdown event the way the spot endpoint does — connections
        // are dropped at the protocol level. We surface None so that the
        // shared driver in `crate::ws` falls back to its standard heartbeat /
        // close handling.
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
    /// Traded in the window, in the base asset.
    #[serde(rename = "v")]
    pub volume: Decimal,
    /// Traded in the window, in the quote asset.
    #[serde(rename = "q")]
    pub quote_volume: Decimal,
}

/// The Aggregate Trade stream pushes trade information aggregated for a single taker order.
#[derive(PartialEq, Deserialize, Debug)]
pub struct AggTradeMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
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
    /// Quantity without the trades involving RPI (Retail Price Improvement)
    /// orders.
    #[serde(rename = "nq", default)]
    pub normal_quantity: Option<Decimal>,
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
    #[serde(rename = "v")]
    pub base_asset_volume: Decimal,
    #[serde(rename = "n")]
    pub trade_number: i64,
    #[serde(rename = "x")]
    pub is_closed: bool,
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

/// Mark price and funding rate update.
#[derive(PartialEq, Deserialize, Debug)]
pub struct MarkPriceUpdateMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "p")]
    pub mark_price: Decimal,
    #[serde(rename = "i")]
    pub index_price: Decimal,
    #[serde(rename = "P")]
    pub estimated_settle_price: Decimal,
    #[serde(rename = "r")]
    pub funding_rate: Decimal,
    #[serde(rename = "T")]
    pub next_funding_time: Timestamp,
    /// Moving average of the mark price.
    #[serde(rename = "ap", default)]
    pub mark_price_moving_average: Option<Decimal>,
    /// Symbol type, added after the CM migration: `1` = USD-M, `2` = COIN-M.
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

/// Liquidation order broadcast.
#[derive(PartialEq, Deserialize, Debug)]
pub struct ForceOrderMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "o")]
    pub order: ForceOrderEntry,
    /// Pair (all-market stream).
    #[serde(rename = "ps", default)]
    pub pair: Option<String>,
    /// Symbol type (all-market stream).
    #[serde(rename = "st", default)]
    pub symbol_type: Option<u8>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ForceOrderEntry {
    #[serde(rename = "s")]
    pub symbol: String,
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

/// Partial book depth update.
#[derive(PartialEq, Deserialize, Debug)]
pub struct DepthUpdateMsg {
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    #[serde(rename = "T")]
    pub transaction_time: Timestamp,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "U")]
    pub first_update_id: i64,
    #[serde(rename = "u")]
    pub final_update_id: i64,
    /// Final update id in the previous stream event (i.e. `u` of the prior
    /// event). Used to verify the diff-stream chain has no gaps.
    #[serde(rename = "pu")]
    pub previous_final_update_id: i64,
    /// Bids (price + qty pairs).
    #[serde(rename = "b")]
    pub bids: Vec<OrderLevel>,
    /// Asks (price + qty pairs).
    #[serde(rename = "a")]
    pub asks: Vec<OrderLevel>,
    /// Pair symbol, added after the CM migration.
    #[serde(rename = "ps", default)]
    pub pair: Option<String>,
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
    fn a_mini_ticker_is_read() {
        let json = r#"{"e":"24hrMiniTicker","E":1672515782136,"s":"BTCUSDT","c":"0.0025","o":"0.0010","h":"0.0026","l":"0.0009","v":"10000","q":"18"}"#;
        match crate::serde::deserialize_json::<IncomingMessage>(json).unwrap() {
            IncomingMessage::Stream(StreamMessage::MiniTicker(msg)) => {
                assert_eq!(msg.close_price, "0.0025".parse().unwrap());
                assert_eq!(msg.quote_volume, "18".parse().unwrap());
            }
            other => panic!("not a mini ticker: {other:?}"),
        }
    }
}
