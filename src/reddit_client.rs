use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, RETRY_AFTER, USER_AGENT};
use reqwest::{RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use std::{error::Error, fmt, future::Future, time::Duration};

use crate::config::Config;

#[derive(Deserialize)]
#[serde(untagged)]
enum AuthResponse {
    Success { access_token: String },
    Error { error: String },
}

#[derive(Debug, Deserialize)]
pub struct MeData {
    pub id: String,
}

#[derive(Deserialize)]
struct EditResponse {
    json: EditResult,
}

#[derive(Deserialize)]
struct EditResult {
    errors: Vec<serde_json::Value>,
}

const MAX_RETRIES: u8 = 3;
const MAX_RETRY_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug)]
pub(crate) struct RateLimited {
    retry_after: Option<Duration>,
}

impl fmt::Display for RateLimited {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.retry_after {
            Some(wait) => write!(
                f,
                "Reddit rate limited the request. Wait at least {}s.",
                wait.as_secs()
            ),
            None => f.write_str("Reddit rate limited the request without a usable wait time."),
        }
    }
}

impl Error for RateLimited {}

fn retry_after_header(value: &str, now: i64) -> Option<Duration> {
    let seconds = if let Ok(seconds) = value.parse::<u64>() {
        seconds
    } else {
        let date = chrono::DateTime::parse_from_rfc2822(value).ok()?;
        date.timestamp().saturating_sub(now).max(0) as u64
    };
    Some(Duration::from_secs(seconds.max(1)))
}

fn retry_after_edit(errors: &[serde_json::Value]) -> Option<RateLimited> {
    let limit = errors
        .iter()
        .find(|error| error.get(0).and_then(serde_json::Value::as_str) == Some("RATELIMIT"))?;
    let retry_after = limit
        .get(1)
        .and_then(serde_json::Value::as_str)
        .and_then(|message| {
            let words = message.split_whitespace();
            words.clone().zip(words.skip(1)).find_map(|(amount, unit)| {
                let seconds_per_unit =
                    match unit.trim_end_matches(|c: char| c.is_ascii_punctuation()) {
                        "second" | "seconds" => 1,
                        "minute" | "minutes" => 60,
                        "hour" | "hours" => 3600,
                        _ => return None,
                    };
                let seconds = amount.parse::<u64>().ok()?.checked_mul(seconds_per_unit)?;
                // Reddit reports whole seconds; wait past the end of the reported second.
                Some(Duration::from_secs(seconds.saturating_add(1)))
            })
        });
    Some(RateLimited { retry_after })
}

async fn send_write(request: RequestBuilder) -> Result<Response, Box<dyn Error>> {
    let response = request.send().await?;
    if response.status() == StatusCode::TOO_MANY_REQUESTS {
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_after_header(value, chrono::Utc::now().timestamp()));
        return Err(RateLimited { retry_after }.into());
    }
    Ok(response.error_for_status()?)
}

async fn retry_rate_limited<F, Fut>(
    operation: &str,
    id: &str,
    mut request: F,
) -> Result<(), Box<dyn Error>>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<(), Box<dyn Error>>>,
{
    for attempt in 1..=MAX_RETRIES {
        let Err(error) = request().await else {
            return Ok(());
        };
        let delay = error
            .downcast_ref::<RateLimited>()
            .and_then(|limit| limit.retry_after)
            .filter(|&delay| delay <= MAX_RETRY_WAIT);
        let Some(delay) = delay else {
            return Err(error);
        };
        eprintln!(
            "Reddit rate limited {operation} for {id}. Retrying in {}s ({attempt}/{MAX_RETRIES}).",
            delay.as_secs(),
        );
        tokio::time::sleep(delay).await;
    }
    request().await
}

pub struct RedditClient {
    pub client: reqwest::Client,
    #[allow(dead_code)]
    pub access_token: String,
    pub username: String,
}

pub async fn connect(config: &Config, debug_mode: bool) -> Result<RedditClient, Box<dyn Error>> {
    if debug_mode {
        eprintln!("Connecting to Reddit and logging in...");
    }

    let auth_client = reqwest::Client::new();
    let response = auth_client
        .post("https://www.reddit.com/api/v1/access_token")
        .basic_auth(&config.client_id, Some(&config.client_secret))
        .header(USER_AGENT, &config.user_agent)
        .form(&[
            ("grant_type", "password"),
            ("username", &config.username),
            ("password", &config.password),
        ])
        .send()
        .await
        .map_err(|e| {
            if debug_mode {
                eprintln!("Failed to send auth request: {}", e);
            }
            Box::new(e) as Box<dyn Error>
        })?;

    let auth: AuthResponse = response.json().await.map_err(|e| {
        if debug_mode {
            eprintln!("Failed to parse auth response: {}", e);
        }
        Box::new(e) as Box<dyn Error>
    })?;

    let access_token = match auth {
        AuthResponse::Success { access_token } => access_token,
        AuthResponse::Error { error } => {
            if debug_mode {
                eprintln!("Reddit auth error: {}", error);
            }
            return Err(format!("Reddit auth error: {}", error).into());
        }
    };

    if debug_mode {
        eprintln!("Successfully logged in to Reddit.");
    }

    let mut default_headers = HeaderMap::new();
    default_headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {}", access_token))?,
    );
    default_headers.insert(USER_AGENT, HeaderValue::from_str(&config.user_agent)?);

    let client = reqwest::Client::builder()
        .default_headers(default_headers)
        .build()?;

    Ok(RedditClient {
        client,
        access_token,
        username: config.username.clone(),
    })
}

