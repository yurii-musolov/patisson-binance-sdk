// Wire models: names mirror Binance's documentation field by field; they are
// documented where the meaning isn't obvious. Full coverage comes later.
#![allow(missing_docs)]

use crate::{serde::deserialize_json, spot::KlineInterval};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// The MessageID is used as an identifier to uniquely identify the messages going back and forth. The following formats are accepted:
///     64-bit signed integer
///     alphanumeric strings; max length 36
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

#[derive(Debug, Clone, PartialEq)]
pub enum StreamName {
    /// `<symbol>@aggTrade`
    AggTrade { symbol: String },
    /// `<symbol>@trade`
    Trade { symbol: String },
    /// Top `<levels>` bids and asks, pushed every second. Valid `<levels>` are 5, 10, or 20.
    /// Stream Names: `<symbol>@depth<levels>` OR `<symbol>@depth<levels>@100ms`
    /// (`@1000ms` is accepted too, see [`PartialBookDepthUpdateSpeed::Speed1000ms`]).
    PartialBookDepth {
        symbol: String,
        levels: PartialBookDepthLevels,
        update_speed: Option<PartialBookDepthUpdateSpeed>,
    },
    /// Order book price and quantity depth updates used to locally manage an order book.
    /// Stream Names: `<symbol>@depth` OR `<symbol>@depth@100ms`
    /// (`@1000ms` is accepted too, see [`DiffDepthUpdateSpeed::Speed1000ms`]).
    DiffDepth {
        symbol: String,
        update_speed: Option<DiffDepthUpdateSpeed>,
    },
    /// `<symbol>@kline_<interval>`
    Kline {
        symbol: String,
        interval: KlineInterval,
    },
    /// `<symbol>@miniTicker` (events are tagged `24hrMiniTicker`)
    MiniTicker24 { symbol: String },
    /// `<symbol>@bookTicker`: best bid and ask, pushed in real time.
    BookTicker { symbol: String },
    /// "serverShutdown"
    ServerShutdownRaw,
    /// "!serverShutdown"
    ServerShutdownCombined,
}

impl Serialize for StreamName {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // Binance only knows lowercase symbols in stream names.
        let s = match self {
            Self::AggTrade { symbol } => format!("{}@aggTrade", symbol.to_lowercase()),
            Self::Trade { symbol } => format!("{}@trade", symbol.to_lowercase()),
            Self::PartialBookDepth {
                symbol,
                levels,
                update_speed,
            } => update_speed.as_ref().map_or_else(
                || format!("{}@depth{levels}", symbol.to_lowercase()),
                |speed| format!("{}@depth{levels}@{speed}", symbol.to_lowercase()),
            ),
            Self::DiffDepth {
                symbol,
                update_speed,
            } => update_speed.as_ref().map_or_else(
                || format!("{}@depth", symbol.to_lowercase()),
                |speed| format!("{}@depth@{speed}", symbol.to_lowercase()),
            ),
            Self::Kline { symbol, interval } => {
                format!("{}@kline_{interval}", symbol.to_lowercase())
            }
            Self::MiniTicker24 { symbol } => format!("{}@miniTicker", symbol.to_lowercase()),
            Self::BookTicker { symbol } => format!("{}@bookTicker", symbol.to_lowercase()),
            Self::ServerShutdownRaw => String::from("serverShutdown"),
            Self::ServerShutdownCombined => String::from("!serverShutdown"),
        };
        serializer.serialize_str(&s)
    }
}

