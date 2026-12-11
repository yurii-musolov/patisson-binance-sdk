//! Position arithmetic for USDⓈ-M futures, at a given mark price.
//!
//! Binance values positions at the mark price: [`unrealized_pnl`] and
//! [`initial_margin`] reproduce `unRealizedProfit` and
//! `positionInitialMargin` of `GET /fapi/v3/positionRisk`.
//! [`available_balance_change`] moves an `availableBalance` read over REST
//! along with the mark price, so a balance can stay current between REST
//! snapshots without a request per price tick:
//!
//! ```
//! use binance::derivatives::usds_margined_futures::margin::available_balance_change;
//! use rust_decimal::dec;
//!
//! // Snapshot: 1000 USDT available, a 0.5 BTC long at 20x, mark 60000.
//! let available = dec!(1000);
//! // The mark moves to 60100: +50 unrealized PnL, +2.5 initial margin.
//! let now = available + available_balance_change(dec!(0.5), 20, dec!(60000), dec!(60100));
//! assert_eq!(now, dec!(1047.5));
//! ```
//!
//! The estimate covers what follows the mark price: unrealized PnL and the
//! initial margin of positions. It does not model the margin of open orders
//! (which Binance also adjusts by the order's loss against the mark price),
//! fees, or the collateral haircuts of the multi-assets mode. Read the
//! balance over REST again whenever the account changes (an order, a fill, a
//! transfer, a leverage change) and from time to time.

use rust_decimal::Decimal;

/// Unrealized PnL of a position at `mark_price`, in its margin asset:
/// `position_amt × (mark_price − entry_price)`.
///
/// `position_amt` is signed, negative for a short, as `positionAmt` is in
/// `positionRisk` (one-way mode) and `pa` in `ACCOUNT_UPDATE`.
///
/// ```
/// use binance::derivatives::usds_margined_futures::margin::unrealized_pnl;
/// use rust_decimal::dec;
///
/// assert_eq!(unrealized_pnl(dec!(0.5), dec!(60000), dec!(61000)), dec!(500));
/// assert_eq!(unrealized_pnl(dec!(-0.5), dec!(60000), dec!(61000)), dec!(-500));
/// ```
pub fn unrealized_pnl(position_amt: Decimal, entry_price: Decimal, mark_price: Decimal) -> Decimal {
    position_amt * (mark_price - entry_price)
}

/// Initial margin a position needs at `mark_price` and `leverage`:
/// `|position_amt| × mark_price / leverage`. Zero for a `leverage` of 0,
/// which Binance never reports.
///
/// ```
/// use binance::derivatives::usds_margined_futures::margin::initial_margin;
/// use rust_decimal::dec;
///
/// assert_eq!(initial_margin(dec!(-0.5), dec!(60000), 20), dec!(1500));
/// ```
pub fn initial_margin(position_amt: Decimal, mark_price: Decimal, leverage: u8) -> Decimal {
    if leverage == 0 {
        return Decimal::ZERO;
    }
    position_amt.abs() * mark_price / Decimal::from(leverage)
}

/// How a cross-margin position changes its margin asset's available balance
/// when the mark price moves from `from_mark` to `to_mark`: the change of its
/// unrealized PnL minus the change of its [`initial_margin`].
///
/// Sum it over the account's cross positions in one margin asset and add it
/// to that asset's `availableBalance` read at `from_mark`. An isolated
/// position's PnL stays within its own margin and changes no available
/// balance: leave it out. See the [module documentation](self) for what the
/// estimate does not cover.
///
/// ```
/// use binance::derivatives::usds_margined_futures::margin::available_balance_change;
/// use rust_decimal::dec;
///
/// // A short gains as the price falls, and needs less margin.
/// assert_eq!(
///     available_balance_change(dec!(-1), 10, dec!(3000), dec!(2900)),
///     dec!(110)
/// );
/// ```
pub fn available_balance_change(
    position_amt: Decimal,
    leverage: u8,
    from_mark: Decimal,
    to_mark: Decimal,
) -> Decimal {
    let pnl = position_amt * (to_mark - from_mark);
    let margin = initial_margin(position_amt, to_mark, leverage)
        - initial_margin(position_amt, from_mark, leverage);
    pnl - margin
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn pnl_follows_the_side() {
        assert_eq!(unrealized_pnl(dec!(2), dec!(100), dec!(110)), dec!(20));
        assert_eq!(unrealized_pnl(dec!(-2), dec!(100), dec!(110)), dec!(-20));
        assert_eq!(unrealized_pnl(dec!(0), dec!(100), dec!(110)), dec!(0));
    }

    #[test]
    fn pnl_matches_the_position_risk_example() {
        // `positionRisk` specification example (binance-connector-rust
        // 5ff71b4): ADAUSDT, 30 long, entry 0.385, mark 0.41047590.
        assert_eq!(
            unrealized_pnl(dec!(30), dec!(0.385), dec!(0.41047590)),
            dec!(0.76427700)
        );
    }

    #[test]
    fn initial_margin_matches_the_position_risk_example() {
        // Same example: notional 12.31427700, positionInitialMargin
        // 0.61571385, i.e. leverage 20.
        assert_eq!(
            initial_margin(dec!(30), dec!(0.41047590), 20),
            dec!(0.61571385)
        );
    }

    #[test]
    fn zero_leverage_needs_no_margin() {
        assert_eq!(initial_margin(dec!(1), dec!(100), 0), Decimal::ZERO);
    }

    #[test]
    fn available_balance_change_is_pnl_change_minus_margin_change() {
        // Long 0.5 at 20x, mark 60000 -> 59000: -500 PnL, -25 margin.
        assert_eq!(
            available_balance_change(dec!(0.5), 20, dec!(60000), dec!(59000)),
            dec!(-475)
        );
        // No move, no change.
        assert_eq!(
            available_balance_change(dec!(0.5), 20, dec!(60000), dec!(60000)),
            Decimal::ZERO
        );
    }

    #[test]
    fn available_balance_change_is_independent_of_the_entry_price() {
        // Moving the mark twice adds up to moving it once.
        let first = available_balance_change(dec!(-3), 5, dec!(100), dec!(104));
        let second = available_balance_change(dec!(-3), 5, dec!(104), dec!(97));
        assert_eq!(
            first + second,
            available_balance_change(dec!(-3), 5, dec!(100), dec!(97))
        );
    }
}
