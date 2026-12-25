#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv::dotenv().ok();
    telemetry::init("chat")?;
    let result = chat_features::config::composition::application().await;
    if result.is_err() {
        telemetry::startup_failed("chat");
        return Err(std::io::Error::other("Chat 啟動失敗").into());
    }
    result
}
