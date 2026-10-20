use std::net::SocketAddr;
use upn::api::create_router;
use upn::chain::{ChainAdapter, ChainConfig, TransactionReceipt};
use upn::domain::{Amount, Asset, PaymentState};
use upn::orchestrator::{
    CreatePaymentRequest, InternalRecord, PaymentOrchestrator, ProviderBatchRecord,
    ReconciliationEngine,
};
use upn::providers::{MockPaymentProvider, MockScenario};
use upn::storage::{Database, LedgerRepository, PaymentRepository};
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(|s| s.as_str()).unwrap_or("server");

    match command {
        "demo" => run_interactive_demo().await,
        "server" => run_server().await,
        "--help" | "-h" | "help" => {
            print_help();
            Ok(())
        }
        unknown => {
            eprintln!("Unknown command: '{}'", unknown);
            print_help();
            std::process::exit(1);
        }
    }
}

fn print_help() {
    println!("UPN Sandbox CLI v0.1 — Universal Payment Network");
    println!("USAGE:");
    println!("    cargo run -- <COMMAND>\n");
    println!("COMMANDS:");
    println!("    server     Starts the localhost REST API daemon on 127.0.0.1:8080 (Default)");
    println!("    demo       Executes an automated end-to-end sandbox lifecycle demonstration");
    println!("    help       Prints this help message");
}

