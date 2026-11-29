//! Every documented and live `exchangeInfo` filter parsed on its own,
//! strictly: a filter field the SDK doesn't model fails here with the
//! filter that has it.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    derivatives::{coin_margined_futures as coinm, usds_margined_futures as usdm},
    spot,
};

fn filters(json: &str, pointer: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(json).unwrap();
    match v.pointer(pointer) {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}

fn symbol_filters(json: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(json).unwrap();
    v["symbols"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|s| s["filters"].as_array().cloned().unwrap_or_default())
        .collect()
}

fn assert_strict<T: DeserializeOwned>(source: &str, items: Vec<Value>) {
    assert!(!items.is_empty(), "{source}: no filters");
    for item in items {
        let (_, unmodelled): (T, _) = crate::__private::unmodelled_fields(&item.to_string())
            .unwrap_or_else(|e| panic!("{source}: {e}: {item}"));
        assert!(
            unmodelled.is_empty(),
            "{source}: {item} loses {unmodelled:?}"
        );
    }
}

#[test]
fn spot_filters_keep_every_field() {
    let doc = include_str!("../tests/fixtures/spot/symbol_filters.json");
    assert_strict::<spot::http::Filter>("spot symbol_filters", filters(doc, ""));
    let doc = include_str!("../tests/fixtures/spot/exchange_filters.json");
    assert_strict::<spot::ExchangeFilter>("spot exchange_filters", filters(doc, ""));
    let live = include_str!("../tests/fixtures/spot/exchange_info_live.json");
    assert_strict::<spot::http::Filter>("spot live", symbol_filters(live));
}

// Futures: only the live responses. The specification examples merge the
// fields of every filter into one `PRICE_FILTER` object.

#[test]
fn usdm_filters_keep_every_field() {
    let live = include_str!("../tests/fixtures/usdm/exchange_info_live.json");
    assert_strict::<usdm::http::SymbolFilter>("usdm live", symbol_filters(live));
}

#[test]
fn coinm_filters_keep_every_field() {
    let live = include_str!("../tests/fixtures/coinm/exchange_info_live.json");
    assert_strict::<coinm::http::SymbolFilter>("coinm live", symbol_filters(live));
}