impl RedditClient {
    pub async fn me(&self) -> Result<MeData, Box<dyn Error>> {
        let response = self
            .client
            .get("https://oauth.reddit.com/api/v1/me")
            .send()
            .await?;
        let me_data: MeData = response.json().await?;
        Ok(me_data)
    }

    pub async fn get(&self, path: &str) -> Result<reqwest::Response, Box<dyn Error>> {
        let url = format!("https://oauth.reddit.com/{}", path);
        let response = self.client.get(&url).send().await?;
        Ok(response)
    }

    pub async fn edit(&self, text: &str, thing_id: &str) -> Result<(), Box<dyn Error>> {
        retry_rate_limited("overwrite", thing_id, || async {
            let response: EditResponse = send_write(
                self.client
                    .post("https://oauth.reddit.com/api/editusertext")
                    .form(&[("api_type", "json"), ("text", text), ("thing_id", thing_id)]),
            )
            .await?
            .json()
            .await?;
            if let Some(limit) = retry_after_edit(&response.json.errors) {
                return Err(limit.into());
            }
            if !response.json.errors.is_empty() {
                return Err(format!("Reddit rejected the edit: {:?}", response.json.errors).into());
            }
            Ok(())
        })
        .await
    }

    pub async fn delete(&self, thing_id: &str) -> Result<(), Box<dyn Error>> {
        retry_rate_limited("delete", thing_id, || async {
            send_write(
                self.client
                    .post("https://oauth.reddit.com/api/del")
                    .form(&[("id", thing_id)]),
            )
            .await?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::future::ready;
    use tokio::time::Instant;

    #[test]
    fn http_retry_after_accepts_seconds_and_dates() {
        let now = 784111777; // Sun, 06 Nov 1994 08:49:37 GMT
        assert_eq!(retry_after_header("4", now), Some(Duration::from_secs(4)));
        assert_eq!(
            retry_after_header("Sun, 06 Nov 1994 08:49:42 GMT", now),
            Some(Duration::from_secs(5))
        );
        assert_eq!(retry_after_header("later", now), None);
    }

    #[tokio::test(start_paused = true)]
    async fn overwrite_retries_after_the_reported_cooldowns() {
        let mut starts = Vec::new();
        let start = Instant::now();
        retry_rate_limited("overwrite", "t1_test", || {
            starts.push(start.elapsed());
            let message = match starts.len() {
                1 => "Take a break for 4 seconds before trying again.",
                2 => "Take a break for 3 seconds before trying again.",
                _ => return ready(Ok(())),
            };
            let limit = retry_after_edit(&[json!(["RATELIMIT", message, "ratelimit"])]).unwrap();
            ready(Err(limit.into()))
        })
        .await
        .unwrap();
        assert_eq!(starts, [0, 5, 9].map(Duration::from_secs));
    }

    #[tokio::test(start_paused = true)]
    async fn retries_stop_at_the_limit_or_if_the_wait_is_not_usable() {
        for (retry_after, attempts, elapsed) in [
            (Some(Duration::from_secs(3)), 4, 9),
            (Some(Duration::from_secs(61)), 1, 0),
            (None, 1, 0),
        ] {
            let start = Instant::now();
            let mut requests = 0;
            let error = retry_rate_limited("delete", "t1_test", || {
                requests += 1;
                ready(Err(RateLimited { retry_after }.into()))
            })
            .await
            .unwrap_err();
            assert!(error.is::<RateLimited>());
            assert_eq!(requests, attempts);
            assert_eq!(start.elapsed(), Duration::from_secs(elapsed));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn does_not_retry_unrelated_write_errors() {
        let mut requests = 0;
        let error = retry_rate_limited("overwrite", "t1_test", || {
            requests += 1;
            ready(Err("permission denied".into()))
        })
        .await
        .unwrap_err();
        assert_eq!(error.to_string(), "permission denied");
        assert_eq!(requests, 1);
    }
}
