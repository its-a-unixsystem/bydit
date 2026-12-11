use clap::Parser;
use std::error::Error;

mod config;
use config::load_config;

mod reddit_client;

mod reddit_ops;
use reddit_ops::{connect_reddit, fetch_user_items};

mod actions;
use actions::{handle_csv_export, handle_print_to_console, write_json, Mutation};

mod cli;
use cli::Cli;

mod models;
mod review;
mod utils;
use utils::parse_age_to_timestamp;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    let action = Mutation::from_flags(cli.overwrite.as_deref(), cli.delete);
    if cli.interactive {
        review::require_terminal()?;
    }

    let config = load_config("config.toml", cli.debug)?;

    let reddit = connect_reddit(&config, cli.debug).await?;

    if !cli.ids.is_empty() {
        let action = action.expect("clap requires --overwrite or --delete with --ids");
        return action
            .apply(&reddit, cli.ids.iter().map(|id| (id.as_str(), None)), cli.debug)
            .await;
    }

    let authenticated_username = &reddit.username;
    if cli.debug { eprintln!("Successfully logged in and using username: {}", authenticated_username); }

    // Fetch additional account metadata using the me() endpoint
    let me_data = reddit.me().await.map_err(|e| {
        if cli.debug {
            eprintln!("\nFailed to fetch your user data (me()): {}", e);
        }
        e
    })?;
    if cli.debug { eprintln!("Successfully retrieved account metadata (Reddit ID: {}) for user: {}", me_data.id, authenticated_username); }

    // Determine what to fetch
    let fetch_posts = cli.item_type.as_ref().map_or(true, |t| t.eq_ignore_ascii_case("post") || t.eq_ignore_ascii_case("posts") || t.eq_ignore_ascii_case("both"));
    let fetch_comments = cli.item_type.as_ref().map_or(true, |t| t.eq_ignore_ascii_case("comment") || t.eq_ignore_ascii_case("comments") || t.eq_ignore_ascii_case("both"));

    if cli.debug {
        let mut fetching_what = Vec::new();
        if fetch_posts { fetching_what.push("posts"); }
        if fetch_comments { fetching_what.push("comments"); }

        if fetching_what.is_empty() {
            // This case should ideally not be reached if item_type defaults or is "both"
            eprintln!("\nNot fetching any specific item types based on current filters.");
        } else {
            eprintln!("\nPreparing to fetch your {}...", fetching_what.join(" and "));
        }
    }

    // Parse age filters
    let min_age_timestamp = if let Some(ref min_age_str) = cli.min_age {
        match parse_age_to_timestamp(min_age_str) {
            Ok(ts) => {
                if cli.debug {
                    eprintln!("Parsed --min-age '{}' to timestamp: {}", min_age_str, ts);
                }
                Some(ts)
            }
            Err(e) => {
                eprintln!("Error parsing --min-age: {}", e);
                return Err(e);
            }
        }
    } else {
        None
    };

    let max_age_timestamp = if let Some(ref max_age_str) = cli.max_age {
        match parse_age_to_timestamp(max_age_str) {
            Ok(ts) => {
                if cli.debug {
                    eprintln!("Parsed --max-age '{}' to timestamp: {}", max_age_str, ts);
                }
                Some(ts)
            }
            Err(e) => {
                eprintln!("Error parsing --max-age: {}", e);
                return Err(e);
            }
        }
    } else {
        None
    };

    // Fetch items
    let mut all_items = fetch_user_items(
        &reddit,
        authenticated_username,
        fetch_posts,
        fetch_comments,
        cli.subreddit.as_ref(),
        cli.exclude_subreddit.as_ref(),
        cli.score,
        cli.max_score,
        min_age_timestamp,
        max_age_timestamp,
        cli.post_title.as_ref(),
        cli.debug,
    )
    .await?;

    // Sort all items by creation date (newest first)
    all_items.sort_by(|a, b| b.created_utc.partial_cmp(&a.created_utc).unwrap_or(std::cmp::Ordering::Equal));

    if cli.interactive {
        if all_items.is_empty() {
            eprintln!("No items matched. Nothing changed.");
        } else if let (Some(selected), Some(action)) = (review::select(&all_items, action)?, action) {
            action
                .apply(
                    &reddit,
                    selected.into_iter().map(|i| (all_items[i].id.as_str(), None)),
                    cli.debug,
                )
                .await?;
        }
        return Ok(());
    }

    if let Some(action) = action {
        action
            .apply(
                &reddit,
                all_items.iter_mut().map(|item| (item.id.as_str(), Some(&mut item.content))),
                cli.debug,
            )
            .await?;
    }

    if cli.delete {
        return Ok(());
    }
    if cli.json {
        write_json(&all_items)?;
    } else if let Some(csv_file_path) = &cli.csv {
        if all_items.is_empty() {
            if cli.debug {
                eprintln!("No items to export to CSV based on current filters.");
            }
        } else {
            handle_csv_export(&all_items, csv_file_path, cli.debug)?;
        }
    } else {
        handle_print_to_console(&all_items, cli.debug);
        if cli.debug { eprintln!("\nFinished processing and printing data."); }
    }

    if cli.debug { eprintln!("\nApplication finished."); }
    Ok(())
}
