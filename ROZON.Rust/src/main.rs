mod bot;
mod commands;
mod config;
mod database;
mod events;
mod models;
mod repositories;
mod services;

use bot::Bot;
use config::Config;
use database::Database;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    let config = Config::new();
    let database = match Database::open(&config.database_path) {
        Ok(database) => database,
        Err(error) => {
            eprintln!("Gagal membuka database: {error}");
            return;
        }
    };
    let bot = Bot::new(config, database);

    let token = match std::env::var("DISCORD_TOKEN") {
        Ok(token) if !token.trim().is_empty() => token,
        _ => {
            eprintln!("DISCORD_TOKEN belum tersedia, isi di file .env");
            return;
        }
    };

    if let Err(error) = bot.start(&token).await {
        eprintln!("Bot berhenti karena error: {error}");
    }
}
