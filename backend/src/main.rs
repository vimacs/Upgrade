#[tokio::main]
async fn main() -> anyhow::Result<()> {
    upgrade_backend::run().await
}
