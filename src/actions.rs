use std::collections::HashSet;
use std::error::Error;
use std::io::{self, BufWriter, Write};

use crate::models::UnifiedItem;
use crate::reddit_client::{RateLimited, RedditClient};
use crate::utils::escape_csv_field;

#[derive(Clone, Copy)]
pub enum Mutation<'a> {
    Overwrite(&'a str),
    Delete,
    OverwriteThenDelete(&'a str),
}

impl<'a> Mutation<'a> {
    pub fn from_flags(overwrite: Option<&'a str>, delete: bool) -> Option<Self> {
        match (overwrite, delete) {
            (Some(text), true) => Some(Self::OverwriteThenDelete(text)),
            (Some(text), false) => Some(Self::Overwrite(text)),
            (None, true) => Some(Self::Delete),
            (None, false) => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overwrite(_) => "Overwrite",
            Self::Delete => "Delete",
            Self::OverwriteThenDelete(_) => "Overwrite then delete",
        }
    }

    pub fn replacement(self) -> Option<&'a str> {
        match self {
            Self::Overwrite(text) | Self::OverwriteThenDelete(text) => Some(text),
            Self::Delete => None,
        }
    }

    pub async fn apply<'item>(
        self,
        reddit: &RedditClient,
        targets: impl IntoIterator<Item = (&'item str, Option<&'item mut String>)>,
        debug: bool,
    ) -> Result<(), Box<dyn Error>> {
        let mut seen = HashSet::new();
        let (mut overwritten, mut deleted, mut failed) = (0, 0, 0);

        for (id, content) in targets {
            if !seen.insert(id) {
                continue;
            }
            if let Some(text) = self.replacement() {
                if debug {
                    eprintln!("Overwriting {id}...");
                }
                if let Err(error) = reddit.edit(text, id).await {
                    eprintln!("Failed to overwrite {id}: {error}");
                    failed += 1;
                    if error.is::<RateLimited>() {
                        eprintln!("Stopped the batch because Reddit is still rate limiting writes.");
                        break;
                    }
                    continue;
                }
                overwritten += 1;
                if let (Self::Overwrite(_), Some(content)) = (self, content) {
                    content.clear();
                    content.push_str(text);
                }
            }
            if matches!(self, Self::Delete | Self::OverwriteThenDelete(_)) {
                if debug {
                    eprintln!("Deleting {id}...");
                }
                match reddit.delete(id).await {
                    Ok(()) => deleted += 1,
                    Err(error) => {
                        eprintln!("Failed to delete {id}: {error}");
                        failed += 1;
                        if error.is::<RateLimited>() {
                            eprintln!("Stopped the batch because Reddit is still rate limiting writes.");
                            break;
                        }
                    }
                }
            }
        }

        if seen.is_empty() {
            eprintln!("No items matched. Nothing changed.");
        } else {
            eprintln!("Overwritten: {overwritten}. Deleted: {deleted}. Failed: {failed}.");
        }
        if failed > 0 {
            return Err(format!("{} did not finish for {failed} item(s).", self.label()).into());
        }
        Ok(())
    }
}

pub fn write_json(items: &[UnifiedItem]) -> Result<(), Box<dyn Error>> {
    let mut writer = BufWriter::new(io::stdout().lock());
    serde_json::to_writer(&mut writer, items)?;
    writeln!(writer)?;
    writer.flush()?;
    Ok(())
}

pub fn handle_csv_export(
    items: &[UnifiedItem],
    file_path: &str,
    debug_mode: bool,
) -> Result<(), Box<dyn Error>> {
    if debug_mode {
        eprintln!("\nExporting {} items to CSV file: {}", items.len(), file_path);
    }
    let mut writer = csv::Writer::from_path(file_path)?;

    writer.write_record([
        "Type",
        "Subreddit",
        "Title",
        "Content",
        "Upvotes",
        "NumComments",
        "Permalink",
        "TimestampUTC",
    ])?;

    for item in items {
        let subreddit_prefix = if item.subreddit.is_empty() { "" } else { "r/" };
        writer.write_record([
            &item.item_type,
            &format!("{}{}", subreddit_prefix, item.subreddit),
            &item.title, 
            &item.content, 
            &item.upvotes.to_string(),
            &item.num_comments.to_string(),
            &format!("https://reddit.com{}", item.permalink),
            &item.created_utc.to_string(),
        ])?;
    }

    writer.flush()?;
    if debug_mode {
        eprintln!("Successfully exported {} items to {}", items.len(), file_path);
    }
    Ok(())
}

pub fn handle_print_to_console(items: &[UnifiedItem], debug_mode: bool) {
    if items.is_empty() {
        if debug_mode {
            eprintln!("No items to output after filtering.");
        }
        return;
    }

    println!("Type,Subreddit,Title,Content,Upvotes,NumComments,Permalink,TimestampUTC");
    for item in items {
        let escaped_title = escape_csv_field(&item.title);
        let escaped_content = escape_csv_field(&item.content);
        let subreddit_prefix = if item.subreddit.is_empty() { "" } else { "r/" };

        println!(
            "\"{}\",\"{}{}\",\"{}\",\"{}\",{},{},\"https://reddit.com{}\",{}",
            item.item_type,
            subreddit_prefix,
            item.subreddit,
            escaped_title,
            escaped_content,
            item.upvotes,
            item.num_comments,
            item.permalink,
            item.created_utc
        );
    }
}
