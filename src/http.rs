use reqwest::Client;
use std::collections::HashMap;

pub struct HttpClient {
    client: Client,
    base_url: String,  // ex: "http://127.0.0.1:3000"
}

impl HttpClient {
    pub fn new(base_url: String) -> Self {
        HttpClient {
            client: Client::new(),
            base_url,
        }
    }

    // GET /config/{namespace}/{key}
    pub async fn get(&self, namespace: &str, key: &str) -> Option<String> {
        let url = format!("{}/config/{}/{}", self.base_url, namespace, key);
        
        let resp = self.client
            .get(&url)
            .send()
            .await
            .ok()?;  // si erreur réseau → retourne None

        if resp.status().is_success() {
            resp.text().await.ok()
        } else {
            None  // 404 ou autre erreur → None
        }
    }

    // PUT /config/{namespace}/{key}
    pub async fn set(&self, namespace: &str, key: &str, value: &str) -> bool {
        let url = format!("{}/config/{}/{}", self.base_url, namespace, key);

        self.client
            .put(&url)
            .body(value.to_string())
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)  // si erreur réseau → false
    }

    // GET /config/{namespace} — récupère tout un namespace
    pub async fn get_namespace(&self, namespace: &str) -> HashMap<String, String> {
        let url = format!("{}/config/{}", self.base_url, namespace);

        let resp = self.client
            .get(&url)
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => {
                r.json::<HashMap<String, String>>()
                    .await
                    .unwrap_or_default()  // si parsing échoue → map vide
            }
            _ => HashMap::new(),
        }
    }
}