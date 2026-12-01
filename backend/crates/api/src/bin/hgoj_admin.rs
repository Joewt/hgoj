use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use hgoj_api::openapi::ApiDoc;
use hgoj_api::security::{hash_password, validate_password_strength};
use hgoj_db::users::{create_user, CreateUserInput};
use hgoj_domain::UserRole;
use std::io::Read;
use std::path::PathBuf;
use utoipa::OpenApi;

#[derive(Parser)]
#[command(name = "hgoj-admin", about = "HGOJ v3 administration CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create an admin user in PostgreSQL
    CreateAdmin {
        #[arg(long)]
        username: String,
        #[arg(long)]
        email: String,
        #[arg(long, default_value = "Administrator")]
        nickname: String,
        /// Pass password via flag (prefer --password-stdin in production)
        #[arg(long)]
        password: Option<String>,
        /// Read password from stdin
        #[arg(long)]
        password_stdin: bool,
    },
    /// Export OpenAPI JSON contract to stdout or a file
    ExportOpenapi {
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::ExportOpenapi { output } => {
            let json = serde_json::to_string_pretty(&ApiDoc::openapi())?;
            if let Some(path) = output {
                std::fs::write(&path, json)?;
                println!("Exported OpenAPI spec to {}", path.display());
            } else {
                println!("{}", json);
            }
            Ok(())
        }
        Commands::CreateAdmin {
            username,
            email,
            nickname,
            password,
            password_stdin,
        } => {
            let pwd = if password_stdin {
                let mut buf = String::new();
                std::io::stdin().read_to_string(&mut buf)?;
                buf.trim().to_string()
            } else if let Some(p) = password {
                p
            } else {
                bail!("Provide either --password-stdin or --password");
            };

            validate_password_strength(&pwd)?;
            let database_url = std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://hgoj:hgoj@127.0.0.1:5432/hgoj".to_string());
            let pool = hgoj_db::connect_pool(&database_url, 4).await?;
            hgoj_db::run_migrations(&pool).await?;

            let hash = hash_password(&pwd)?;
            let user = create_user(
                &pool,
                CreateUserInput {
                    username: &username,
                    email: &email,
                    email_verified: true,
                    password_hash: &hash,
                    nickname: &nickname,
                    school: None,
                    role: UserRole::Admin,
                },
            )
            .await?;

            println!(
                "Created admin user: id={} username={} email={}",
                user.id, user.username, user.email
            );
            Ok(())
        }
    }
}
