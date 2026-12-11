// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use rust_decimal::Decimal;
use serde::Deserialize;

use crate::{
    Timestamp,
    spot::{
        KlineInterval,
        http::OrderLevel,
        ws::{MessageID, StreamName},
    },
    ws::ReceivedMessage,
};

#[derive(PartialEq, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum IncomingMessage {
    CombinedStream(CombinedStreamMessage<StreamMessage>),
    /// Partial book depth (`<symbol>@depth<levels>`) on a combined stream;
    /// its payload has no `e` field, so it can't be a [`StreamMessage`].
    CombinedPartialBookDepth(CombinedStreamMessage<PartialBookDepthMsg>),
    Stream(StreamMessage),
    /// Partial book depth (`<symbol>@depth<levels>`) on a raw stream.
    PartialBookDepth(PartialBookDepthMsg),
    /// Best bid and ask (`<symbol>@bookTicker`) on a combined stream; like
    /// partial book depth, its payload has no `e` field.
    CombinedBookTicker(CombinedStreamMessage<BookTickerMsg>),
    /// Best bid and ask (`<symbol>@bookTicker`) on a raw stream.
    BookTicker(BookTickerMsg),
    Error(ErrorMessage),
    Response(ResponseMessage), // last.
}
crate::serde::untagged!(IncomingMessage {
    CombinedStream(CombinedStreamMessage<StreamMessage>) if "stream",
    CombinedPartialBookDepth(CombinedStreamMessage<PartialBookDepthMsg>) if "stream",
    CombinedBookTicker(CombinedStreamMessage<BookTickerMsg>) if "stream",
    Stream(StreamMessage) if "e",
    PartialBookDepth(PartialBookDepthMsg) if "lastUpdateId",
    BookTicker(BookTickerMsg) if "u",
    Error(ErrorMessage) if "error",
    Response(ResponseMessage),
});

impl ReceivedMessage for IncomingMessage {
    fn server_shutdown_event_time(&self) -> Option<u64> {
        match self {
            IncomingMessage::Stream(StreamMessage::ServerShutdown(ServerShutdownMsg {
                event_time,
                ..
            })) => Some(*event_time),
            IncomingMessage::CombinedStream(CombinedStreamMessage {
                data: StreamMessage::ServerShutdown(ServerShutdownMsg { event_time, .. }),
                ..
            }) => Some(*event_time),
            _ => None,
        }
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
    pub status: Option<i64>,
    pub result: Option<serde_json::Value>,
    #[serde(rename = "rateLimits")]
    pub rate_limits: Option<Vec<serde_json::Value>>,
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
        #[serde(rename = "trade")]
        Trade(TradeMsg),
        #[serde(rename = "kline")]
        Kline(KlineMsg),
        #[serde(rename = "24hrMiniTicker")]
        MiniTicker24(MiniTicker24Msg),
        #[serde(rename = "depthUpdate")]
        DepthUpdate(DepthUpdateMsg),
        #[serde(rename = "serverShutdown")]
        ServerShutdown(ServerShutdownMsg),
    }
}

/// The Aggregate Trade Streams push trade information that is aggregated for a single taker order.
#[derive(PartialEq, Deserialize, Debug)]
pub struct AggTradeMsg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// Aggregate trade ID
    #[serde(rename = "a")]
    pub trade_id: i64,
    /// Price
    #[serde(rename = "p")]
    pub price: Decimal,
    /// Quantity
    #[serde(rename = "q")]
    pub qty: Decimal,
    /// First trade ID
    #[serde(rename = "f")]
    pub first_trade_id: i64,
    /// Last trade ID
    #[serde(rename = "l")]
    pub last_trade_id: i64,
    /// Trade time
    #[serde(rename = "T")]
    pub trade_time: Timestamp,
    /// Is the buyer the market maker?
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
    /// Documented as "Ignore".
    #[serde(rename = "M", default)]
    pub ignore: bool,
}

/// The Trade Streams push raw trade information; each trade has a unique buyer and seller.
#[derive(PartialEq, Deserialize, Debug)]
pub struct TradeMsg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// Trade ID
    #[serde(rename = "t")]
    pub trade_id: i64,
    /// Price
    #[serde(rename = "p")]
    pub price: Decimal,
    /// Quantity
    #[serde(rename = "q")]
    pub qty: Decimal,
    /// Trade time
    #[serde(rename = "T")]
    pub trade_time: Timestamp,
    /// Is the buyer the market maker?
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
    /// Documented as "Ignore".
    #[serde(rename = "M", default)]
    pub ignore: bool,
}