impl<'de> Deserialize<'de> for StreamName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s: &str = Deserialize::deserialize(deserializer)?;
        if let Some((symbol, kind)) = s.split_once('@') {
            match kind {
                "aggTrade" => Ok(Self::AggTrade {
                    symbol: symbol.to_owned(),
                }),
                "trade" => Ok(Self::Trade {
                    symbol: symbol.to_owned(),
                }),
                "miniTicker" | "24hrMiniTicker" => Ok(Self::MiniTicker24 {
                    symbol: symbol.to_owned(),
                }),
                "bookTicker" => Ok(Self::BookTicker {
                    symbol: symbol.to_owned(),
                }),
                kind => {
                    if let Some(params) = kind.strip_prefix("depth") {
                        let symbol = symbol.to_string();
                        return if let Some((levels, update_speed)) = params.split_once('@') {
                            if !levels.is_empty() {
                                // PartialBookDepth: <symbol>@depth<levels>@100ms
                                let levels = format!("\"{levels}\"");
                                let levels = deserialize_json(&levels).map_err(|_| {
                                    serde::de::Error::custom("invalid stream format")
                                })?;

                                let update_speed = format!("\"{update_speed}\"");
                                let update_speed =
                                    deserialize_json(&update_speed).map_err(|_| {
                                        serde::de::Error::custom("invalid stream format")
                                    })?;
                                let stream = Self::PartialBookDepth {
                                    symbol,
                                    levels,
                                    update_speed: Some(update_speed),
                                };
                                Ok(stream)
                            } else {
                                // DiffDepth: <symbol>@depth@100ms
                                let update_speed = format!("\"{update_speed}\"");
                                let update_speed =
                                    deserialize_json(&update_speed).map_err(|_| {
                                        serde::de::Error::custom("invalid stream format")
                                    })?;
                                let stream = Self::DiffDepth {
                                    symbol,
                                    update_speed: Some(update_speed),
                                };
                                Ok(stream)
                            }
                        } else {
                            let levels = params;
                            if !levels.is_empty() {
                                // PartialBookDepth: <symbol>@depth<levels>
                                let levels = format!("\"{levels}\"");
                                let levels = deserialize_json(&levels).map_err(|_| {
                                    serde::de::Error::custom("invalid stream format")
                                })?;
                                let stream = Self::PartialBookDepth {
                                    symbol,
                                    levels,
                                    update_speed: None,
                                };
                                Ok(stream)
                            } else {
                                // DiffDepth: <symbol>@depth
                                let stream = Self::DiffDepth {
                                    symbol,
                                    update_speed: None,
                                };
                                Ok(stream)
                            }
                        };
                    }

                    if let Some((kind, params)) = kind.split_once('_') {
                        match kind {
                            "kline" => {
                                let interval = format!("\"{params}\"");
                                let interval = match deserialize_json(&interval) {
                                    Ok(interval) => interval,
                                    Err(_) => {
                                        return Err(serde::de::Error::custom(
                                            "invalid stream format",
                                        ));
                                    }
                                };
                                Ok(Self::Kline {
                                    symbol: symbol.to_owned(),
                                    interval,
                                })
                            }
                            _ => Err(serde::de::Error::custom(format!(
                                "unknown stream type: {kind}"
                            ))),
                        }
                    } else {
                        Err(serde::de::Error::custom("invalid stream format"))
                    }
                }
            }
        } else {
            match s {
                "serverShutdown" => Ok(Self::ServerShutdownRaw),
                "!serverShutdown" => Ok(Self::ServerShutdownCombined),
                _ => Err(serde::de::Error::custom("invalid stream format")),
            }
        }
    }
}

/// Top `<levels>` bids and asks, pushed every second. Valid `<levels>` are 5, 10, or 20.
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub enum PartialBookDepthLevels {
    #[serde(rename = "5")]
    Level5,
    #[serde(rename = "10")]
    Level10,
    #[serde(rename = "20")]
    Level20,
}

impl fmt::Display for PartialBookDepthLevels {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let value = match self {
            Self::Level5 => "5",
            Self::Level10 => "10",
            Self::Level20 => "20",
        };
        write!(f, "{value}")
    }
}

/// Update Speed: 1000ms or 100ms
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub enum PartialBookDepthUpdateSpeed {
    /// `@1000ms`: the default speed spelled out. The docs only list the
    /// name without a suffix, but the server accepts this one too (checked
    /// 2026-11-29); `None` sends the documented form. The two names are
    /// separate subscriptions: `LIST_SUBSCRIPTIONS` echoes each as sent, and
    /// the two `StreamName`s are not equal.
    #[serde(rename = "1000ms")]
    Speed1000ms,
    #[serde(rename = "100ms")]
    Speed100ms,
}

