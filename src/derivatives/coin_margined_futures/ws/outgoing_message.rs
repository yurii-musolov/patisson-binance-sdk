// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{derivatives::coin_margined_futures::KlineInterval, serde::deserialize_json};

/// Identifier echoed back by the server. Accepts a 64-bit signed integer or an
/// alphanumeric string up to 36 characters.
#[derive(PartialEq, Deserialize, Serialize, Debug)]
#[serde(untagged)]
pub enum MessageID {
    Str(String),
    Int(i64),
}

impl From<String> for MessageID {
    fn from(s: String) -> Self {
        MessageID::Str(s)
    }
}

impl From<&str> for MessageID {
    fn from(s: &str) -> Self {
        MessageID::Str(s.to_string())
    }
}

impl From<i64> for MessageID {
    fn from(n: i64) -> Self {
        MessageID::Int(n)
    }
}

/// Update speed of a `depth` stream; `None` is the default 250 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthUpdateSpeed {
    /// `@100ms`
    Ms100,
    /// `@500ms`
    Ms500,
}

impl fmt::Display for DepthUpdateSpeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ms100 => "100ms",
            Self::Ms500 => "500ms",
        })
    }
}

/// Update speed of a `markPrice` stream; `None` is
/// the default 3 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkPriceUpdateSpeed {
    /// `@1s`
    S1,
}

impl fmt::Display for MarkPriceUpdateSpeed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::S1 => "1s",
        })
    }
}

/// Subset of stream names supported by COIN-M Futures market data streams.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamName {
    /// `<symbol>@aggTrade`
    AggTrade { symbol: String },
    /// `<symbol>@kline_<interval>`
    Kline {
        symbol: String,
        interval: KlineInterval,
    },
    /// `<pair>@indexPrice`: index price, every 3 seconds. (The specification
    /// also lists `@1s`, but `dstream.binance.com` sends nothing on it:
    /// checked 2026-11-29.)
    IndexPrice { pair: String },
    /// `<symbol>@markPrice[@1s]`: every 3 seconds or every second.
    MarkPrice {
        symbol: String,
        update_speed: Option<MarkPriceUpdateSpeed>,
    },
    /// `<symbol>@depth[@100ms|@500ms]`: diff depth, every 250 ms by default.
    Depth {
        symbol: String,
        update_speed: Option<DepthUpdateSpeed>,
    },
    /// `<symbol>@bookTicker`: best bid and ask, pushed in real time.
    BookTicker { symbol: String },
    /// `<symbol>@miniTicker`: the last 24 hours' prices and volume (events
    /// are tagged `24hrMiniTicker`).
    MiniTicker { symbol: String },
    /// `<symbol>@forceOrder` — liquidation order
    ForceOrder { symbol: String },
    /// "!forceOrder@arr" — all-symbol liquidation
    ForceOrderAll,
}

impl Serialize for StreamName {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // Binance only knows lowercase symbols in stream names.
        fn lower(symbol: &str) -> String {
            symbol.to_lowercase()
        }
        fn with_speed(name: String, speed: &Option<impl fmt::Display>) -> String {
            match speed {
                Some(speed) => format!("{name}@{speed}"),
                None => name,
            }
        }
        let s = match self {
            Self::AggTrade { symbol } => format!("{}@aggTrade", lower(symbol)),
            Self::Kline { symbol, interval } => format!("{}@kline_{interval}", lower(symbol)),
            Self::IndexPrice { pair } => format!("{}@indexPrice", lower(pair)),
            Self::MarkPrice {
                symbol,
                update_speed,
            } => with_speed(format!("{}@markPrice", lower(symbol)), update_speed),
            Self::Depth {
                symbol,
                update_speed,
            } => with_speed(format!("{}@depth", lower(symbol)), update_speed),
            Self::BookTicker { symbol } => format!("{}@bookTicker", lower(symbol)),
            Self::MiniTicker { symbol } => format!("{}@miniTicker", lower(symbol)),
            Self::ForceOrder { symbol } => format!("{}@forceOrder", lower(symbol)),
            Self::ForceOrderAll => String::from("!forceOrder@arr"),
        };
        serializer.serialize_str(&s)
    }
}

