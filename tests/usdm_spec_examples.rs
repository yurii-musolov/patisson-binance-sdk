//! Response examples from Binance's USD-M Futures API specification, as
//! shipped in the official `binance-connector-rust` (commit 5ff71b4,
//! 2026-10-01), parsed with the SDK types. Each example must deserialize
//! without error and without silently ignoring any field.
//!
//! `user_trades.json` and `keepalive_listen_key.json` are from commit
//! 8e893c7 (2026-11-27). `symbol_configuration.json`, `ticker_24hr.json` and
//! `recent_trades.json` are examples from commit 3b3f169 (2026-08-07);
//! `symbol_order_book_tickers.json` and `mark_prices.json` are the
//! single-symbol examples in the array the all-symbols requests return.

use binance::derivatives::usds_margined_futures::http::{
    AccountBalance, AccountInformation, AccountTrade, ActionResult, ExchangeInfo, ListenKey,
    MarkPrice, NewOrderResponse, Order, OrderBook, Position, PositionMode, RecentTrade, ServerTime,
    SymbolConfig, SymbolOrderBookTicker, Ticker24hr,
};
use serde::de::DeserializeOwned;

fn parse<T: DeserializeOwned>(name: &str) -> T {
    parse_allowing(name, |_| false)
}

/// Like [`parse`], but `allowed` fields may be left over.
fn parse_allowing<T: DeserializeOwned>(name: &str, allowed: fn(&str) -> bool) -> T {
    let path = format!("{}/tests/fixtures/usdm/{name}", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (value, mut ignored) =
        binance::__private::unmodelled_fields(&json).unwrap_or_else(|e| panic!("{name}: {e}"));
    ignored.retain(|field| !allowed(field));
    assert!(
        ignored.is_empty(),
        "{name}: fields not modelled: {ignored:?}"
    );
    value
}

#[test]
fn responses_match_the_specification() {
    parse::<ServerTime>("get_server_time.json");
    // The specification example merges the fields of every filter into one
    // `PRICE_FILTER` object; real filters are checked against the live
    // fixture in `filter_conformance`.
    parse_allowing::<ExchangeInfo>("get_exchange_info.json", |field| {
        field.starts_with("SymbolFilter: PRICE_FILTER.")
    });
    parse::<OrderBook>("get_order_book.json");
    parse::<Vec<AccountTrade>>("user_trades.json");
    parse::<ListenKey>("keepalive_listen_key.json");
    parse::<SymbolOrderBookTicker>("symbol_order_book_ticker.json");
    parse::<Vec<SymbolOrderBookTicker>>("symbol_order_book_tickers.json");
    parse::<Vec<MarkPrice>>("mark_prices.json");
    parse::<Ticker24hr>("ticker_24hr.json");
    parse::<Vec<RecentTrade>>("recent_trades.json");
    parse::<MarkPrice>("mark_price.json");
    parse::<NewOrderResponse>("new_order.json");
    parse::<Order>("query_order.json");
    parse::<Order>("cancel_order.json");
    parse::<Vec<Order>>("get_open_orders.json");
    parse::<Vec<Order>>("get_all_orders.json");
    parse::<ActionResult>("change_margin_type.json");
    parse::<ActionResult>("change_position_mode.json");
    parse::<PositionMode>("get_current_position_mode.json");
    parse::<Vec<AccountBalance>>("futures_account_balance.json");
    parse::<ListenKey>("create_listen_key.json");
}

#[test]
fn v3_account_and_position_risk_parse() {
    // The v3 endpoints dropped leverage / isolated / entryPrice / maxNotional
    // from positions; the v2-shaped models failed on every response.
    let account: AccountInformation = parse("account_information.json");
    assert!(!account.positions.is_empty());
    let positions: Vec<Position> = parse("position_information.json");
    assert!(!positions.is_empty());
}

#[test]
fn symbol_config_carries_the_leverage() {
    use binance::derivatives::usds_margined_futures::MarginType;

    let configs: Vec<SymbolConfig> = parse("symbol_configuration.json");
    assert_eq!(configs.len(), 1);
    assert_eq!(configs[0].symbol, "BTCUSDT");
    assert_eq!(configs[0].margin_type, MarginType::Crossed);
    assert_eq!(configs[0].leverage, 21);
}

#[test]
fn live_exchange_info_filters_are_all_typed() {
    // `exchange_info_live.json`: a real /fapi/v1/exchangeInfo response from
    // 2026-10-04, trimmed to two symbols. The specification's example has a
    // malformed filter list, so the filter shapes are checked against this.
    use binance::derivatives::usds_margined_futures::http::SymbolFilter;
    let info: ExchangeInfo = parse("exchange_info_live.json");
    let filters: Vec<_> = info.symbols.iter().flat_map(|s| &s.filters).collect();
    assert!(!filters.is_empty());
    assert!(
        filters.iter().all(|f| !matches!(f, SymbolFilter::Unknown)),
        "unmodelled filter type in {filters:?}"
    );
    assert!(
        filters
            .iter()
            .any(|f| matches!(f, SymbolFilter::PriceFilter(p) if !p.tick_size.is_zero()))
    );
}

mod algo {
    use super::parse;
    use binance::derivatives::usds_margined_futures::{
        AlgoType, OrderType,
        http::{AlgoOrder, CanceledAlgoOrder},
    };
    use rust_decimal::Decimal;

    #[test]
    fn algo_order_responses_parse() {
        let placed: AlgoOrder = parse("new_algo_order.json");
        assert_eq!(placed.algo_type, AlgoType::Conditional);
        assert_eq!(placed.order_type, OrderType::TakeProfit);
        // Binance's "not set" placeholders: "" and the string "null".
        assert_eq!(placed.activate_price, None);
        assert_eq!(placed.iceberg_quantity, None);
        assert_eq!(placed.trigger_price, Decimal::new(750_000, 3));

        let queried: AlgoOrder = parse("query_algo_order.json");
        assert_eq!(queried.algo_status, "CANCELED");
        assert_eq!(queried.actual_order_id, None);
        assert_eq!(queried.actual_type.as_deref(), Some("LIMIT"));

        let open: Vec<AlgoOrder> = parse("current_all_algo_open_orders.json");
        assert!(!open.is_empty());
        let all: Vec<AlgoOrder> = parse("query_all_algo_orders.json");
        assert!(!all.is_empty());

        let canceled: CanceledAlgoOrder = parse("cancel_algo_order.json");
        assert_eq!(canceled.code, 200);
    }
}

#[test]
fn book_ticker_stream_event_parses() {
    use binance::derivatives::usds_margined_futures::ws::StreamMessage;

    // From the binance-connector-rust 3b3f169 stream examples.
    match parse::<StreamMessage>("ws_book_ticker.json") {
        StreamMessage::BookTicker(ticker) => {
            assert_eq!(ticker.symbol, "BNBUSDT");
            assert_eq!(ticker.symbol_type, Some(1));
        }
        other => panic!("unexpected {other:?}"),
    }
}
