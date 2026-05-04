use crate::cache::LocalCache;
use crate::http::HttpClient;
use crate::tcp::{TcpConnection, UpdateMessage};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

// Type d'un callback watch : appelé quand une valeur change
type WatchCallback = Box<dyn Fn(String) + Send + Sync>;

pub struct ConfigClient {
    cache: LocalCache,
    http: HttpClient,
    // Liste des callbacks enregistrés : "db.host" → [callback1, callback2]
    watchers: Arc<Mutex<HashMap<String, Vec<WatchCallback>>>>,
}

impl ConfigClient {
    // Crée le client et charge le namespace initial depuis le serveur
    pub async fn new(
        http_url: String,      // ex: "http://127.0.0.1:3000"
        tcp_addr: String,      // ex: "127.0.0.1:9000"
        namespace: &str,       // ex: "db"
    ) -> Arc<Self> {
        let cache = LocalCache::new();
        let http = HttpClient::new(http_url);
        let watchers = Arc::new(Mutex::new(HashMap::new()));

        // Charger toutes les valeurs du namespace au démarrage
        let initial = http.get_namespace(namespace).await;
        for (key, value) in initial {
            cache.set(key, value);
        }

        let client = Arc::new(ConfigClient { cache, http, watchers });

        // Lancer la connexion TCP en arrière-plan
        let client_clone = Arc::clone(&client);
        let subs = vec![format!("{}.*", namespace)]; // s'abonner à tout le namespace
        
        tokio::spawn(async move {
            let (tcp, mut rx) = TcpConnection::new(tcp_addr);
            
            // Lancer la connexion TCP
            tokio::spawn(tcp.run(subs));

            // Écouter les mises à jour reçues via TCP
            while let Some(update) = rx.recv().await {
                client_clone.handle_update(update).await;
            }
        });

        client
    }

    // Lire une valeur depuis le cache local
    pub fn get(&self, key: &str) -> Option<String> {
        self.cache.get(key)
    }

    // Lire une valeur avec fallback HTTP si absente du cache
    pub async fn get_or_fetch(&self, namespace: &str, key: &str) -> Option<String> {
        // D'abord le cache
        if let Some(val) = self.cache.get(key) {
            return Some(val);
        }
        // Sinon HTTP
        let val = self.http.get(namespace, key).await?;
        self.cache.set(key.to_string(), val.clone());
        Some(val)
    }

    // Écrire une valeur sur le serveur
    pub async fn set(&self, namespace: &str, key: &str, value: &str) -> bool {
        self.http.set(namespace, key, value).await
    }

    // S'abonner aux changements d'une clé
    pub async fn watch(&self, key: &str, callback: impl Fn(String) + Send + Sync + 'static) {
        let mut watchers = self.watchers.lock().await;
        watchers
            .entry(key.to_string())
            .or_insert_with(Vec::new)
            .push(Box::new(callback));
    }

    // Appelé quand TCP reçoit un UPDATE
    async fn handle_update(&self, update: UpdateMessage) {
        println!("[Client] Mise à jour reçue : {} = {}", update.key, update.value);
        
        // Mettre à jour le cache
        self.cache.set(update.key.clone(), update.value.clone());

        // Appeler les callbacks enregistrés pour cette clé
        let watchers = self.watchers.lock().await;
        if let Some(callbacks) = watchers.get(&update.key) {
            for cb in callbacks {
                cb(update.value.clone());
            }
        }
    }
}