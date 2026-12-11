use clap::{ArgGroup, Parser};

#[derive(Parser, Debug)]
#[clap(author, version, about, long_about = None, allow_negative_numbers = true)]
#[command(group(ArgGroup::new("mutations").args(["delete", "overwrite_text"]).multiple(true)))]
pub struct Cli {
    #[clap(short, long, value_parser, help = "Filter by subreddit(s). Comma-separated list: --subreddit one,two,three")]
    pub subreddit: Option<String>,

    #[clap(short = 'x', long, value_parser, help = "Exclude subreddit(s). Comma-separated list: --exclude-subreddit one,two,three")]
    pub exclude_subreddit: Option<String>,

    #[clap(short = 'm', long = "min-score", value_parser, name = "min_score")]
    pub score: Option<i32>,

    #[clap(short = 'M', long, value_parser, name = "max_score")]
    pub max_score: Option<i32>,

    #[clap(short, long, value_parser)] // Long flag will be --item-type
    pub item_type: Option<String>,

    #[clap(long, help = "Enable debug mode for verbose output")]
    pub debug: bool,

    #[clap(short, long, help = "Delete items from Reddit")]
    pub delete: bool,

    #[clap(long, value_parser, name = "overwrite_text", help = "Replace item text before deletion if both actions are set")]
    pub overwrite: Option<String>,

    #[clap(short = 'I', long, conflicts_with = "csv", help = "Review and select items in a terminal before making changes")]
    pub interactive: bool,

    #[clap(long, conflicts_with_all = ["interactive", "csv", "mutations"], help = "List items as JSON with their full Reddit IDs")]
    pub json: bool,

    #[clap(long, value_delimiter = ',', value_parser = reddit_id, requires = "mutations", conflicts_with_all = [
        "interactive", "csv", "item_type", "subreddit", "exclude_subreddit", "min_score", "max_score",
        "min_age", "max_age", "post_title",
    ], help = "Change only these full Reddit IDs (comma-separated, no listing request)")]
    pub ids: Vec<String>,

    #[clap(long, value_parser, help = "Export items to a CSV file at the specified path")]
    pub csv: Option<String>,

    #[clap(long, value_parser, help = "Minimum age of items (e.g., '1 week', '2 years', or '2024-01-15')")]
    pub min_age: Option<String>,

    #[clap(long, value_parser, help = "Maximum age of items (e.g., '1 week', '2 years', or '2024-01-15')")]
    pub max_age: Option<String>,

    #[clap(short = 'p', long, value_parser, help = "Filter comments by post title (case-insensitive substring match)")]
    pub post_title: Option<String>,
}

fn reddit_id(value: &str) -> Result<String, &'static str> {
    let value = value.trim();
    let id = value.strip_prefix("t1_").or_else(|| value.strip_prefix("t3_"));
    if id.is_some_and(|id| {
        !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    }) {
        Ok(value.to_owned())
    } else {
        Err("Use a full Reddit ID, such as t1_abc or t3_xyz.")
    }
}
