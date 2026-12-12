//! Response examples from the official Binance Spot API documentation
//! (`binance/binance-spot-api-docs`, commit 828ca74, 2026-09-18; the order,
//! cancel, `exchangeInfo` and server shutdown examples refreshed from commit
//! 67deb5d, 2026-11-27), parsed with the SDK types. Each example must
//! deserialize without error and without silently ignoring any field, so a
//! model that drifts from the docs fails here instead of losing data at
//! runtime.
//!
//! The fixtures in `tests/fixtures/spot/` are the documentation examples with
//! comments stripped.

use binance::spot::{
    ExchangeFilter,
    http::{
        AccountCommission, AccountInformation, AccountTrade, AggregateTrade, AmendedOrderResponse,
        CanceledOrder, CanceledOrderOrList, CurrentAveragePrice, ExchangeInfo, Filter, Kline,
        NewOrderResponse, NewOrderResponseAck, NewOrderResponseFull, NewOrderResponseResult, Order,
        OrderBook, OrderRateLimit, RecentTrade, ServerTime, SymbolOrderBookTickers,
        SymbolPriceTickers, TestCommissionRates, TestConnectivity, TickerPriceChangeStatistic,
        TickerTradingDay,
    },
};
use serde::de::DeserializeOwned;

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/spot/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Deserialize `name` as `T`, failing on errors and on ignored fields.
fn parse<T: DeserializeOwned>(name: &str) -> T {
    let json = fixture(name);
    let (value, ignored) =
        binance::__private::unmodelled_fields(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(
        ignored.is_empty(),
        "{name}: fields not modelled: {ignored:?}"
    );
    value
}

#[test]
fn rest_responses_match_the_documentation() {
    parse::<TestConnectivity>("ping.json");
    parse::<ServerTime>("time.json");
    parse::<ExchangeInfo>("exchange_info.json");
    parse::<OrderBook>("depth.json");
    parse::<Vec<RecentTrade>>("trades.json");
    parse::<Vec<RecentTrade>>("historical_trades.json");
    parse::<Vec<AggregateTrade>>("agg_trades.json");
    parse::<Vec<Kline>>("klines.json");
    parse::<Vec<Kline>>("ui_klines.json");
    parse::<CurrentAveragePrice>("avg_price.json");
    parse::<SymbolPriceTickers>("ticker_price_0.json");
    parse::<SymbolPriceTickers>("ticker_price_1.json");
    parse::<SymbolOrderBookTickers>("ticker_book_0.json");
    parse::<SymbolOrderBookTickers>("ticker_book_1.json");
    parse::<CanceledOrder>("cancel_order.json");
    parse::<AmendedOrderResponse>("amend_keep_priority.json");
    parse::<Vec<CanceledOrderOrList>>("cancel_open_orders.json");
    parse::<AccountInformation>("account.json");
    parse::<Order>("query_order.json");
    parse::<Vec<Order>>("open_orders.json");
    parse::<Vec<Order>>("all_orders.json");
    parse::<Vec<AccountTrade>>("my_trades.json");
    parse::<Vec<OrderRateLimit>>("rate_limit_order.json");
    parse::<AccountCommission>("account_commission.json");
}

#[test]
fn new_order_responses_pick_the_right_shape() {
    // The concrete structs reveal ignored fields, which the untagged enum hides.
    parse::<NewOrderResponseAck>("new_order_ack.json");
    parse::<NewOrderResponseResult>("new_order_result.json");
    parse::<NewOrderResponseFull>("new_order_full.json");
    assert!(matches!(
        parse::<NewOrderResponse>("new_order_ack.json"),
        NewOrderResponse::Ack(_)
    ));
    assert!(matches!(
        parse::<NewOrderResponse>("new_order_result.json"),
        NewOrderResponse::Result(_)
    ));
    assert!(matches!(
        parse::<NewOrderResponse>("new_order_full.json"),
        NewOrderResponse::Full(_)
    ));
    assert!(matches!(
        parse::<TestCommissionRates>("test_order_empty.json"),
        TestCommissionRates::Empty(_)
    ));
    assert!(matches!(
        parse::<TestCommissionRates>("test_order_commission.json"),
        TestCommissionRates::Full(_)
    ));
}

#[test]
fn every_documented_filter_is_modelled() {
    for filter in parse::<Vec<Filter>>("symbol_filters.json") {
        assert!(
            !matches!(filter, Filter::Unknown),
            "unmodelled symbol filter"
        );
    }
    for filter in parse::<Vec<ExchangeFilter>>("exchange_filters.json") {
        assert!(
            !matches!(filter, ExchangeFilter::Unknown),
            "unmodelled exchange filter"
        );
    }
}

#[test]
fn ticker_24hr_full_is_not_mistaken_for_mini() {
    assert!(matches!(
        parse::<TickerPriceChangeStatistic>("ticker_24hr_0.json"),
        TickerPriceChangeStatistic::FullElement(_)
    ));
    assert!(matches!(
        parse::<TickerPriceChangeStatistic>("ticker_24hr_1.json"),
        TickerPriceChangeStatistic::FullList(_)
    ));
    assert!(matches!(
        parse::<TickerPriceChangeStatistic>("ticker_24hr_2.json"),
        TickerPriceChangeStatistic::MiniElement(_)
    ));
    assert!(matches!(
        parse::<TickerPriceChangeStatistic>("ticker_24hr_3.json"),
        TickerPriceChangeStatistic::MiniList(_)
    ));
}

#[test]
fn ticker_trading_day_full_is_not_mistaken_for_mini() {
    assert!(matches!(
        parse::<TickerTradingDay>("ticker_trading_day_0.json"),
        TickerTradingDay::FullElement(_)
    ));
    assert!(matches!(
        parse::<TickerTradingDay>("ticker_trading_day_1.json"),
        TickerTradingDay::FullList(_)
    ));
    assert!(matches!(
        parse::<TickerTradingDay>("ticker_trading_day_2.json"),
        TickerTradingDay::MiniElement(_)
    ));
    assert!(matches!(
        parse::<TickerTradingDay>("ticker_trading_day_3.json"),
        TickerTradingDay::MiniList(_)
    ));
}

mod ws {
    use super::{fixture, parse};
    use binance::spot::ws::{
        AggTradeMsg, DepthUpdateMsg, IncomingMessage, KlineMsg, MiniTicker24Msg, ServerShutdownMsg,
        StreamMessage, StreamName, TradeMsg,
    };
    use serde::de::DeserializeOwned;

    /// Each event struct parsed on its own; only the `e` tag may be left
    /// over. (`IncomingMessage` is checked strictly as a whole below.)
    fn strict<T: DeserializeOwned>(name: &str) {
        let json = fixture(name);
        let (_, mut ignored): (T, _) =
            binance::__private::unmodelled_fields(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
        ignored.retain(|p| p != "e");
        assert!(
            ignored.is_empty(),
            "{name}: fields not modelled: {ignored:?}"
        );
    }

    #[test]
    fn documented_stream_event_fields_are_modelled() {
        strict::<AggTradeMsg>("ws_agg_trade.json");
        strict::<TradeMsg>("ws_trade.json");
        strict::<KlineMsg>("ws_kline.json");
        strict::<MiniTicker24Msg>("ws_mini_ticker.json");
        strict::<DepthUpdateMsg>("ws_depth_update.json");
        strict::<ServerShutdownMsg>("ws_server_shutdown.json");
    }

    #[test]
    fn documented_stream_events_parse() {
        for name in [
            "ws_agg_trade.json",
            "ws_trade.json",
            "ws_kline.json",
            "ws_mini_ticker.json",
            "ws_depth_update.json",
            "ws_server_shutdown.json",
        ] {
            assert!(
                matches!(parse::<IncomingMessage>(name), IncomingMessage::Stream(_)),
                "{name}"
            );
        }
        assert!(matches!(
            parse::<IncomingMessage>("ws_combined_server_shutdown.json"),
            IncomingMessage::CombinedStream(msg) if matches!(msg.data, StreamMessage::ServerShutdown(_))
        ));
    }

    #[test]
    fn partial_book_depth_is_not_an_empty_response() {
        match parse::<IncomingMessage>("ws_partial_depth.json") {
            IncomingMessage::PartialBookDepth(depth) => {
                assert_eq!(depth.last_update_id, 160);
                assert!(!depth.bids.is_empty() && !depth.asks.is_empty());
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            parse::<IncomingMessage>("ws_combined_partial_depth.json"),
            IncomingMessage::CombinedPartialBookDepth(_)
        ));
    }

    #[test]
    fn unmodelled_event_is_a_parse_error_not_an_empty_response() {
        // `avgPrice` is not modelled by the SDK.
        let json = r#"{"e":"avgPrice","E":1693907033000,"s":"BTCUSDT","i":"5m","w":"25776.86","T":1693907032213}"#;
        assert!(serde_json::from_str::<IncomingMessage>(json).is_err());
    }

    #[test]
    fn book_ticker_parses_on_raw_and_combined_streams() {
        match parse::<IncomingMessage>("ws_book_ticker.json") {
            IncomingMessage::BookTicker(ticker) => {
                assert_eq!(ticker.update_id, 400900217);
                assert_eq!(ticker.symbol, "BNBUSDT");
            }
            other => panic!("unexpected {other:?}"),
        }

        let combined = format!(
            r#"{{"stream":"bnbusdt@bookTicker","data":{}}}"#,
            fixture("ws_book_ticker.json")
        );
        match serde_json::from_str::<IncomingMessage>(&combined).unwrap() {
            IncomingMessage::CombinedBookTicker(message) => {
                assert_eq!(
                    message.stream,
                    StreamName::BookTicker {
                        symbol: "bnbusdt".to_string()
                    }
                );
                assert_eq!(message.data.symbol, "BNBUSDT");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn subscription_replies_still_parse_as_responses() {
        for json in [
            r#"{"result":null,"id":1}"#,
            r#"{"result":["btcusdt@aggTrade"],"id":3}"#,
            r#"{"id":"a","status":200,"result":{},"rateLimits":[{"rateLimitType":"REQUEST_WEIGHT"}]}"#,
            // A field Binance adds later must not turn a reply into an error.
            r#"{"result":null,"id":1,"newField":true}"#,
        ] {
            let msg: IncomingMessage = serde_json::from_str(json).unwrap();
            assert!(matches!(msg, IncomingMessage::Response(_)), "{json}");
        }
    }
}
