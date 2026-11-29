use std::fmt;

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::{
    SensitiveString, TimeOffset, Timestamp,
    crypto::sign_ws_params,
    spot::{ExecutionType, ws::MessageID},
};

/// User data event type, for [`UserDataStreamFilter::events`].
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum UserDataEventType {
    /// Order lifecycle events (new, trade, cancel, expire, amend).
    ExecutionReport,
    /// Balance credit/debit (deposits, withdrawals).
    BalanceUpdate,
    /// Account position snapshot after a change.
    OutboundAccountPosition,
    /// Order list status updates.
    ListStatus,
    /// External lock balance changes.
    ExternalLockUpdate,
}

/// Which events a user data stream subscription delivers (`filter`).
///
/// Values within one key match any; keys combine with AND. A key that
/// doesn't apply to an event lets it through: `symbols` passes
/// `balanceUpdate`, `assets` passes `executionReport`, `execution_types`
/// passes everything but `executionReport`. `listenKeyExpired` and
/// `eventStreamTerminated` are always delivered.
///
/// ```
/// use binance::spot::{ExecutionType, ws_api::{UserDataEventType, UserDataStreamFilter}};
///
/// // Only fills.
/// let filter = UserDataStreamFilter::new()
///     .events([UserDataEventType::ExecutionReport])
///     .execution_types([ExecutionType::Trade]);
/// assert_eq!(filter.to_json(), r#"{"e":["executionReport"],"x":["TRADE"]}"#);
/// ```
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct UserDataStreamFilter {
    // Field order is the wire order Binance signs: `a`, `e`, `s`, `x`.
    #[serde(rename = "a", skip_serializing_if = "Vec::is_empty")]
    assets: Vec<String>,
    #[serde(rename = "e", skip_serializing_if = "Vec::is_empty")]
    events: Vec<UserDataEventType>,
    #[serde(rename = "s", skip_serializing_if = "Vec::is_empty")]
    symbols: Vec<String>,
    #[serde(rename = "x", skip_serializing_if = "Vec::is_empty")]
    execution_types: Vec<ExecutionType>,
}

impl UserDataStreamFilter {
    /// An empty filter (delivers everything; not sent).
    pub fn new() -> Self {
        Self::default()
    }

    /// Only these event types (`e`).
    pub fn events(mut self, events: impl IntoIterator<Item = UserDataEventType>) -> Self {
        for event in events {
            if !self.events.contains(&event) {
                self.events.push(event);
            }
        }
        self
    }

    /// Only events for these symbols (`s`), e.g. `BTCUSDT`.
    pub fn symbols<S: Into<String>>(mut self, symbols: impl IntoIterator<Item = S>) -> Self {
        push_unique(&mut self.symbols, symbols);
        self
    }

    /// Only events for these assets (`a`), e.g. `BTC`.
    pub fn assets<S: Into<String>>(mut self, assets: impl IntoIterator<Item = S>) -> Self {
        push_unique(&mut self.assets, assets);
        self
    }

    /// Only `executionReport` events with these execution types (`x`).
    /// `Unknown` is skipped: it can't be sent.
    pub fn execution_types(mut self, types: impl IntoIterator<Item = ExecutionType>) -> Self {
        for t in types {
            if t != ExecutionType::Unknown && !self.execution_types.contains(&t) {
                self.execution_types.push(t);
            }
        }
        self
    }

    /// Whether no key is set: such a filter is not sent (Binance rejects
    /// `{}`).
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
            && self.events.is_empty()
            && self.symbols.is_empty()
            && self.execution_types.is_empty()
    }

    /// The filter as Binance signs it: keys sorted, no whitespace.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

fn push_unique<S: Into<String>>(values: &mut Vec<String>, new: impl IntoIterator<Item = S>) {
    for value in new {
        let value = value.into();
        if !values.contains(&value) {
            values.push(value);
        }
    }
}

/// A WebSocket API request: `{"id": ..., "method": ..., "params": {...}}`.
///
/// `Debug` redacts `apiKey` and `signature`, so requests can be logged.
#[derive(Serialize, PartialEq)]
pub struct Request {
    /// Request id, echoed in the response.
    pub id: MessageID,
    /// WebSocket API method, e.g. `userDataStream.subscribe.signature`.
    pub method: &'static str,
    #[serde(skip_serializing_if = "Map::is_empty")]
    /// Request parameters.
    pub params: Map<String, Value>,
}

