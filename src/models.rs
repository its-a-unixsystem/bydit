use serde::Deserialize;

#[derive(Debug, Clone)] // Added Debug and Clone for general utility
pub struct UnifiedItem {
    pub id: String, // Full Reddit ID, e.g., t3_xxxxxx or t1_xxxxxx
    pub item_type: String, // "Post" or "Comment"
    pub subreddit: String,
    pub title: String,       // Post title or link title for comment
    pub content: String,     // Post selftext or comment body
    pub upvotes: i32,
    pub num_comments: i32, // For posts; 0 for comments
    pub permalink: String,
    pub created_utc: f64,  // Timestamp for sorting
}

#[derive(Debug, Deserialize)]
pub struct BasicThing<T> {
    pub data: T,
}

#[derive(Debug, Deserialize)]
pub struct Listing<T> {
    pub after: Option<String>,
    pub children: Vec<T>,
}

pub type Submissions = BasicThing<Listing<BasicThing<SubmissionData>>>;
pub type Comments = BasicThing<Listing<BasicThing<CommentData>>>;

#[derive(Debug, Deserialize)]
pub struct SubmissionData {
    pub subreddit: String,
    pub selftext: String,
    pub title: String,
    pub ups: f64,
    pub num_comments: u64,
    pub permalink: String,
    pub name: String,
    pub created_utc: f64,
}

#[derive(Debug, Deserialize)]
pub struct CommentData {
    pub subreddit: Option<String>,
    pub body: Option<String>,
    pub link_title: Option<String>,
    pub name: Option<String>,
    pub score: Option<i32>,
    pub permalink: Option<String>,
    pub created_utc: Option<f64>,
}
