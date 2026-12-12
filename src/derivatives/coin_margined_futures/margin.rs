//! Position arithmetic for COIN-M futures, at a given mark price.
//!
//! A COIN-M position counts contracts, each worth `contract_size` USD
//! (`contractSize` in `exchangeInfo`: 100 for BTC, 10 for other coins), and
//! is margined and settled in its base coin. Binance values positions at the
//! mark price: [`unrealized_pnl`] and [`initial_margin`] give
//! `unRealizedProfit` and the position's initial margin in the coin.
//! [`available_balance_change`] moves an `availableBalance` read over REST
//! along with the mark price, so a balance can stay current between REST
//! snapshots without a request per price tick:
//!
//! ```
//! use binance::derivatives::coin_margined_futures::margin::available_balance_change;
//! use rust_decimal::dec;
//!
//! // Snapshot: 1 BTC available, 200 BTCUSD_PERP contracts (100 USD each)
//! // long at 10x, mark 40000.
//! let available = dec!(1);
//! // The mark moves to 50000: +0.1 BTC unrealized PnL, and the initial
//! // margin falls from 0.05 to 0.04 BTC.
//! let now = available
//!     + available_balance_change(dec!(200), dec!(100), dec!(10), dec!(40000), dec!(50000));
//! assert_eq!(now, dec!(1.11));
//! ```
//!
//! The estimate covers what follows the mark price: unrealized PnL and the
//! initial margin of positions. It does not model the margin of open orders
//! or fees. Read the balance over REST again whenever the account changes (an
//! order, a fill, a transfer, a leverage change) and from time to time.

use rust_decimal::Decimal;

/// The USD value of `position_amt` contracts of `contract_size` USD, signed
/// like `position_amt`.
fn notional(position_amt: Decimal, contract_size: Decimal) -> Decimal {
    position_amt * contract_size
}

/// Unrealized PnL of a position at `mark_price`, in its base coin:
/// `position_amt × contract_size × (1 / entry_price − 1 / mark_price)`.
/// Zero if either price is 0.
///
/// `position_amt` is signed, negative for a short, as `positionAmt` is in
/// `positionRisk` (one-way mode) and `pa` in `ACCOUNT_UPDATE`.
///
/// ```
/// use binance::derivatives::coin_margined_futures::margin::unrealized_pnl;
/// use rust_decimal::dec;
///
/// // 200 contracts of 100 USD long from 40000 to 50000: 0.1 BTC.
/// assert_eq!(unrealized_pnl(dec!(200), dec!(100), dec!(40000), dec!(50000)), dec!(0.1));
/// assert_eq!(unrealized_pnl(dec!(-200), dec!(100), dec!(40000), dec!(50000)), dec!(-0.1));
/// ```
pub fn unrealized_pnl(
    position_amt: Decimal,
    contract_size: Decimal,
    entry_price: Decimal,
    mark_price: Decimal,
) -> Decimal {
    if entry_price.is_zero() || mark_price.is_zero() {
        return Decimal::ZERO;
    }
    notional(position_amt, contract_size) * (Decimal::ONE / entry_price - Decimal::ONE / mark_price)
}

/// Initial margin a position needs at `mark_price` and `leverage`, in its
/// base coin: `|position_amt| × contract_size / (mark_price × leverage)`.
/// Zero for a `mark_price` or `leverage` of 0.
///
/// ```
/// use binance::derivatives::coin_margined_futures::margin::initial_margin;
/// use rust_decimal::dec;
///
/// assert_eq!(initial_margin(dec!(-200), dec!(100), dec!(40000), dec!(10)), dec!(0.05));
/// ```
pub fn initial_margin(
    position_amt: Decimal,
    contract_size: Decimal,
    mark_price: Decimal,
    leverage: Decimal,
) -> Decimal {
    let value = mark_price * leverage;
    if value.is_zero() {
        return Decimal::ZERO;
    }
    notional(position_amt, contract_size).abs() / value
}

/// How a cross-margin position changes its coin's available balance when the
/// mark price moves from `from_mark` to `to_mark`: the change of its
/// unrealized PnL minus the change of its [`initial_margin`], in the coin.
///
/// Sum it over the account's cross positions in one coin and add it to that
/// coin's `availableBalance` read at `from_mark`. An isolated position's PnL
/// stays within its own margin and changes no available balance: leave it
/// out. See the [module documentation](self) for what the estimate does not
/// cover.
///
/// ```
/// use binance::derivatives::coin_margined_futures::margin::available_balance_change;
/// use rust_decimal::dec;
///
/// // A short loses as the price rises, and needs less margin.
/// let change = available_balance_change(dec!(-200), dec!(100), dec!(10), dec!(40000), dec!(50000));
/// assert_eq!(change, dec!(-0.09));
/// ```
pub fn available_balance_change(
    position_amt: Decimal,
    contract_size: Decimal,
    leverage: Decimal,
    from_mark: Decimal,
    to_mark: Decimal,
) -> Decimal {
    let pnl = unrealized_pnl(position_amt, contract_size, from_mark, to_mark);
    let margin = initial_margin(position_amt, contract_size, to_mark, leverage)
        - initial_margin(position_amt, contract_size, from_mark, leverage);
    pnl - margin
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn pnl_follows_the_side_and_is_zero_without_a_price() {
        assert_eq!(
            unrealized_pnl(dec!(200), dec!(100), dec!(40000), dec!(50000)),
            dec!(0.1)
        );
        assert_eq!(
            unrealized_pnl(dec!(-200), dec!(100), dec!(40000), dec!(50000)),
            dec!(-0.1)
        );
        assert_eq!(
            unrealized_pnl(dec!(1), dec!(10), Decimal::ZERO, dec!(100)),
            Decimal::ZERO
        );
    }

    #[test]
    fn zero_leverage_or_price_needs_no_margin() {
        assert_eq!(
            initial_margin(dec!(1), dec!(10), dec!(100), Decimal::ZERO),
            Decimal::ZERO
        );
        assert_eq!(
            initial_margin(dec!(1), dec!(10), Decimal::ZERO, dec!(5)),
            Decimal::ZERO
        );
    }

    #[test]
    fn available_balance_changes_add_up() {
        let change = |from, to| available_balance_change(dec!(-30), dec!(10), dec!(5), from, to);
        let whole = change(dec!(2000), dec!(1600));
        let parts = change(dec!(2000), dec!(1800)) + change(dec!(1800), dec!(1600));
        assert_eq!(whole.round_dp(12), parts.round_dp(12));
        // A short gains as the price falls.
        assert!(whole.is_sign_positive());
    }
}