impl Request {
    /// Subscribe to the user data stream of the account owning `api_key`
    /// (`userDataStream.subscribe.signature`, works on any connection).
    ///
    /// `timestamp` is the current time in milliseconds (e.g.
    /// [`crate::timestamp`] or [`crate::TimeOffset::now`]); the request is
    /// rejected once `recv_window` (default 5000 ms, max 60000) has passed,
    /// so build it right before sending.
    pub fn user_data_stream_subscribe_signature(
        id: impl Into<MessageID>,
        api_key: &SensitiveString,
        api_secret: &SensitiveString,
        timestamp: Timestamp,
        recv_window: Option<u64>,
    ) -> Self {
        Self::user_data_stream_subscribe_signature_filtered(
            id,
            api_key,
            api_secret,
            timestamp,
            recv_window,
            &UserDataStreamFilter::new(),
        )
    }

    /// [`Self::user_data_stream_subscribe_signature`] delivering only the
    /// events `filter` lets through. The filter is part of the signed
    /// string; an empty filter is not sent.
    pub fn user_data_stream_subscribe_signature_filtered(
        id: impl Into<MessageID>,
        api_key: &SensitiveString,
        api_secret: &SensitiveString,
        timestamp: Timestamp,
        recv_window: Option<u64>,
        filter: &UserDataStreamFilter,
    ) -> Self {
        let mut signed = vec![
            ("apiKey", api_key.expose().to_owned()),
            ("timestamp", timestamp.to_string()),
        ];
        if let Some(recv_window) = recv_window {
            signed.push(("recvWindow", recv_window.to_string()));
        }
        if !filter.is_empty() {
            signed.push(("filter", filter.to_json()));
        }
        let signature = sign_ws_params(api_secret, &signed);

        let mut params = Map::new();
        params.insert("apiKey".into(), json!(api_key.expose()));
        params.insert("timestamp".into(), json!(timestamp));
        if let Some(recv_window) = recv_window {
            params.insert("recvWindow".into(), json!(recv_window));
        }
        if !filter.is_empty() {
            params.insert("filter".into(), json!(filter));
        }
        params.insert("signature".into(), json!(signature));
        Self {
            id: id.into(),
            method: "userDataStream.subscribe.signature",
            params,
        }
    }

    /// Stop one subscription, or every subscription of the connection when
    /// `subscription_id` is `None` (`userDataStream.unsubscribe`).
    pub fn user_data_stream_unsubscribe(
        id: impl Into<MessageID>,
        subscription_id: Option<u64>,
    ) -> Self {
        let mut params = Map::new();
        if let Some(subscription_id) = subscription_id {
            params.insert("subscriptionId".into(), json!(subscription_id));
        }
        Self {
            id: id.into(),
            method: "userDataStream.unsubscribe",
            params,
        }
    }

    /// List the active subscriptions of the connection
    /// (`session.subscriptions`).
    pub fn session_subscriptions(id: impl Into<MessageID>) -> Self {
        Self {
            id: id.into(),
            method: "session.subscriptions",
            params: Map::new(),
        }
    }
}

/// On-connect builder for [`crate::ws::Handle::on_connect`]: subscribes to
/// the user data stream with a freshly signed request on every (re)connect,
/// so the subscription survives reconnects. `clock` corrects the timestamp
/// (see [`TimeOffset`]).
pub fn user_data_stream_on_connect(
    api_key: SensitiveString,
    api_secret: SensitiveString,
    clock: TimeOffset,
) -> impl Fn() -> Vec<Request> + Send + 'static {
    user_data_stream_on_connect_filtered(api_key, api_secret, clock, UserDataStreamFilter::new())
}