impl<'de> Deserialize<'de> for StreamName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;

        let s: &str = Deserialize::deserialize(deserializer)?;
        if s == "!forceOrder@arr" {
            return Ok(Self::ForceOrderAll);
        }
        let (symbol, kind) = s
            .split_once('@')
            .ok_or_else(|| D::Error::custom("invalid stream format"))?;
        let symbol = symbol.to_owned();
        // `depth@100ms`, `markPrice@1s`: the stream and its update speed.
        let (kind, speed) = match kind.split_once('@') {
            Some((kind, speed)) => (kind, Some(speed)),
            None => (kind, None),
        };
        let depth_speed = |speed: Option<&str>| match speed {
            None | Some("250ms") => Ok(None),
            Some("100ms") => Ok(Some(DepthUpdateSpeed::Ms100)),
            Some("500ms") => Ok(Some(DepthUpdateSpeed::Ms500)),
            Some(other) => Err(D::Error::custom(format!(
                "unknown depth update speed: {other}"
            ))),
        };
        let price_speed = |speed: Option<&str>| match speed {
            None | Some("3s") => Ok(None),
            Some("1s") => Ok(Some(MarkPriceUpdateSpeed::S1)),
            Some(other) => Err(D::Error::custom(format!("unknown update speed: {other}"))),
        };
        match (kind, speed) {
            ("aggTrade", None) => Ok(Self::AggTrade { symbol }),
            ("indexPrice", None) => Ok(Self::IndexPrice { pair: symbol }),
            ("markPrice", speed) => Ok(Self::MarkPrice {
                symbol,
                update_speed: price_speed(speed)?,
            }),
            ("depth", speed) => Ok(Self::Depth {
                symbol,
                update_speed: depth_speed(speed)?,
            }),
            ("bookTicker", None) => Ok(Self::BookTicker { symbol }),
            ("miniTicker", None) => Ok(Self::MiniTicker { symbol }),
            ("forceOrder", None) => Ok(Self::ForceOrder { symbol }),
            (kind, None) => {
                if let Some(("kline", params)) = kind.split_once('_') {
                    let interval = format!("\"{params}\"");
                    let interval = deserialize_json(&interval)
                        .map_err(|_| D::Error::custom("invalid kline interval"))?;
                    Ok(Self::Kline { symbol, interval })
                } else {
                    Err(D::Error::custom(format!("unknown stream type: {kind}")))
                }
            }
            (kind, Some(speed)) => Err(D::Error::custom(format!(
                "unknown stream type: {kind}@{speed}"
            ))),
        }
    }
}

#[derive(Serialize, Debug)]
#[serde(tag = "method")]
pub enum OutgoingMessage {
    #[serde(rename = "SUBSCRIBE")]
    Subscribe {
        id: Option<MessageID>,
        params: Vec<StreamName>,
    },
    #[serde(rename = "UNSUBSCRIBE")]
    Unsubscribe {
        id: Option<MessageID>,
        params: Vec<StreamName>,
    },
    #[serde(rename = "LIST_SUBSCRIPTIONS")]
    ListSubscriptions { id: Option<MessageID> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_speeds_round_trip() {
        // Checked live on 2026-11-29.
        for (stream, text) in [
            (
                StreamName::Depth {
                    symbol: String::from("btcusd_perp"),
                    update_speed: Some(DepthUpdateSpeed::Ms500),
                },
                "btcusd_perp@depth@500ms",
            ),
            (
                StreamName::MarkPrice {
                    symbol: String::from("btcusd_perp"),
                    update_speed: Some(MarkPriceUpdateSpeed::S1),
                },
                "btcusd_perp@markPrice@1s",
            ),
            (
                StreamName::IndexPrice {
                    pair: String::from("btcusd"),
                },
                "btcusd@indexPrice",
            ),
        ] {
            let json = format!("\"{text}\"");
            assert_eq!(crate::serde::serialize_json(&stream).unwrap(), json);
            assert_eq!(
                crate::serde::deserialize_json::<StreamName>(&json).unwrap(),
                stream
            );
        }
    }

    #[test]
    fn stream_symbols_are_lowercased() {
        let stream = StreamName::AggTrade {
            symbol: String::from("BTCUSD_PERP"),
        };
        assert_eq!(
            crate::serde::serialize_json(&stream).unwrap(),
            "\"btcusd_perp@aggTrade\""
        );
    }

    #[test]
    fn book_ticker_round_trips() {
        let stream = StreamName::BookTicker {
            symbol: String::from("BTCUSD_PERP"),
        };
        let text = serde_json::to_string(&stream).unwrap();
        assert_eq!(text, r#""btcusd_perp@bookTicker""#);
        assert_eq!(
            serde_json::from_str::<StreamName>(&text).unwrap(),
            StreamName::BookTicker {
                symbol: String::from("btcusd_perp"),
            }
        );
    }
}
