use sea_orm_migration::prelude::*;

#[tokio::main]
async fn main() {
    cli::run_cli(kitty_media_server_migration_remote::Migrator).await;
}
