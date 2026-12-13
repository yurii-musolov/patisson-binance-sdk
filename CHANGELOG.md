# Changelog

Every release of `patisson-binance-sdk`. The crate is pre-1.0 and **every version is a breaking
change** (see the README): read the "Breaking changes" of each version you skip when upgrading.
Pull request numbers refer to <https://github.com/yurii-musolov/patisson-binance-sdk/pulls>.

## [Unreleased]

## [0.1.22] - 2026-12-13

### Additions

- **USDⓈ-M and COIN-M** market streams `StreamName::MiniTicker` (`<symbol>@miniTicker`, on USDⓈ-M's `/market` path) with `StreamMessage::MiniTicker(MiniTickerMsg)`: a symbol's last price, open, high, low and volumes over 24 hours (#74).

### Breaking changes

- The futures `ws::StreamName` and `ws::StreamMessage` have a new variant, `MiniTicker`: a `match` over every variant needs it (#74).

## [0.1.21] - 2026-12-12

### Additions

- **Spot** `PrivateClient::amend_order_keep_priority` (`PUT /api/v3/order/amend/keepPriority`): lower an open order's quantity, keeping its id and its place in the queue (`AmendOrderParams`, `AmendedOrderResponse`) (#72).

### Breaking changes

- **COIN-M** `http::SymbolInfo::contract_size` is a `Decimal` (was `i64`): what it multiplies (a quantity of contracts, a price) is one, as in `margin` (#72).

## [0.1.20] - 2026-12-12

### Additions

- **Margin** `BASE_URL_STREAM_V2` and `user_data_stream_v2_url`: where the margin user data stream v2 (`create_listen_key_v2`) is, `wss://fstream.binance.com/private/ws/<listenKey>`; it carries both cross and isolated margin events (#70).

## [0.1.19] - 2026-12-12

### Additions

- **COIN-M** `PrivateClient::modify_order` (`PUT /dapi/v1/order`): a `LIMIT` order's new price (or `priceMatch`) and quantity, by order id or client order id (`ModifyOrderParams`) (#68).
- **COIN-M** `margin` module: `unrealized_pnl`, `initial_margin` and `available_balance_change` in the base coin, from a position's contracts and contract size, to keep its PnL and the available balance current with the mark price between REST reads (#68).

## [0.1.18] - 2026-12-12

### Additions

- **USD-M** `PrivateClient::modify_order` (`PUT /fapi/v1/order`): a `LIMIT` order's new price (or `priceMatch`) and quantity, by order id or client order id (`ModifyOrderParams`) (#66).

## [0.1.17] - 2026-12-11

### Additions

- **USD-M** `margin` module: `unrealized_pnl`, `initial_margin` and `available_balance_change`, to keep a position's PnL and the available balance current with the mark price between REST reads (#64).

### Documentation and tooling

- `CHANGELOG.md` (from 0.1.11 on), published with the crate; GitHub Releases take their notes from
  it.

## [0.1.16] - 2026-12-11

### Additions

- **USD-M** `PublicClient`: `ticker_24hr` / `tickers_24hr` (`GET /fapi/v1/ticker/24hr`), `recent_trades` (`GET /fapi/v1/trades`), and the all-symbol variants `symbol_order_book_tickers` and `mark_prices` (#60).
- **COIN-M** `PublicClient`: `ticker_24hr` by symbol, pair or for every symbol (`GET /dapi/v1/ticker/24hr`) and `recent_trades` (`GET /dapi/v1/trades`) (#60).
- **USD-M** `SymbolOrderBookTicker::last_update_id: Option<i64>`, sent by the live API but undocumented, hence optional (#60).
- **Streams**: `<symbol>@bookTicker` for spot, USD-M (under `/public`) and COIN-M (#61).

### Breaking changes

- **USD-M / COIN-M** `Path` gains `Ticker24hr` and `Trades`.
- **USD-M** `http::SymbolOrderBookTicker` gains a field.
- **New enum variants** (match arms may need `_`): spot `IncomingMessage` (`BookTicker`, `CombinedBookTicker`) and `StreamName::BookTicker`; USD-M / COIN-M `StreamName::BookTicker` and `StreamMessage::BookTicker`.

## [0.1.15] - 2026-12-10

### Additions

- **USD-M** `PrivateClient::symbol_config` (`GET /fapi/v1/symbolConfig`, weight 5): margin type, auto-add-margin, current leverage and max notional per symbol (`GetSymbolConfigParams`, `SymbolConfig`). The v3 account and position risk endpoints no longer report leverage; this is where it is now (#58).

### Breaking changes

- **USD-M** `Path` gains `SymbolConfig`: exhaustive matches on `usds_margined_futures::Path` need a new arm.

### Tooling

- CI: `EmbarkStudios/cargo-deny-action` 2.1.4 → 2.1.5 (#57).

## [0.1.14] - 2026-11-29

The whole SDK checked against Binance's current documentation and specifications (2026-11-27), with the fixes that came out of it, warnings for response fields the SDK doesn't model yet, and the new endpoints and options Binance added since v0.1.13.

### Breaking changes

- **Field types** (values Binance sends as `-1`, empty or not at all):
  - spot `Order` / `NewOrderResponseResult` / `NewOrderResponseFull` `working_time`: `Option<Timestamp>` (`None` for `-1`);
  - spot WS API `ExecutionReport::trailing_time`: `Option<i64>`;
  - wallet `Withdraw::network`, `UserAsset::btc_valuation`, `CoinNetwork::same_address`: `Option`;
  - margin `CanceledOrder::is_isolated`: `Option<bool>`;
  - margin `BorrowRepayRecord::order_type`: `BorrowRepayTrigger` (`AUTO`, `MANUAL`, `BNB_AUTO_REPAY`, `POINT_AUTO_REPAY`).
- **USD-M** `AlgoOrderUpdate::is_iceberg` is now `is_activated` (`ia` means "trailing order activated").
- **USD-M / COIN-M** `keepalive_listen_key` returns `ListenKey`.
- **USD-M / COIN-M** `StreamName::Depth` and `StreamName::MarkPrice` gain `update_speed`.
- **ws**: `Config` gains `send_interval` (struct literals need it); `DEFAULT_PING_INTERVAL` is 30 s.
- **New enum variants** (match arms may need `_`): margin `IncomingMessage` (`ListStatus`, `MarginLevelStatusChange`, `UserLiabilityChange`, `EventStreamTerminated`, `Unknown`), COIN-M `UserDataMessage` (`AlgoUpdate`, `ConditionalOrderTriggerReject`), spot `ExpiryReason`, USD-M `TimeInForce::RPI`, wallet `DepositStatus::Rejected` and 10 `UniversalTransferType` values.

### Fixes

Requests and responses that failed or lost data:

- spot: open, all and queried orders with an untriggered stop (`workingTime: -1`) failed to parse; RESULT/FULL order responses silently fell back to `Ack`.
- spot streams: the mini ticker stream is `@miniTicker` (`@24hrMiniTicker` subscribed to nothing); symbols are lowercased (`BTCUSDT@trade` subscribed to nothing); `GET_PROPERTY` sends its parameter as an array.
- COIN-M: `markPriceUpdate` of delivery contracts (`"r": ""`) failed to parse.
- margin: cancelling open orders that include an OCO failed to parse; any unmodelled user data event failed the frame; FULL new order responses fell back to `Ack` (`marginBuyBorrowAmount` is a number); `allAssets` and `isolated/allPairs` are no longer signed; parameters the endpoints don't take are no longer sent.
- wallet: a withdraw history with old withdrawals (no `network`) failed to parse.
- WebSocket replies (`SUBSCRIBE`, ...) no longer fail when Binance adds a field.
- Rate-limit weights: spot depth above 5000 levels; USD-M and COIN-M depth (was about twice the real weight), klines (by `limit`), ticker price; COIN-M premiumIndex, bookTicker, allOrders/userTrades with `pair`, new orders.
- WebSocket: the first server ping may arrive late (30 s deadline instead of exactly 20 s); messages the client sends are spaced (`send_interval`, 250 ms), so re-subscribing after a reconnect stays under Binance's 5 messages per second.
- Fields that were dropped: spot `quoteNotionalLimit`, `preventedMatches`, `tradeGroupId`, conditional order fields, `executionReport` `Qq` / `eV`, `serverShutdown` `T`; margin `executionReport` conditional fields, `listStatus`; USD-M `forceOrder` fields, ALGO_UPDATE `spt` / `spv` / `splv`, `AccountTrade` `baseQty` / `pair`; COIN-M `forceOrder` fields and `st`; wallet `sourceAddress`, spot `TestCommissionRates` `specialCommissionForOrder`.

### Additions

- **Unmodelled fields are reported**: a field Binance adds to any response or stream event is ignored as before and logged once per process with `tracing::warn!` (target `binance::serde`), nested enums (stream events, symbol filters) included.
- spot: `quoteNotionalLimit` order parameter; `symbolStatus` on tickers; `recvWindow` with microseconds (`recv_window(dec!(6000.346))`; integers still work).
- spot WS API: user data stream subscription filter (`UserDataStreamFilter`, `user_data_stream_subscribe_signature_filtered`, `user_data_stream_on_connect_filtered`).
- USD-M: `GetAllOrdersParams::all_symbols()`; ticker price uses `/fapi/v2/ticker/price`.
- USD-M / COIN-M: stream update speeds `DepthUpdateSpeed` (`@100ms`, `@500ms`) and `MarkPriceUpdateSpeed` (`@1s`).
- COIN-M: Algo Order API (`new_algo_order`, `cancel_algo_order`, `query_algo_order`, `get_open_algo_orders`, `get_all_algo_orders`, `cancel_all_algo_open_orders`) for stop orders, which `/dapi/v1/order` rejects after the CM migration (-4120).
- margin: risk data events (`MARGIN_LEVEL_STATUS_CHANGE`, `USER_LIABILITY_CHANGE`), `eventStreamTerminated`, listen-key v2 (`create_listen_key_v2`, `keepalive_listen_key_v2`, `keep_listen_key_v2_alive`, `close_listen_key_v2`).
- `ErrorCode`: -4067, -4068 (position mode change), -4120 (stop orders need the algo endpoints).

### Deprecations

- `spot::http::Kline::id` (it is the number of trades): use `trade_count`.
- USD-M `NewOrderRequest` stop / trailing / trigger builders: conditional orders go through `new_algo_order`.
- margin `GetBorrowRepayRecordsParams::archived`, `GetMarginInterestRateHistoryParams::limit`, `GetAllMarginAssetsParams::recv_window`: not parameters of those endpoints, ignored.

### Documentation and tooling

- Strict fixture tests see fields inside enums; fixtures refreshed from the current documentation and specifications.
- The live conformance tests run only in the weekly *Live conformance* workflow, no longer on every pull request.

## [0.1.13] - 2026-10-06

The building blocks every Binance program ends up writing, now in the SDK: environments, account and order state, symbol rules, clock sync, listenKey keepalive, pagination. Models checked against the live API.

### Breaking changes

- **TLS**: REST and WebSocket share one TLS stack. The default `rustls-tls` feature uses rustls; the WebSocket side no longer needs OpenSSL. If you need the platform TLS library, use `default-features = false, features = ["native-tls"]`.
- **Configs**: `PublicConfig` / `PrivateConfig` (every product) gain `proxy`; `PrivateConfig` gains `resync_on_invalid_timestamp`; `ws::Config` gains `proxy`. Struct literals need the new fields (builders are unaffected).
- **ws**: `Command` has a new `OnConnect` variant.
- **futures**: `OrderType::Liquidation`; `MarginType` also reads the lower-case `isolated` / `cross` from `ACCOUNT_UPDATE`.
- **ErrorCode**: `is_bad_request` covers -1100..=-1299 (was -1199); `is_order_rejected` includes -1010 and -1013 (filter failure).
- **Stream models**: new fields on spot `aggTrade`/`trade`/kline, and on futures `markPriceUpdate`, `aggTrade`, kline and `depthUpdate` (see Fixes).

### Additions

- `Environment` / `Product`: production, testnet and demo base URLs; `PublicConfig::for_env` / `PrivateConfig::for_env`.
- Clients are `Clone` (shared pool, rate limiter and clock offset); REST proxy (http, https, socks5) and WebSocket HTTP CONNECT proxy, credentials redacted in `Debug`.
- `PrivateClient::sync_time()` and automatic resync and resend on `-1021`.
- `ws::Handle::on_connect`: subscriptions restored after every reconnect; `spot::ws_api::user_data_stream_on_connect` signs the user data subscription afresh each time.
- USD-M and COIN-M user data stream events (`ws::UserDataMessage`), `ListenKeyKeeper` and `keep_listen_key_alive()` (margin, USD-M, COIN-M).
- `SymbolRules` / `ExchangeRules`: round prices and quantities, validate orders against the symbol filters.
- `OrderState` / `Orders`: order state from user data events of every product, safe against repeated and late events.
- `spot::AccountState`, `usds_margined_futures::AccountState`, `coin_margined_futures::AccountState`: REST snapshot plus user data events.
- `get_all_orders_all`, `get_account_trade_list_all` / `account_trade_list_all`: walk the whole history by id (`AllPages`).
- Every product's `Error`: `api_code()`, `is_retryable()`, `retry_after()`; new `ErrorCode` constants (-1010, -1013, spot -2026, common futures order errors).
- Examples: `usdm-user-data-stream`, `spot-account-state`, `usdm-account-state`; examples pick the environment with `BINANCE_ENV`.

### Fixes

- Fields Binance sends that were not modelled, checked against the official docs: spot `aggTrade`/`trade` `M`, kline `B` (spot and futures); futures `markPriceUpdate` `ap` and `st` (COIN-M also `i`), `aggTrade` `nq` and `st`, `depthUpdate` `ps` and `st`.
- listenKey no longer appears in the `Debug` output of `listenKeyExpired` events.

### Documentation and tooling

- Crate-level documentation and `missing_docs` (wire models excluded for now).
- Strict fixture tests now also see fields inside tagged enums (user data events, stream events, `exchangeInfo` filters).
- `live` feature and a weekly *Live conformance* workflow parse live public responses strictly.

## [0.1.12] - 2026-10-04

### Additions

- **spot**: user data stream over the WebSocket API, replacing the REST listenKey endpoints
  retired on 2026-02-20 (#15).
- **USD-M**: typed `exchangeInfo` filters, modelled from a live response, with an `Unknown`
  fallback (COIN-M gains the fallback and `exchangeFilters` too) (#16); the Algo Order API for
  conditional orders (`new_algo_order`, `cancel_algo_order`, `query_algo_order`, ...), which
  `POST /fapi/v1/order` no longer documents (#17).
- **examples**: `BINANCE_ENV` selects production, testnet or demo (#13).

### Fixes

- **USD-M**: market streams are routed to `/market` and order books to `/public`, as
  `fstream.binance.com` requires since 2026-03 (#14).
- **COIN-M**: the renamed `indexPrice` stream payload (`IndexUpdate`) parses (#14).
- **spot**: testnet stream host and demo-mode base URLs (#13).
- **ws**: `Handle` is cloneable for any command type (#15).

## [0.1.11] - 2026-10-04

Models checked against the current Binance API documentation and specifications; every documented response example is now a strict test fixture.

### Breaking changes

- **spot**: removed `create_listen_key` / `keepalive_listen_key` / `close_listen_key`; Binance retired `POST/PUT/DELETE /api/v3/userDataStream` on 2026-02-20.
- **margin**: listenKey calls use `/sapi/v1/margin/listen-key` (the old `/sapi/v1/userDataStream` endpoints were removed); `close_listen_key()` takes no key; the isolated listenKey methods are removed.
- **usdm**: `AccountPosition` and `Position` follow the v3 `/fapi/v3/account` and `/fapi/v3/positionRisk` responses.
- **coinm**: `symbol_price_ticker` and `symbol_order_book_ticker` return `Vec<_>`.
- **rate_limit**: `Cost` has a new `uid_weight` field.

### Fixes

- spot: FULL `/ticker/24hr` and `/ticker/tradingDay` responses were parsed as MINI and lost fields.
- ws: events the SDK doesn't model no longer turn into empty `Response` messages; spot partial book depth is parsed.
- margin: `borrow_repay` and `margin_account` failed to parse every response; `get_all_isolated_margin_symbols` called the wrong path.
- usdm: `account_information` and `position_information` failed on v3 responses; `avgPrice` / `cumQuote` are optional.
- coinm: ticker responses and `exchangeInfo` failed to parse.
- rate_limit: `/sapi` `Weight(UID)` endpoints no longer consume the IP weight bucket (withdraw history could never pass `spot_defaults`).

### Additions

- New fields, parameters and enum values across spot, margin, wallet, USD-M and COIN-M (expiry reasons, pegged orders, STP `TRANSFER`, `CANCEL_ONLY`, filters, ...).
- margin user data stream: `listenKeyExpired` event and more `executionReport` fields.

### Tooling

- GitHub Actions CI (fmt, clippy, tests on Linux/macOS/Windows, MSRV 1.91, rustdoc, package, cargo-deny) and automated releases with crates.io Trusted Publishing.

## [0.1.10] and earlier

No changelog was kept before 0.1.11; see the tags (`v0.1.1` … `v0.1.10`) and the git history.

[Unreleased]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.22...HEAD
[0.1.22]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.21...v0.1.22
[0.1.21]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.20...v0.1.21
[0.1.20]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.19...v0.1.20
[0.1.19]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.18...v0.1.19
[0.1.18]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.17...v0.1.18
[0.1.17]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.16...v0.1.17
[0.1.16]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.15...v0.1.16
[0.1.15]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.14...v0.1.15
[0.1.14]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.13...v0.1.14
[0.1.13]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.12...v0.1.13
[0.1.12]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.11...v0.1.12
[0.1.11]: https://github.com/yurii-musolov/patisson-binance-sdk/compare/v0.1.10...v0.1.11
[0.1.10]: https://github.com/yurii-musolov/patisson-binance-sdk/releases/tag/v0.1.10
