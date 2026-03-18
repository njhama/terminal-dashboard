use anyhow::Result;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Notification {
    pub repo: String,
    pub title: String,
    pub subject_type: String,
}

#[derive(Deserialize)]
struct RawNotification {
    repository: RawRepo,
    subject: RawSubject,
}

#[derive(Deserialize)]
struct RawRepo {
    full_name: String,
}

#[derive(Deserialize)]
struct RawSubject {
    title: String,
    #[serde(rename = "type")]
    kind: String,
}

pub async fn fetch_notifications() -> Result<Vec<Notification>> {
    let token = std::env::var("GITHUB_TOKEN").unwrap_or_default();
    if token.is_empty() {
        return Ok(vec![]);
    }

    let client = reqwest::Client::new();
    let resp = client
        .get("https://api.github.com/notifications")
        .header("Authorization", format!("Bearer {token}"))
        .header("User-Agent", "terminal-dashboard/0.1")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;

    let raw: Vec<RawNotification> = resp.json().await?;
    Ok(raw
        .into_iter()
        .map(|n| Notification {
            repo: n.repository.full_name,
            title: n.subject.title,
            subject_type: n.subject.kind,
        })
        .collect())
}
