use std::net::SocketAddr;
use upn::api::create_router;
use upn::orchestrator::PaymentOrchestrator;
use upn::storage::Database;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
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
