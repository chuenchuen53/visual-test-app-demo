use sqlx::postgres::PgPoolOptions;
use std::path::PathBuf;
use visual_test_app_server::config::Config;
use visual_test_app_server::import::{
    ImportError, ImportOptions, ImportReport, import_sets, load_inputs,
};
use visual_test_app_server::storage::ObjectStorage;

const USAGE: &str = "Usage:\n  cargo run -p visual-test-app-server --bin import-screenshots -- [--dry-run] [--skip-existing] <zip-or-directory>...\n\nTemporary importer for legacy screenshot-set folders. Each set must contain metadata.json and sibling <story-id>.png files.";

struct Cli {
    dry_run: bool,
    skip_existing: bool,
    inputs: Vec<PathBuf>,
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("import failed: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    let Some(cli) = parse_args()? else {
        println!("{USAGE}");
        return Ok(());
    };
    let sets = load_inputs(&cli.inputs)?;
    println!(
        "discovered {} screenshot sets in {} input(s)",
        sets.len(),
        cli.inputs.len()
    );

    let config = Config::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(4)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let storage = ObjectStorage::new(&config.supabase);
    let report = import_sets(
        &db,
        &storage,
        &sets,
        ImportOptions {
            dry_run: cli.dry_run,
            skip_existing: cli.skip_existing,
        },
    )
    .await?;
    print_report(&report, cli.dry_run);
    Ok(())
}

fn parse_args() -> Result<Option<Cli>, ImportError> {
    let mut dry_run = false;
    let mut skip_existing = false;
    let mut inputs = Vec::new();
    let mut positional_only = false;
    for argument in std::env::args().skip(1) {
        if positional_only {
            inputs.push(PathBuf::from(argument));
            continue;
        }
        match argument.as_str() {
            "--" => positional_only = true,
            "--dry-run" => dry_run = true,
            "--skip-existing" => skip_existing = true,
            "-h" | "--help" => return Ok(None),
            _ if argument.starts_with('-') => {
                return Err(ImportError::new(format!(
                    "unknown option '{argument}'\n{USAGE}"
                )));
            }
            _ => inputs.push(PathBuf::from(argument)),
        }
    }
    if inputs.is_empty() {
        return Err(ImportError::new(format!(
            "no zip archive or directory input was provided\n{USAGE}"
        )));
    }
    Ok(Some(Cli {
        dry_run,
        skip_existing,
        inputs,
    }))
}

fn print_report(report: &ImportReport, dry_run: bool) {
    for set in &report.sets {
        println!(
            "[{}] {}/{}/{} '{}' — {} stories, {} images, {} bytes",
            set.status.as_str(),
            set.project,
            set.branch,
            set.id,
            set.name,
            set.story_count,
            set.image_count,
            set.byte_count
        );
    }
    if dry_run {
        println!(
            "dry run complete: {} would import, {} skipped existing, {} images, {} bytes; nothing was written",
            report.would_import_sets,
            report.skipped_existing_sets,
            report.affected_images,
            report.affected_bytes
        );
    } else {
        println!(
            "import complete: {} imported, {} skipped existing, {} images, {} bytes",
            report.imported_sets,
            report.skipped_existing_sets,
            report.affected_images,
            report.affected_bytes
        );
    }
}