/// The Kline/Candlestick Stream push updates to the current klines/candlestick every second in UTC+0 timezone
#[derive(PartialEq, Deserialize, Debug)]
pub struct KlineMsg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "k")]
    pub kline: Kline,
}
#[derive(PartialEq, Deserialize, Debug)]
pub struct Kline {
    /// Kline start time
    #[serde(rename = "t")]
    pub start_time: Timestamp,
    /// Kline close time
    #[serde(rename = "T")]
    pub close_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// Interval
    #[serde(rename = "i")]
    pub interval: KlineInterval,
    /// First trade ID
    #[serde(rename = "f")]
    pub first_trade_id: i64,
    /// Last trade ID
    #[serde(rename = "L")]
    pub last_trade_id: i64,
    /// Open price
    #[serde(rename = "o")]
    pub open_price: Decimal,
    /// Close price
    #[serde(rename = "c")]
    pub close_price: Decimal,
    /// High price
    #[serde(rename = "h")]
    pub high_price: Decimal,
    /// Low price
    #[serde(rename = "l")]
    pub low_price: Decimal,
    /// Base asset volume
    #[serde(rename = "v")]
    pub base_asset_volume: Decimal,
    /// Number of trades
    #[serde(rename = "n")]
    pub trade_number: i64,
    /// Is this kline closed?
    #[serde(rename = "x")]
    pub is_closed: bool,
    /// Quote asset volume
    #[serde(rename = "q")]
    pub quote_asset_volume: Decimal,
    /// Taker buy base asset volume
    #[serde(rename = "V")]
    pub taker_buy_base_asset_volume: Decimal,
    /// Taker buy quote asset volume
    #[serde(rename = "Q")]
    pub taker_buy_quote_asset_volume: Decimal,
    /// Documented as "Ignore".
    #[serde(rename = "B", default)]
    pub ignore: Option<String>,
}

/// 24hr rolling window mini-ticker statistics. These are NOT the statistics of the UTC day, but a 24hr rolling window for the previous 24hrs.
#[derive(PartialEq, Deserialize, Debug)]
pub struct MiniTicker24Msg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// Open price
    #[serde(rename = "o")]
    pub open_price: Decimal,
    /// Close price
    #[serde(rename = "c")]
    pub close_price: Decimal,
    /// High price
    #[serde(rename = "h")]
    pub high_price: Decimal,
    /// Low price
    #[serde(rename = "l")]
    pub low_price: Decimal,
    /// Total traded base asset volume
    #[serde(rename = "v")]
    pub total_base_asset_volume: Decimal,
    /// Total traded quote asset volume
    #[serde(rename = "q")]
    pub total_quote_asset_volume: Decimal,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct DepthUpdateMsg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
    /// First update ID in event
    #[serde(rename = "U")]
    pub first_update_id: i64,
    /// Final update ID in event
    #[serde(rename = "u")]
    pub final_update_id: i64,
    /// Bids to be updated (price + qty pairs).
    #[serde(rename = "b")]
    pub bids: Vec<OrderLevel>,
    /// Asks to be updated (price + qty pairs).
    #[serde(rename = "a")]
    pub asks: Vec<OrderLevel>,
}

/// Top `<levels>` bids and asks (`<symbol>@depth<levels>[@100ms]`).
#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PartialBookDepthMsg {
    pub last_update_id: i64,
    pub bids: Vec<OrderLevel>,
    pub asks: Vec<OrderLevel>,
}

