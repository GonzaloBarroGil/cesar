use cesar::shared::manage_users;
use clap::{Parser, Subcommand};
use std::process;

#[derive(Parser)]
#[command(name = "manage_users", about = "CESAR user lifecycle management")]
struct Cli {
    #[arg(
        long,
        env = "DATABASE_URL",
        default_value = "postgres://cesar:cesar_dev@localhost:5432/cesar"
    )]
    db_url: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Create {
        #[arg(short, long)]
        username: String,

        #[arg(short, long, value_parser = parse_role)]
        role: String,

        #[arg(short, long, value_parser = parse_uuid)]
        consorcio_id: Option<uuid::Uuid>,
    },
    List,
    Delete {
        #[arg(short, long)]
        username: String,

        #[arg(short, long, default_value_t = false)]
        force: bool,
    },
    Update {
        #[arg(short, long)]
        username: String,

        #[arg(short, long, value_parser = parse_role)]
        role: Option<String>,

        #[arg(short = 'c', long, value_parser = parse_consorcio_id_optional)]
        consorcio_id: Option<Option<uuid::Uuid>>,

        #[arg(short = 'p', long, default_value_t = false)]
        reset_password: bool,

        #[arg(short = 'w', long)]
        password: Option<String>,

        #[arg(short = 'W', long)]
        password_confirm: Option<String>,
    },
}

fn parse_role(s: &str) -> Result<String, String> {
    let upper = s.trim().to_uppercase();
    match upper.as_str() {
        "ADMIN" | "ACCOUNTANT" => Ok(upper),
        _ => Err(format!("invalid role '{}'. Must be ADMIN or ACCOUNTANT", s)),
    }
}

fn parse_uuid(s: &str) -> Result<uuid::Uuid, String> {
    uuid::Uuid::parse_str(s).map_err(|e| format!("invalid UUID: {e}"))
}

fn parse_consorcio_id_optional(s: &str) -> Result<Option<Option<uuid::Uuid>>, String> {
    if s.is_empty() {
        return Ok(None);
    }
    if s.eq_ignore_ascii_case("none") {
        return Ok(Some(None));
    }
    let id = uuid::Uuid::parse_str(s).map_err(|e| format!("invalid UUID: {e}"))?;
    Ok(Some(Some(id)))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();

    if let Err(e) = run(cli).await {
        eprintln!("Error: {e}");
        process::exit(1);
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    let pool = manage_users::conectar(&cli.db_url).await?;

    match cli.command {
        Command::Create {
            username,
            role,
            consorcio_id,
        } => {
            manage_users::cmd_create(&pool, &username, &role, consorcio_id, None, None).await?;
        }
        Command::List => {
            manage_users::cmd_list(&pool).await?;
        }
        Command::Delete { username, force } => {
            manage_users::cmd_delete(&pool, &username, force).await?;
        }
        Command::Update {
            username,
            role,
            consorcio_id,
            reset_password,
            password,
            password_confirm,
        } => {
            manage_users::cmd_update(
                &pool,
                &username,
                role,
                consorcio_id,
                reset_password,
                password.as_deref(),
                password_confirm.as_deref(),
            )
            .await?;
        }
    }

    Ok(())
}