impl fmt::Display for PartialBookDepthUpdateSpeed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let value = match self {
            Self::Speed1000ms => "1000ms",
            Self::Speed100ms => "100ms",
        };
        write!(f, "{value}")
    }
}

/// Update Speed: 1000ms or 100ms
#[derive(Debug, Deserialize, Serialize, Clone, PartialEq)]
pub enum DiffDepthUpdateSpeed {
    /// `@1000ms`: the default speed spelled out. The docs only list the
    /// name without a suffix, but the server accepts this one too (checked
    /// 2026-11-29); `None` sends the documented form. The two names are
    /// separate subscriptions: `LIST_SUBSCRIPTIONS` echoes each as sent, and
    /// the two `StreamName`s are not equal.
    #[serde(rename = "1000ms")]
    Speed1000ms,
    #[serde(rename = "100ms")]
    Speed100ms,
}

impl fmt::Display for DiffDepthUpdateSpeed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let value = match self {
            Self::Speed1000ms => "1000ms",
            Self::Speed100ms => "100ms",
        };
        write!(f, "{value}")
    }
}

#[derive(Serialize, Debug)]
#[serde(tag = "method")]
pub enum OutgoingMessage {
    Empty,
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
    ListSubscriptions {
        id: Option<MessageID>,
    },
    #[serde(rename = "SET_PROPERTY")]
    SetProperty {
        id: Option<MessageID>,
        params: (String, bool), // ("combined", true | false)
    },
    #[serde(rename = "GET_PROPERTY")]
    GetProperty {
        id: Option<MessageID>,
        params: (String,), // ("combined",)
    },
}

#[cfg(test)]
mod tests {
    use crate::serde::{deserialize_json, serialize_json};

    use super::*;

