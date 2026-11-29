use crate::SensitiveString;
use std::time::Duration;

/// Spot / margin streams: the server pings every 20s. The deadline for the
/// first ping leaves room for a late one.
pub const DEFAULT_PING_INTERVAL: Duration = Duration::from_secs(30);
/// Spot / margin streams: the server drops the connection if no pong
/// arrives within a minute.
pub const DEFAULT_PONG_TIMEOUT: Duration = Duration::from_secs(60);
/// Gap between messages the client sends: Binance accepts at most 5
/// incoming messages per second on a spot stream connection (pings, pongs
/// and JSON messages count) and disconnects beyond that.
pub const DEFAULT_SEND_INTERVAL: Duration = Duration::from_millis(250);
/// Binance drops connections after 24 hours.
pub const DEFAULT_CONNECTION_TTL: Duration = Duration::from_hours(24);

/// USD-M / COIN-M futures streams: the server pings every 3 minutes. The
/// deadline for the first ping leaves room for one late ping.
pub const FUTURES_PING_INTERVAL: Duration = Duration::from_mins(5);
/// USD-M / COIN-M futures streams: the server drops the connection if no
/// pong arrives within 10 minutes.
pub const FUTURES_PONG_TIMEOUT: Duration = Duration::from_mins(10);

#[derive(Debug, Clone)]
/// WebSocket connection settings. Start from [`Config::new`] or [`Config::futures`].
pub struct Config {
    /// WebSocket server URL
    pub url: String,

    /// Maximum number of pending commands (backpressure)
    pub command_queue_size: usize,

    /// Maximum number of buffered events (backpressure)
    pub event_queue_size: usize,

    /// Maximum reconnect attempts (0 = no reconnect)
    pub max_reconnect_attempts: u32,

    /// Base delay between reconnect attempts
    pub reconnect_base_delay: Duration,

    /// Maximum delay cap for exponential back-off
    pub reconnect_max_delay: Duration,

    /// How long to wait for a clean close handshake
    pub close_timeout: Duration,

    /// Time budget for one connection attempt (TCP + TLS + WebSocket handshake)
    pub connect_timeout: Duration,

    /// HTTP proxy (`http://[user:password@]host:port`) to tunnel the
    /// connection through with `CONNECT`. Kept as a [`SensitiveString`]
    /// since it may carry credentials.
    pub proxy: Option<SensitiveString>,

    /// Deadline for the first server ping after connecting; if exceeded, the
    /// connection is assumed dead and a reconnect is scheduled. Spot servers
    /// ping every 20s; the default (30s) leaves room for a late ping.
    pub ping_interval: Duration,

    /// Maximum time to wait for the next ping after we last responded with a
    /// pong before declaring the connection dead. Per Binance Spot docs, the
    /// server disconnects if no pong is received within 60s.
    pub pong_timeout: Duration,

    /// Maximum lifetime of a single websocket connection before a proactive
    /// reconnect. Per Binance Spot docs, a connection is only valid for 24h.
    pub connection_ttl: Duration,

    /// Minimum gap between two messages the client sends (subscriptions,
    /// re-subscriptions after a reconnect, ...), so a burst stays under
    /// Binance's per-connection message limit. Pongs are not delayed.
    pub send_interval: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            url: String::new(),
            command_queue_size: 64,
            event_queue_size: 256,
            max_reconnect_attempts: 5,
            reconnect_base_delay: Duration::from_millis(500),
            reconnect_max_delay: Duration::from_secs(30),
            close_timeout: Duration::from_secs(5),
            connect_timeout: Duration::from_secs(10),
            proxy: None,
            ping_interval: DEFAULT_PING_INTERVAL,
            pong_timeout: DEFAULT_PONG_TIMEOUT,
            connection_ttl: DEFAULT_CONNECTION_TTL,
            send_interval: DEFAULT_SEND_INTERVAL,
        }
    }
}

impl Config {
    /// Config with Spot heartbeat defaults (same as [`Config::spot`]). Use
    /// [`Config::futures`] for USD-M / COIN-M futures streams: with Spot
    /// timings a futures connection is declared dead long before the first
    /// server ping arrives.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Default::default()
        }
    }

    /// Config for Spot and margin streams (`stream.binance.com`).
    pub fn spot(url: impl Into<String>) -> Self {
        Self::new(url)
    }

    /// Config for USD-M and COIN-M futures streams (`fstream.binance.com`,
    /// `dstream.binance.com`), whose server pings only every 3 minutes.
    pub fn futures(url: impl Into<String>) -> Self {
        Self::new(url)
            .ping_interval(FUTURES_PING_INTERVAL)
            .pong_timeout(FUTURES_PONG_TIMEOUT)
    }

    /// Capacity of the command channel.
    pub fn command_queue_size(mut self, n: usize) -> Self {
        self.command_queue_size = n;
        self
    }

    /// Capacity of the event channel; overflow drops data events (see `Event::Lagged`).
    pub fn event_queue_size(mut self, n: usize) -> Self {
        self.event_queue_size = n;
        self
    }

    /// Give up after this many failed attempts in a row.
    pub fn max_reconnect_attempts(mut self, n: u32) -> Self {
        self.max_reconnect_attempts = n;
        self
    }

    /// First reconnect delay; doubled on each failed attempt.
    pub fn reconnect_base_delay(mut self, d: Duration) -> Self {
        self.reconnect_base_delay = d;
        self
    }

    /// Upper bound of the reconnect backoff.
    pub fn reconnect_max_delay(mut self, d: Duration) -> Self {
        self.reconnect_max_delay = d;
        self
    }

    /// How long to wait for the server's close frame on disconnect.
    pub fn close_timeout(mut self, d: Duration) -> Self {
        self.close_timeout = d;
        self
    }

    /// Timeout of one connection attempt (TCP, TLS and handshake).
    pub fn connect_timeout(mut self, d: Duration) -> Self {
        self.connect_timeout = d;
        self
    }

    /// Connect through an HTTP proxy (`CONNECT` tunnel), e.g.
    /// `http://user:password@proxy:8080`.
    pub fn proxy(mut self, url: impl Into<SensitiveString>) -> Self {
        self.proxy = Some(url.into());
        self
    }

    /// Interval of client pings.
    pub fn ping_interval(mut self, d: Duration) -> Self {
        self.ping_interval = d;
        self
    }

    /// How long to wait for a pong before treating the connection as dead.
    pub fn pong_timeout(mut self, d: Duration) -> Self {
        self.pong_timeout = d;
        self
    }

    /// Reconnect proactively after this long (Binance closes connections after 24 h).
    pub fn connection_ttl(mut self, d: Duration) -> Self {
        self.connection_ttl = d;
        self
    }

    /// Minimum gap between two messages the client sends.
    pub fn send_interval(mut self, d: Duration) -> Self {
        self.send_interval = d;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spot_preset_matches_spot_heartbeat() {
        let cfg = Config::spot("wss://example.com");
        assert_eq!(cfg.ping_interval, DEFAULT_PING_INTERVAL);
        assert_eq!(cfg.pong_timeout, DEFAULT_PONG_TIMEOUT);
    }

    #[test]
    fn futures_preset_tolerates_three_minute_pings() {
        let cfg = Config::futures("wss://example.com");
        assert_eq!(cfg.url, "wss://example.com");
        assert!(cfg.ping_interval > Duration::from_mins(3));
        assert!(cfg.pong_timeout > Duration::from_mins(3));
        assert_eq!(cfg.connection_ttl, DEFAULT_CONNECTION_TTL);
    }
}
