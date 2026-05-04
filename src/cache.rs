use dashmap::DashMap;
use std::sync::Arc;

// Le cache local : stocke les valeurs reçues du serveur
#[derive(Clone)]
pub struct LocalCache {
    data: Arc<DashMap<String, String>>,
}

impl LocalCache {
    pub fn new() -> Self {
        LocalCache {
            data: Arc::new(DashMap::new()),
        }
    }

    // Lire une valeur : "db.host" → Some("localhost")
    pub fn get(&self, key: &str) -> Option<String> {
        self.data.get(key).map(|v| v.clone())
    }

    // Écrire une valeur dans le cache
    pub fn set(&self, key: String, value: String) {
        self.data.insert(key, value);
    }

    // Supprimer une clé du cache
    pub fn delete(&self, key: &str) {
        self.data.remove(key);
    }
}