/// Best bid and ask of a symbol (`<symbol>@bookTicker`).
#[derive(PartialEq, Deserialize, Debug)]
pub struct BookTickerMsg {
    /// Order book update id
    #[serde(rename = "u")]
    pub update_id: u64,
    /// Symbol
    #[serde(rename = "s")]
    pub symbol: String,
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
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ServerShutdownMsg {
    /// Event time
    #[serde(rename = "E")]
    pub event_time: Timestamp,
    /// When the server shuts down (added 2026-11).
    #[serde(rename = "T", default)]
    pub shutdown_time: Option<Timestamp>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ErrorMessage {
    pub error: ErrorValueMessage,
    pub id: Option<MessageID>,
}

#[derive(PartialEq, Deserialize, Debug)]
pub struct ErrorValueMessage {
    pub code: i64,
    pub msg: String,
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use crate::serde::deserialize_json;

    use super::*;

    #[test]
    fn test_deserialize_combined_stream_event() {
        let json = r#"{
            "stream": "bnbbtc@trade",
            "data": "DATA"
        }"#;
        let expected = CombinedStreamMessage {
            stream: StreamName::Trade {
                symbol: String::from("BNBBTC").to_lowercase(),
            },
            data: String::from("DATA"),
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_stream_message_agg_trade() {
        let json = r#"{
            "e": "aggTrade",
            "E": 1672515782136,
            "s": "BNBBTC",
            "a": 12345,
            "p": "0.001",
            "q": "100",
            "f": 100,
            "l": 105,
            "T": 1672515782136,
            "m": true,
            "M": true
        }"#;
        let expected = AggTradeMsg {
            ignore: true,
            event_time: 1672515782136,
            symbol: String::from("BNBBTC"),
            trade_id: 12345,
            price: dec!(0.001),
            qty: dec!(100),
            first_trade_id: 100,
            last_trade_id: 105,
            trade_time: 1672515782136,
            is_buyer_maker: true,
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_stream_message_trade() {
        let json = r#"{
            "e": "trade",
            "E": 1672515782136,
            "s": "BNBBTC",
            "t": 12345,
            "p": "0.001",
            "q": "100",
            "T": 1672515782136,
            "m": true,
            "M": true
        }"#;
        let expected = TradeMsg {
            ignore: true,
            event_time: 1672515782136,
            symbol: String::from("BNBBTC"),
            trade_id: 12345,
            price: dec!(0.001),
            qty: dec!(100),
            trade_time: 1672515782136,
            is_buyer_maker: true,
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_stream_message_kline() {
        let json = r#"{
            "e": "kline",
            "E": 1672515782136,
            "s": "BNBBTC",
            "k": {
                "t": 1672515780000,
                "T": 1672515839999,
                "s": "BNBBTC",
                "i": "1m",
                "f": 100,
                "L": 200,
                "o": "0.0010",
                "c": "0.0020",
                "h": "0.0025",
                "l": "0.0015",
                "v": "1000",
                "n": 100,
                "x": false,
                "q": "1.0000",
                "V": "500",
                "Q": "0.500",
                "B": "123456"
            }
        }"#;
        let symbol = String::from("BNBBTC");
        let expected = KlineMsg {
            event_time: 1672515782136,
            symbol: symbol.clone(),
            kline: Kline {
                ignore: Some("123456".into()),
                start_time: 1672515780000,
                close_time: 1672515839999,
                symbol,
                interval: KlineInterval::Minute1,
                first_trade_id: 100,
                last_trade_id: 200,
                open_price: dec!(0.0010),
                close_price: dec!(0.0020),
                high_price: dec!(0.0025),
                low_price: dec!(0.0015),
                base_asset_volume: dec!(1000),
                trade_number: 100,
                is_closed: false,
                quote_asset_volume: dec!(1.0000),
                taker_buy_base_asset_volume: dec!(500),
                taker_buy_quote_asset_volume: dec!(0.500),
            },
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_stream_message_mini_ticker24() {
        let json = r#"{
            "e": "24hrMiniTicker",
            "E": 1672515782136,
            "s": "BNBBTC",
            "c": "0.0025",
            "o": "0.0010",
            "h": "0.0025",
            "l": "0.0010",
            "v": "10000",
            "q": "18"
        }"#;
        let expected = MiniTicker24Msg {
            event_time: 1672515782136,
            symbol: String::from("BNBBTC"),
            open_price: dec!(0.0010),
            close_price: dec!(0.0025),
            high_price: dec!(0.0025),
            low_price: dec!(0.0010),
            total_base_asset_volume: dec!(10000),
            total_quote_asset_volume: dec!(18),
        };

        let current = deserialize_json(json).unwrap();

        assert_eq!(expected, current);
    }

    #[test]
    fn test_deserialize_stream_message_response() {
        let json = r#"{"result":null,"id":"message-id"}"#;
        let parsed: IncomingMessage = deserialize_json(json).unwrap();
        assert!(
            matches!(parsed, IncomingMessage::Response(_)),
            "expected Response variant, got {parsed:?}",
        );
    }
}
