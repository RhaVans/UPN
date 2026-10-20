#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use upn::domain::{Amount, Asset, DomainError, PaymentIntent, PaymentState, Rate};

#[test]
fn test_t_pay_02_amount_validation_and_checked_math() {
    // 1. Positive amount valid
    let amount_idr = Amount::new(5000, Asset::Idr).expect("valid positive amount");
    assert_eq!(amount_idr.units(), 5000);
    assert_eq!(amount_idr.asset(), Asset::Idr);

    // 2. Zero amount strictly rejected (DOM-09)
    let zero_res = Amount::new(0, Asset::Idr);
    assert!(matches!(zero_res, Err(DomainError::InvalidAmount(_))));

    // 3. Checked addition with same asset succeeds
    let add_res = amount_idr
        .checked_add(&Amount::new(2500, Asset::Idr).unwrap())
        .expect("addition ok");
    assert_eq!(add_res.units(), 7500);

    // 4. Cross-asset addition strictly rejected (DOM-06)
    let amount_usd = Amount::new(100, Asset::Usd).unwrap();
    let mismatch_res = amount_idr.checked_add(&amount_usd);
    assert!(matches!(
        mismatch_res,
        Err(DomainError::AssetMismatch {
            expected: Asset::Idr,
            found: Asset::Usd
        })
    ));

    // 5. Overflow arithmetic returns typed error, never wraps or panics (DOM-04)
    let max_amount = Amount::new(u128::MAX, Asset::Idr).unwrap();
    let overflow_res = max_amount.checked_add(&Amount::new(1, Asset::Idr).unwrap());
    assert_eq!(overflow_res, Err(DomainError::Overflow));

    // 6. Underflow arithmetic returns typed error (DOM-04)
    let small_amount = Amount::new(10, Asset::Idr).unwrap();
    let underflow_res = small_amount.checked_sub(&Amount::new(20, Asset::Idr).unwrap());
    assert_eq!(underflow_res, Err(DomainError::Overflow));
}

#[test]
fn test_exact_rate_conversion() {
    // Exact rational rate: 1 USD = 15,000 IDR (DOM-08)
    let rate = Rate::new(15000, 1).expect("valid rate");
    let usd = Amount::new(10, Asset::Usd).unwrap(); // 10 USD cents (0.10 USD)
    let idr = usd
        .convert_with_rate(Asset::Idr, &rate)
        .expect("conversion ok");
    assert_eq!(idr.units(), 150000); // 10 * 15000 = 150,000 IDR
    assert_eq!(idr.asset(), Asset::Idr);

    // Zero denominator rejected
    let invalid_rate = Rate::new(1, 0);
    assert!(matches!(invalid_rate, Err(DomainError::InvalidRate(_))));
}

#[test]
fn test_t_pay_06_exhaustive_10x10_state_transition_matrix() {
    let all_states = [
        PaymentState::Created,
        PaymentState::PendingPayment,
        PaymentState::PaymentConfirmed,
        PaymentState::SettlementPending,
        PaymentState::SettlementSubmitted,
        PaymentState::Settled,
        PaymentState::Failed,
        PaymentState::Expired,
        PaymentState::Cancelled,
        PaymentState::RequiresReview,
    ];

    let mut allowed_count = 0;
    let mut rejected_count = 0;

    for &from in &all_states {
        for &to in &all_states {
            let permitted = PaymentState::can_transition(from, to);
            let result = PaymentState::transition(from, to);

            if permitted {
                allowed_count += 1;
                assert_eq!(
                    result,
                    Ok(to),
                    "Expected allowed transition from {:?} to {:?}",
                    from,
                    to
                );
            } else {
                rejected_count += 1;
                if from.is_terminal() {
                    assert_eq!(
                        result,
                        Err(DomainError::TerminalState(from)),
                        "Expected TerminalState error from {:?} to {:?}",
                        from,
                        to
                    );
                } else {
                    assert_eq!(
                        result,
                        Err(DomainError::InvalidTransition { from, to }),
                        "Expected InvalidTransition error from {:?} to {:?}",
                        from,
                        to
                    );
                }
            }
        }
    }

    // Verify matrix partition: 10 * 10 = 100 pairs total
    assert_eq!(allowed_count + rejected_count, 100);

    // From §9.2:
    // Created -> 3 (PendingPayment, Cancelled, Expired)
    // PendingPayment -> 5 (PaymentConfirmed, Failed, Expired, Cancelled, RequiresReview)
    // PaymentConfirmed -> 1 (SettlementPending)
    // SettlementPending -> 3 (SettlementSubmitted, Failed, RequiresReview)
    // SettlementSubmitted -> 3 (Settled, Failed, RequiresReview)
    // Settled -> 0
    // Failed -> 0
    // Expired -> 0
    // Cancelled -> 0
    // RequiresReview -> 0
    // Total allowed = 3 + 5 + 1 + 3 + 3 = 15 allowed transitions. Total rejected = 85.
    assert_eq!(
        allowed_count, 15,
        "Expected exactly 15 valid transitions per §9.2 table"
    );
    assert_eq!(
        rejected_count, 85,
        "Expected exactly 85 rejected transitions per §9.2 table"
    );
}