    #[test]
    fn depth_1000ms_round_trips_and_differs_from_the_default() {
        let explicit = StreamName::DiffDepth {
            symbol: String::from("btcusdt"),
            update_speed: Some(DiffDepthUpdateSpeed::Speed1000ms),
        };
        let partial = StreamName::PartialBookDepth {
            symbol: String::from("btcusdt"),
            levels: PartialBookDepthLevels::Level5,
            update_speed: Some(PartialBookDepthUpdateSpeed::Speed1000ms),
        };
        for (stream, text) in [
            (&explicit, r#""btcusdt@depth@1000ms""#),
            (&partial, r#""btcusdt@depth5@1000ms""#),
        ] {
            assert_eq!(serialize_json(stream).unwrap(), text);
            assert_eq!(&deserialize_json::<StreamName>(text).unwrap(), stream);
        }
        let default = StreamName::DiffDepth {
            symbol: String::from("btcusdt"),
            update_speed: None,
        };
        assert_ne!(explicit, default);
    }

    #[test]
    fn stream_symbols_are_lowercased() {
        let name = StreamName::Trade {
            symbol: String::from("BTCUSDT"),
        };
        assert_eq!(serialize_json(&name).unwrap(), r#""btcusdt@trade""#);
    }

    #[test]
    fn get_property_sends_params_as_an_array() {
        let msg = OutgoingMessage::GetProperty {
            id: None,
            params: (String::from("combined"),),
        };
        assert_eq!(
            serialize_json(&msg).unwrap(),
            r#"{"method":"GET_PROPERTY","id":null,"params":["combined"]}"#
        );
    }

    #[test]
    fn test_message_id_serializes_as_bare_value() {
        assert_eq!(
            serialize_json(&MessageID::Str("req-0001".into())).unwrap(),
            r#""req-0001""#,
        );
        assert_eq!(serialize_json(&MessageID::Int(42)).unwrap(), r#"42"#);
        assert_eq!(
            deserialize_json::<MessageID>(r#""req-0001""#).unwrap(),
            MessageID::Str("req-0001".into()),
        );
        assert_eq!(
            deserialize_json::<MessageID>(r#"42"#).unwrap(),
            MessageID::Int(42),
        );
    }

    #[test]
    fn test_serialize_stream_name() {
        let cases = vec![
            (
                StreamName::AggTrade {
                    symbol: String::from("btcusdt"),
                },
                r#""btcusdt@aggTrade""#,
            ),
            (
                StreamName::Trade {
                    symbol: String::from("btcusdt"),
                },
                r#""btcusdt@trade""#,
            ),
            (
                StreamName::Kline {
                    symbol: String::from("btcusdt"),
                    interval: KlineInterval::Minute1,
                },
                r#""btcusdt@kline_1m""#,
            ),
            (
                StreamName::MiniTicker24 {
                    symbol: String::from("btcusdt"),
                },
                r#""btcusdt@miniTicker""#,
            ),
            (
                StreamName::BookTicker {
                    symbol: String::from("btcusdt"),
                },
                r#""btcusdt@bookTicker""#,
            ),
            (
                StreamName::PartialBookDepth {
                    symbol: String::from("btcusdt"),
                    levels: PartialBookDepthLevels::Level20,
                    update_speed: None,
                },
                r#""btcusdt@depth20""#,
            ),
            (
                StreamName::PartialBookDepth {
                    symbol: String::from("btcusdt"),
                    levels: PartialBookDepthLevels::Level5,
                    update_speed: Some(PartialBookDepthUpdateSpeed::Speed100ms),
                },
                r#""btcusdt@depth5@100ms""#,
            ),
            (
                StreamName::DiffDepth {
                    symbol: String::from("btcusdt"),
                    update_speed: None,
                },
                r#""btcusdt@depth""#,
            ),
            (
                StreamName::DiffDepth {
                    symbol: String::from("btcusdt"),
                    update_speed: Some(DiffDepthUpdateSpeed::Speed100ms),
                },
                r#""btcusdt@depth@100ms""#,
            ),
            (StreamName::ServerShutdownRaw, r#""serverShutdown""#),
            (StreamName::ServerShutdownCombined, r#""!serverShutdown""#),
        ];

        cases.into_iter().for_each(|(stream, expected)| {
            let serialized = serialize_json(&stream).unwrap();
            assert_eq!(expected, serialized);
        });
    }

    #[test]
    fn test_deserialize_stream_name() {
        let cases = vec![
            (
                r#""btcusdt@aggTrade""#,
                StreamName::AggTrade {
                    symbol: String::from("btcusdt"),
                },
            ),
            (
                r#""btcusdt@trade""#,
                StreamName::Trade {
                    symbol: String::from("btcusdt"),
                },
            ),
            (
                r#""btcusdt@kline_1m""#,
                StreamName::Kline {
                    symbol: String::from("btcusdt"),
                    interval: KlineInterval::Minute1,
                },
            ),
            (
                r#""btcusdt@24hrMiniTicker""#,
                StreamName::MiniTicker24 {
                    symbol: String::from("btcusdt"),
                },
            ),
            (
                r#""btcusdt@bookTicker""#,
                StreamName::BookTicker {
                    symbol: String::from("btcusdt"),
                },
            ),
            (
                r#""btcusdt@depth20""#,
                StreamName::PartialBookDepth {
                    symbol: String::from("btcusdt"),
                    levels: PartialBookDepthLevels::Level20,
                    update_speed: None,
                },
            ),
            (
                r#""btcusdt@depth5@100ms""#,
                StreamName::PartialBookDepth {
                    symbol: String::from("btcusdt"),
                    levels: PartialBookDepthLevels::Level5,
                    update_speed: Some(PartialBookDepthUpdateSpeed::Speed100ms),
                },
            ),
            (
                r#""btcusdt@depth""#,
                StreamName::DiffDepth {
                    symbol: String::from("btcusdt"),
                    update_speed: None,
                },
            ),
            (
                r#""btcusdt@depth@100ms""#,
                StreamName::DiffDepth {
                    symbol: String::from("btcusdt"),
                    update_speed: Some(DiffDepthUpdateSpeed::Speed100ms),
                },
            ),
            (r#""serverShutdown""#, StreamName::ServerShutdownRaw),
            (r#""!serverShutdown""#, StreamName::ServerShutdownCombined),
        ];

        cases.into_iter().for_each(|(serialized, expected)| {
            let stream = deserialize_json(serialized).unwrap();
            assert_eq!(expected, stream);
        });
    }
}