/// [`user_data_stream_on_connect`] with a subscription [`filter`]
/// (re-sent, and re-signed, on every connect).
///
/// [`filter`]: UserDataStreamFilter
pub fn user_data_stream_on_connect_filtered(
    api_key: SensitiveString,
    api_secret: SensitiveString,
    clock: TimeOffset,
    filter: UserDataStreamFilter,
) -> impl Fn() -> Vec<Request> + Send + 'static {
    move || {
        vec![Request::user_data_stream_subscribe_signature_filtered(
            "user-data-stream",
            &api_key,
            &api_secret,
            clock.now(),
            None,
            &filter,
        )]
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let params: Map<String, Value> = self
            .params
            .iter()
            .map(|(name, value)| match name.as_str() {
                "apiKey" | "signature" => (name.clone(), json!("REDACTED")),
                _ => (name.clone(), value.clone()),
            })
            .collect();
        f.debug_struct("Request")
            .field("id", &self.id)
            .field("method", &self.method)
            .field("params", &params)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribe_signature_request_is_signed_and_redacted_in_debug() {
        let key = SensitiveString::from("my-api-key");
        let secret = SensitiveString::from("my-api-secret");
        let request =
            Request::user_data_stream_subscribe_signature(1, &key, &secret, 1747385641636, None);

        let expected_signature = sign_ws_params(
            &secret,
            &[
                ("apiKey", "my-api-key".to_string()),
                ("timestamp", "1747385641636".to_string()),
            ],
        );
        let json: Value = serde_json::to_value(&request).unwrap();
        assert_eq!(json["method"], "userDataStream.subscribe.signature");
        assert_eq!(json["id"], 1);
        assert_eq!(json["params"]["apiKey"], "my-api-key");
        assert_eq!(json["params"]["timestamp"], 1747385641636u64);
        assert_eq!(json["params"]["signature"], expected_signature);
        assert!(json["params"].get("recvWindow").is_none());

        let debug = format!("{request:?}");
        assert!(!debug.contains("my-api-key"), "{debug}");
        assert!(!debug.contains(&expected_signature), "{debug}");
    }

    #[test]
    fn filter_is_sorted_compact_and_signed() {
        let key = SensitiveString::from("k");
        let secret = SensitiveString::from("s");
        // Keys given out of order and with duplicates.
        let filter = UserDataStreamFilter::new()
            .execution_types([ExecutionType::Trade, ExecutionType::Trade])
            .symbols(["BAZUSD"])
            .events([UserDataEventType::ExecutionReport]);
        assert_eq!(
            filter.to_json(),
            r#"{"e":["executionReport"],"s":["BAZUSD"],"x":["TRADE"]}"#
        );

        let request = Request::user_data_stream_subscribe_signature_filtered(
            1, &key, &secret, 7, None, &filter,
        );
        // The documented string: apiKey=...&filter={...}&timestamp=...
        let expected = crate::crypto::hmac_sha256(
            "s",
            r#"apiKey=k&filter={"e":["executionReport"],"s":["BAZUSD"],"x":["TRADE"]}&timestamp=7"#,
        );
        let json: Value = serde_json::to_value(&request).unwrap();
        assert_eq!(json["params"]["signature"], expected);
        assert_eq!(
            json["params"]["filter"],
            json!({"e": ["executionReport"], "s": ["BAZUSD"], "x": ["TRADE"]})
        );
        assert_eq!(
            serde_json::to_string(&json["params"]["filter"]).unwrap(),
            filter.to_json()
        );
    }

    #[test]
    fn empty_filter_is_not_sent() {
        let key = SensitiveString::from("k");
        let secret = SensitiveString::from("s");
        let plain = Request::user_data_stream_subscribe_signature(1, &key, &secret, 7, None);
        let filtered = Request::user_data_stream_subscribe_signature_filtered(
            1,
            &key,
            &secret,
            7,
            None,
            &UserDataStreamFilter::new().execution_types([ExecutionType::Unknown]),
        );
        assert_eq!(plain, filtered);
    }

    #[test]
    fn recv_window_is_signed_too() {
        let key = SensitiveString::from("k");
        let secret = SensitiveString::from("s");
        let request =
            Request::user_data_stream_subscribe_signature(1, &key, &secret, 5, Some(3000));
        let expected = sign_ws_params(
            &secret,
            &[
                ("apiKey", "k".to_string()),
                ("recvWindow", "3000".to_string()),
                ("timestamp", "5".to_string()),
            ],
        );
        assert_eq!(request.params["signature"], expected);
        assert_eq!(request.params["recvWindow"], 3000);
    }

    #[test]
    fn on_connect_builder_signs_a_fresh_request_each_time() {
        let clock = TimeOffset::new();
        let builder = user_data_stream_on_connect(
            SensitiveString::from("k"),
            SensitiveString::from("s"),
            clock.clone(),
        );
        let first = builder();
        clock.set(60_000);
        let second = builder();
        let ts = |r: &[Request]| r[0].params["timestamp"].as_u64().unwrap();
        assert!(ts(&second) >= ts(&first) + 59_000);
        assert_ne!(first[0].params["signature"], second[0].params["signature"]);
    }

    #[test]
    fn unsubscribe_and_list_requests() {
        let all = serde_json::to_value(Request::user_data_stream_unsubscribe("a", None)).unwrap();
        assert_eq!(
            all,
            json!({"id": "a", "method": "userDataStream.unsubscribe"})
        );
        let one = serde_json::to_value(Request::user_data_stream_unsubscribe(2, Some(7))).unwrap();
        assert_eq!(one["params"]["subscriptionId"], 7);
        let list = serde_json::to_value(Request::session_subscriptions(3)).unwrap();
        assert_eq!(list, json!({"id": 3, "method": "session.subscriptions"}));
    }
}