#[test]
fn test_t_pay_07_expiry_and_cancellation_rules() {
    // 1. Cancellation from Created is allowed
    assert!(PaymentState::can_transition(
        PaymentState::Created,
        PaymentState::Cancelled
    ));
    // 2. Cancellation from PendingPayment is allowed
    assert!(PaymentState::can_transition(
        PaymentState::PendingPayment,
        PaymentState::Cancelled
    ));
    // 3. Cancellation from PaymentConfirmed is NOT allowed
    assert!(!PaymentState::can_transition(
        PaymentState::PaymentConfirmed,
        PaymentState::Cancelled
    ));
    // 4. Cancellation from Settled is NOT allowed
    assert!(!PaymentState::can_transition(
        PaymentState::Settled,
        PaymentState::Cancelled
    ));

    // 5. Expiry from Created is allowed
    assert!(PaymentState::can_transition(
        PaymentState::Created,
        PaymentState::Expired
    ));
    // 6. Expiry from PendingPayment is allowed
    assert!(PaymentState::can_transition(
        PaymentState::PendingPayment,
        PaymentState::Expired
    ));
    // 7. Expiry from PaymentConfirmed is NOT allowed
    assert!(!PaymentState::can_transition(
        PaymentState::PaymentConfirmed,
        PaymentState::Expired
    ));
}

#[test]
fn test_payment_intent_lifecycle() {
    let amount = Amount::new(5000, Asset::Idr).unwrap();
    let mut intent = PaymentIntent::new(
        amount,
        "UPN sandbox demonstration".to_string(),
        "mock_qris".to_string(),
        Asset::TestToken,
        "sandbox".to_string(),
        Some("idemp-key-123".to_string()),
    )
    .expect("intent creation succeeds");

    assert_eq!(intent.state, PaymentState::Created);

    // Step 1: Created -> PendingPayment
    intent
        .transition_to(PaymentState::PendingPayment)
        .expect("transition to pending_payment");
    assert_eq!(intent.state, PaymentState::PendingPayment);

    // Step 2: PendingPayment -> PaymentConfirmed
    intent
        .transition_to(PaymentState::PaymentConfirmed)
        .expect("transition to payment_confirmed");
    assert_eq!(intent.state, PaymentState::PaymentConfirmed);

    // Step 3: PaymentConfirmed -> SettlementPending
    intent
        .transition_to(PaymentState::SettlementPending)
        .expect("transition to settlement_pending");
    assert_eq!(intent.state, PaymentState::SettlementPending);

    // Step 4: SettlementPending -> SettlementSubmitted
    intent
        .transition_to(PaymentState::SettlementSubmitted)
        .expect("transition to settlement_submitted");
    assert_eq!(intent.state, PaymentState::SettlementSubmitted);

    // Step 5: SettlementSubmitted -> Settled
    intent
        .transition_to(PaymentState::Settled)
        .expect("transition to settled");
    assert_eq!(intent.state, PaymentState::Settled);

    // Attempt transition from terminal state fails
    let terminal_err = intent.transition_to(PaymentState::PendingPayment);
    assert_eq!(
        terminal_err,
        Err(DomainError::TerminalState(PaymentState::Settled))
    );
}

#[test]
fn test_mode_sandbox_enforcement() {
    let amount = Amount::new(5000, Asset::Idr).unwrap();
    let invalid_mode_intent = PaymentIntent::new(
        amount,
        "Demo".to_string(),
        "mock_qris".to_string(),
        Asset::TestToken,
        "live".to_string(), // non-sandbox mode must be rejected (SCP-03)
        None,
    );
    assert!(matches!(
        invalid_mode_intent,
        Err(DomainError::ValidationError(_))
    ));
}