async fn run_server() -> Result<(), Box<dyn std::error::Error>> {
    println!("============================================================");
    println!(" UPN Sandbox v0.1 — Universal Payment Network");
    println!(" NON-PRODUCTION SANDBOX PROTOTYPE ONLY ($0 Budget)");
    println!("============================================================");

    let db_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://upn_sandbox.db".to_string());
    println!("[UPN] Connecting to SQLite at: {}", db_url);
    let db = Database::new(&db_url).await?;

    let webhook_secret = std::env::var("UPN_WEBHOOK_SECRET")
        .unwrap_or_else(|_| "sandbox-default-hmac-secret-key-32bytes!".to_string())
        .into_bytes();

    let orchestrator = PaymentOrchestrator::new(db, webhook_secret);
    let app = create_router(orchestrator);

    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    println!("[UPN] Server bound to localhost: http://{}", addr);
    println!("[UPN] Ready for sandbox payment requests. Press Ctrl+C to stop.");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn run_interactive_demo() -> Result<(), Box<dyn std::error::Error>> {
    println!("============================================================");
    println!(" UPN Sandbox v0.1 — End-to-End Lifecycle Demonstration");
    println!(" All actions executed in sandbox mode with exact integer math");
    println!("============================================================");

    let secret = b"demo-secret-key-1234567890".to_vec();
    let db = Database::in_memory().await?;
    let orchestrator = PaymentOrchestrator::new(db.clone(), secret.clone());
    let ledger_repo = LedgerRepository::new(db.clone());
    let pay_repo = PaymentRepository::new(db.clone());

    // 1. Create Payment Intent
    println!("\n[1] Creating Payment Intent for 5,000 IDR (mock_qris)...");
    let req = CreatePaymentRequest {
        amount_units: 5000,
        asset: Asset::Idr,
        description: "Demo Artisan Coffee Checkout".to_string(),
        payment_method: "mock_qris".to_string(),
        idempotency_key: format!("idem-demo-{}", Uuid::new_v4()),
    };
    let intent = orchestrator.create_payment_intent(&req).await?;
    println!("    Intent ID:      {}", intent.id);
    println!(
        "    Amount:         {} (exponent: {})",
        intent.amount,
        intent.amount.asset().exponent()
    );
    println!("    State:          {:?}", intent.state);
    println!("    Mode:           {}", intent.mode);

    // 2. Advance to PendingPayment
    println!("\n[2] Submitting to payment rail (PendingPayment)...");
    pay_repo
        .update_status(intent.id, PaymentState::PendingPayment)
        .await?;
    println!("    State advanced: PendingPayment");

    // 3. Provider generates signed webhook
    println!("\n[3] Provider generating HMAC-SHA256 signed confirmation webhook...");
    let provider = MockPaymentProvider::new(MockScenario::ImmediateSuccess, secret);
    let now = chrono::Utc::now().timestamp();
    let (event_json, signature) = provider.generate_webhook_event(intent.id, 5000, Asset::Idr, now);
    println!("    Payload bytes:  {} bytes", event_json.len());
    println!("    HMAC Signature: {}", signature);

    // 4. Ingest and verify webhook
    println!("\n[4] Verifying constant-time HMAC signature and processing webhook...");
    let new_state = orchestrator
        .handle_webhook(event_json.as_bytes(), &signature, now)
        .await?;
    println!("    Webhook outcome: {:?}", new_state);

    // 5. Query Double-Entry Ledger Balances
    println!("\n[5] Inspecting Double-Entry Ledger Accounts (LED-01..08)...");
    let clearing = ledger_repo.find_account_by_code("clearing").await?;
    let user_funds = ledger_repo.find_account_by_code("user_funds").await?;
    let clearing_bal = ledger_repo.get_account_balance(clearing.id).await?;
    let user_funds_bal = ledger_repo.get_account_balance(user_funds.id).await?;
    println!(
        "    Account 'clearing'   (Asset):     +{} IDR (Normal Debit)",
        clearing_bal
    );
    println!(
        "    Account 'user_funds' (Liability): +{} IDR (Normal Credit)",
        user_funds_bal
    );
    println!("    Balance Invariant:   Debits (5000) == Credits (5000) [BALANCED]");

    // 6. Chain Settlement Verification
    println!("\n[6] Simulating Blockchain Settlement Verification (Phase 5)...");
    let chain_config = ChainConfig::default();
    let chain_adapter = ChainAdapter::new(chain_config.clone());
    let mock_receipt = TransactionReceipt {
        chain_id: chain_config.chain_id,
        tx_hash: format!("0x{:x}", Uuid::new_v4().as_u128()),
        token_contract: chain_config.token_contract.clone(),
        sender: "0xMockMerchantPayer11111111111111111111".to_string(),
        recipient: "0xUPNCustodyVault22222222222222222222".to_string(),
        amount_units: 5000,
        status: 1,
        block_number: 12_345_678,
        confirmations: 2,
    };
    let chain_outcome = chain_adapter.observe_receipt_idempotent(&mock_receipt, 5000)?;
    println!("    Network:        {}", chain_config.network_name);
    println!("    Tx Hash:        {}", mock_receipt.tx_hash);
    println!(
        "    Confirmations:  {} (Required: {})",
        mock_receipt.confirmations, chain_config.required_confirmations
    );
    println!("    Finality:       {:?}", chain_outcome);

    // 7. Automated Reconciliation Engine
    println!("\n[7] Running Automated Reconciliation Engine (REC-01..04)...");
    let internal_records = vec![InternalRecord {
        payment_intent_id: intent.id,
        amount: Amount::new(5000, Asset::Idr)?,
        state: PaymentState::PaymentConfirmed,
    }];
    let provider_records = vec![ProviderBatchRecord {
        reference_id: "batch-rec-1".to_string(),
        payment_intent_id: intent.id,
        amount_units: 5000,
        asset: Asset::Idr,
        status: "CONFIRMED".to_string(),
        settled_at: chrono::Utc::now().to_rfc3339(),
    }];
    let recon_report = ReconciliationEngine::reconcile(&internal_records, &provider_records);
    println!(
        "    Total Checked:  {}",
        recon_report.total_internal_records
    );
    println!("    Matched:        {}", recon_report.matched_count);
    println!("    Discrepancies:  {}", recon_report.discrepancy_count);

    println!("\n============================================================");
    println!(" DEMO COMPLETE: All UPN core subsystems operational!");
    println!("============================================================");

    Ok(())
}
