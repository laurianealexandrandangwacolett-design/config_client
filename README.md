# ConfigHub — Partie 5 : Client Rust & Tests de charge

## Description

`config_client` est une bibliothèque cliente Rust pour le serveur de configuration dynamique **ConfigHub**. Elle permet à n'importe quel microservice de :

- Lire des valeurs de configuration depuis un cache local (sans latence réseau)
- Se synchroniser automatiquement avec le serveur via une connexion TCP persistante
- S'abonner aux changements de configuration en temps réel via des callbacks
- Écrire des valeurs via l'API HTTP REST

---

## Structure du projet

```
config_client/
├── Cargo.toml              # Dépendances et configuration du projet
├── benches/
│   └── load_test.rs        # Tests de charge (1000 clients simultanés)
└── src/
    ├── lib.rs              # Point d'entrée public de la bibliothèque
    ├── cache.rs            # Cache local thread-safe (DashMap)
    ├── http.rs             # Client HTTP vers l'API REST (Partie 4)
    ├── tcp.rs              # Connexion TCP persistante avec reconnexion auto (Partie 3)
    └── client.rs           # ConfigClient : assemble cache + HTTP + TCP
```

---

## Dépendances

| Crate | Version | Rôle |
|---|---|---|
| `tokio` | 1 | Runtime async pour les tâches concurrentes |
| `reqwest` | 0.11 | Client HTTP pour l'API REST |
| `serde` / `serde_json` | 1 | Sérialisation/désérialisation JSON |
| `dashmap` | 5 | HashMap thread-safe pour le cache local |
| `criterion` | 0.5 | Framework de benchmarking |

---

## Architecture

```
[Microservice utilisateur]
        |
        | config.get("db.host")         → lecture instantanée du cache local
        | config.watch("db.host", cb)   → callback déclenché à chaque changement
        |
[ConfigClient]
        |
        ├── Cache local (DashMap)       → stocke les valeurs en mémoire
        ├── HTTP (reqwest)              → GET/PUT vers l'API REST (Partie 4)
        └── TCP (tokio)                 → connexion persistante au serveur (Partie 3)
                                           reçoit les mises à jour en temps réel
```

### Flux de données

1. **Au démarrage** : le client charge tout le namespace via HTTP et remplit le cache local
2. **Lecture** : `get()` lit directement depuis le cache local, sans réseau
3. **Mise à jour** : le serveur pousse les changements via TCP → le cache est mis à jour → les callbacks `watch` sont déclenchés
4. **Écriture** : `set()` envoie la nouvelle valeur au serveur via HTTP

---

## Modules

### `cache.rs` — Cache local

Cache thread-safe basé sur `DashMap` et `Arc`. Partageable entre plusieurs tâches tokio sans `RwLock` manuel.

```rust
pub fn get(&self, key: &str) -> Option<String>
pub fn set(&self, key: String, value: String)
pub fn delete(&self, key: &str)
```

### `http.rs` — Client HTTP

Communique avec l'API REST de la Partie 4.

```rust
pub async fn get(&self, namespace: &str, key: &str) -> Option<String>
pub async fn set(&self, namespace: &str, key: &str, value: &str) -> bool
pub async fn get_namespace(&self, namespace: &str) -> HashMap<String, String>
```

### `tcp.rs` — Connexion TCP persistante

Maintient une connexion longue avec le serveur de souscription (Partie 3). Reconnexion automatique toutes les 3 secondes en cas de déconnexion.

Protocole supporté :
- Envoi : `SUBSCRIBE db.host\n`
- Réception : `UPDATE db.host=localhost\n`

### `client.rs` — ConfigClient

Point d'entrée principal. Assemble les trois modules et expose l'API publique.

```rust
pub async fn new(http_url: String, tcp_addr: String, namespace: &str) -> Arc<Self>
pub fn get(&self, key: &str) -> Option<String>
pub async fn get_or_fetch(&self, namespace: &str, key: &str) -> Option<String>
pub async fn set(&self, namespace: &str, key: &str, value: &str) -> bool
pub async fn watch(&self, key: &str, callback: impl Fn(String) + Send + Sync + 'static)
```

---

## Utilisation

```rust
use config_client::ConfigClient;

#[tokio::main]
async fn main() {
    // Créer le client (charge le namespace "db" au démarrage)
    let config = ConfigClient::new(
        "http://127.0.0.1:3000".to_string(),  // URL de l'API REST (Partie 4)
        "127.0.0.1:9000".to_string(),          // Adresse du serveur TCP (Partie 3)
        "db",                                   // Namespace à charger
    ).await;

    // Lecture simple depuis le cache local (pas de réseau)
    if let Some(host) = config.get("db.host") {
        println!("DB host: {}", host);
    }

    // Lecture avec fallback HTTP si absent du cache
    if let Some(port) = config.get_or_fetch("db", "db.port").await {
        println!("DB port: {}", port);
    }

    // Écouter les changements en temps réel
    config.watch("db.host", |new_val| {
        println!("db.host a changé : {}", new_val);
    }).await;

    // Écrire une valeur sur le serveur
    config.set("db", "db.host", "192.168.1.1").await;
}
```

---

## Tests de charge

Les benchmarks simulent **1000 clients simultanés** avec `criterion` et `tokio`.

### Lancer les benchmarks

```bash
cargo bench
```

### Résultats obtenus

| Benchmark | Temps moyen | Description |
|---|---|---|
| `1000 clients get simultané` | ~803 µs | Lecture cache local, zéro réseau |
| `1000 clients fetch simultané` | variable | Dépend du serveur HTTP (Partie 4) |

Le benchmark `get()` est extrêmement rapide (~800 µs pour 1000 clients) car il lit uniquement depuis le cache local en mémoire, sans aucun appel réseau.

---

## Notes

- Le client se reconnecte automatiquement au serveur TCP toutes les 3 secondes en cas de déconnexion
- Le cache local est partagé via `Arc` — le `ConfigClient` est conçu pour être utilisé depuis plusieurs tâches tokio simultanément
- Les erreurs réseau sont gérées silencieusement (retour `None` ou `false`) pour ne pas bloquer les microservices
- Les benchmarks nécessitent que le serveur ConfigHub soit lancé pour les tests HTTP/TCP