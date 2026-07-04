use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;
use std::error::Error;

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

pub struct RedditClient {
    pub client: reqwest::Client,
    #[allow(dead_code)]
    pub access_token: String,
    pub username: String,
}

pub async fn connect(config: &Config, debug_mode: bool) -> Result<RedditClient, Box<dyn Error>> {
    if debug_mode {
        println!("Connecting to Reddit and logging in...");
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
        println!("Successfully logged in to Reddit.");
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

    pub async fn edit(&self, text: &str, thing_id: &str) -> Result<reqwest::Response, Box<dyn Error>> {
        let response = self
            .client
            .post("https://oauth.reddit.com/api/editusertext")
            .form(&[("text", text), ("thing_id", thing_id)])
            .send()
            .await?;
        Ok(response)
    }

    pub async fn delete(&self, thing_id: &str) -> Result<reqwest::Response, Box<dyn Error>> {
        let response = self
            .client
            .post("https://oauth.reddit.com/api/del")
            .form(&[("id", thing_id)])
            .send()
            .await?;
        Ok(response)
    }
}
