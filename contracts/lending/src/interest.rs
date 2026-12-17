use crate::types::Position;

const SECONDS_PER_DAY: i128 = 86_400;
const DAYS_PER_MONTH: i128 = 30;
const BPS_DENOMINATOR: i128 = 10_000;

/// Accrued interest in USD for a position at `now`, using the per-month
/// schedule with the last rate repeating and partial months prorated by day.
pub fn accrued_interest_usd(position: &Position, now: u64) -> i128 {
    let schedule = &position.interest_schedule_bps;
    let len = schedule.len();
    assert!(len > 0, "Interest schedule is empty");

    if now <= position.start_time {
        return 0;
    }

    let elapsed_days = ((now - position.start_time) as i128) / SECONDS_PER_DAY;
    let full_months = elapsed_days / DAYS_PER_MONTH;
    let partial_days = elapsed_days % DAYS_PER_MONTH;
    let last = (len - 1) as i128;
    let price = position.declared_price_usd;

    let mut total: i128 = 0;
    let mut m: i128 = 0;
    while m < full_months {
        let rate = schedule.get_unchecked(m.min(last) as u32) as i128;
        total += price * rate / BPS_DENOMINATOR;
        m += 1;
    }

    let partial_rate = schedule.get_unchecked(full_months.min(last) as u32) as i128;
    total += price * partial_rate / BPS_DENOMINATOR * partial_days / DAYS_PER_MONTH;

    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::PositionStatus;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::{Address, Env, Vec};

    const PRICE: i128 = 10_000_000;
    const START: u64 = 1_000_000;

    fn make_position(env: &Env, schedule: &[u32], price: i128, start_time: u64) -> Position {
        Position {
            id: 1,
            listing_id: 1,
            lender: Address::generate(env),
            borrower: Address::generate(env),
            nft_contract: Address::generate(env),
            token_id: 1,
            declared_price_usd: price,
            collateral_currency: Address::generate(env),
            collateral_amount: 1,
            interest_schedule_bps: Vec::from_slice(env, schedule),
            liquidation_threshold_bps: 0,
            start_time,
            max_duration_secs: 0,
            status: PositionStatus::Active,
        }
    }

    fn seconds(days: u64) -> u64 {
        days * 86_400
    }

    #[test]
    fn partial_first_month() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000], PRICE, START);

        // 15 days at 5% per month = 2.5% of price.
        assert_eq!(
            accrued_interest_usd(&position, START + seconds(15)),
            250_000
        );
    }

    #[test]
    fn full_first_month() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000], PRICE, START);

        assert_eq!(
            accrued_interest_usd(&position, START + seconds(30)),
            500_000
        );
    }

    #[test]
    fn second_month_rate_kicks_in() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000, 1_500], PRICE, START);

        // One full month at 5% plus 15 days at 10%.
        assert_eq!(
            accrued_interest_usd(&position, START + seconds(45)),
            1_000_000
        );
    }

    #[test]
    fn last_rate_repeats() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000], PRICE, START);

        // Months 1, 2 and 3 accrue 5%, 10%, 10%; 10 days at 10% follow.
        assert_eq!(
            accrued_interest_usd(&position, START + seconds(100)),
            2_833_333
        );
    }

    #[test]
    fn elapsed_zero_returns_zero() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000], PRICE, START);

        assert_eq!(accrued_interest_usd(&position, START), 0);
    }

    #[test]
    fn now_before_start_returns_zero() {
        let env = Env::default();
        let position = make_position(&env, &[500, 1_000], PRICE, START);

        assert_eq!(accrued_interest_usd(&position, START - 1), 0);
    }

    #[test]
    #[should_panic(expected = "Interest schedule is empty")]
    fn empty_schedule_panics() {
        let env = Env::default();
        let position = make_position(&env, &[], PRICE, START);

        accrued_interest_usd(&position, START + seconds(30));
    }
}
