//! Response examples from Binance's COIN-M Futures API specification, as
//! shipped in the official `binance-connector-rust` (commit 5ff71b4,
//! 2026-10-01), parsed with the SDK types. Each example must deserialize
//! without error and without silently ignoring any field.
//! `keepalive_listen_key.json` is from commit 8e893c7 (2026-11-27);
//! `ticker_24hr.json` and `recent_trades.json` from commit 3b3f169 (2026-08-07).

use binance::derivatives::coin_margined_futures::http::{
    AccountInformation, ActionResult, Balance, CancelOrderResponse, ChangeInitialLeverageResponse,
    CurrentPositionMode, ExchangeInfo, ListenKey, NewOrderResponse, Order, OrderBook,
    PositionInformation, PremiumIndex, RecentTrade, ServerTime, SymbolOrderBookTicker,
    SymbolPriceTicker, Ticker24hr, Trade,
};
use serde::de::DeserializeOwned;

fn parse<T: DeserializeOwned>(name: &str) -> T {
    parse_allowing(name, |_| false)
}

/// Like [`parse`], but `allowed` fields may be left over.
fn parse_allowing<T: DeserializeOwned>(name: &str, allowed: fn(&str) -> bool) -> T {
    let path = format!("{}/tests/fixtures/coinm/{name}", env!("CARGO_MANIFEST_DIR"));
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
    parse::<Vec<Ticker24hr>>("ticker_24hr.json");
    parse::<Vec<RecentTrade>>("recent_trades.json");
    // The specification example merges the fields of every filter into one
    // `PRICE_FILTER` object; real filters are checked against the live
    // fixture in `filter_conformance`.
    parse_allowing::<ExchangeInfo>("get_exchange_info.json", |field| {
        field.starts_with("SymbolFilter: PRICE_FILTER.")
    });
    parse::<OrderBook>("get_order_book.json");
    parse::<ListenKey>("keepalive_listen_key.json");
    parse::<Vec<SymbolPriceTicker>>("symbol_price_ticker.json");
    parse::<Vec<SymbolOrderBookTicker>>("symbol_order_book_ticker.json");
    parse::<Vec<PremiumIndex>>("get_premium_index.json");
    parse::<NewOrderResponse>("new_order.json");
    parse::<Order>("query_order.json");
    parse::<CancelOrderResponse>("cancel_order.json");
    parse::<Vec<Order>>("get_open_orders.json");
    parse::<Vec<Order>>("get_all_orders.json");
    parse::<Vec<Trade>>("account_trade_list.json");
    parse::<Vec<PositionInformation>>("position_information.json");
    parse::<ChangeInitialLeverageResponse>("change_initial_leverage.json");
    parse::<ActionResult>("change_margin_type.json");
    parse::<ActionResult>("change_position_mode.json");
    parse::<CurrentPositionMode>("get_current_position_mode.json");
    parse::<AccountInformation>("account_information.json");
    parse::<Vec<Balance>>("futures_account_balance.json");
    parse::<ListenKey>("create_listen_key.json");
}

#[test]
fn tickers_are_arrays_even_for_one_symbol() {
    // COIN-M returns every contract of the pair, so the response is always a
    // list; the single-object model failed on every call.
    let prices: Vec<SymbolPriceTicker> = parse("symbol_price_ticker.json");
    assert!(!prices.is_empty());
    let books: Vec<SymbolOrderBookTicker> = parse("symbol_order_book_ticker.json");
    assert!(!books.is_empty());
}

#[test]
fn live_exchange_info_filters_are_all_typed() {
    // `exchange_info_live.json`: a real /dapi/v1/exchangeInfo response from
    // 2026-10-04, trimmed to two symbols. The specification's example has a
    // malformed filter list, so the filter shapes are checked against this.
    use binance::derivatives::coin_margined_futures::http::SymbolFilter;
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
    use binance::derivatives::coin_margined_futures::{
        AlgoType, OrderType,
        http::{AlgoActionResult, AlgoOrder, CanceledAlgoOrder},
    };

    /// Algo Order API examples from commit 8e893c7 (2026-11-27, 80.0.0).
    #[test]
    fn algo_order_responses_parse() {
        let placed: AlgoOrder = parse("new_algo_order.json");
        assert_eq!(placed.algo_type, AlgoType::Conditional);
        assert_eq!(placed.order_type, OrderType::TakeProfit);
        assert_eq!(placed.symbol, "BTCUSD_PERP");
        // Binance's "not set" placeholders: "" and the string "null".
        assert_eq!(placed.activate_price, None);
        assert_eq!(placed.iceberg_quantity, None);

        let _: AlgoOrder = parse("query_algo_order.json");
        let open: Vec<AlgoOrder> = parse("current_all_algo_open_orders.json");
        assert!(!open.is_empty());
        let all: Vec<AlgoOrder> = parse("query_all_algo_orders.json");
        assert!(!all.is_empty());

        let _: CanceledAlgoOrder = parse("cancel_algo_order.json");
        let _: AlgoActionResult = parse("cancel_all_algo_open_orders.json");
    }
}

#[test]
fn book_ticker_stream_event_parses() {
    use binance::derivatives::coin_margined_futures::ws::StreamMessage;

    // From the binance-connector-rust 3b3f169 stream examples.
    match parse::<StreamMessage>("ws_book_ticker.json") {
        StreamMessage::BookTicker(ticker) => {
            assert_eq!(ticker.symbol, "BTCUSD_200626");
            assert_eq!(ticker.symbol_type, Some(1));
        }
        other => panic!("unexpected {other:?}"),
    }
}
