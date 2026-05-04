use tokio::net::TcpStream;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use std::time::Duration;

// Message reçu du serveur via TCP
#[derive(Debug, Clone)]
pub struct UpdateMessage {
    pub key: String,    // ex: "db.host"
    pub value: String,  // ex: "localhost"
}

pub struct TcpConnection {
    server_addr: String,  // ex: "127.0.0.1:9000"
    // Canal pour envoyer les mises à jour reçues vers le client principal
    update_tx: mpsc::Sender<UpdateMessage>,
}

impl TcpConnection {
    pub fn new(server_addr: String) -> (Self, mpsc::Receiver<UpdateMessage>) {
        let (tx, rx) = mpsc::channel(100);
        (
            TcpConnection {
                server_addr,
                update_tx: tx,
            },
            rx,
        )
    }

    // Lance la connexion TCP en arrière-plan avec reconnexion automatique
    pub async fn run(self, subscriptions: Vec<String>) {
        loop {
            match TcpStream::connect(&self.server_addr).await {
                Ok(stream) => {
                    println!("[TCP] Connecté à {}", self.server_addr);
                    
                    // Connexion réussie → on s'abonne et on écoute
                    if let Err(e) = self.handle_connection(stream, &subscriptions).await {
                        println!("[TCP] Connexion perdue : {}", e);
                    }
                }
                Err(e) => {
                    println!("[TCP] Échec connexion : {}", e);
                }
            }

            // Attendre avant de retenter (reconnexion automatique)
            println!("[TCP] Reconnexion dans 3 secondes...");
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }

    async fn handle_connection(
        &self,
        mut stream: TcpStream,
        subscriptions: &[String],
    ) -> Result<(), Box<dyn std::error::Error>> {
        
        // Envoyer les souscriptions au serveur
        // Format : "SUBSCRIBE db.host\n"
        for sub in subscriptions {
            let msg = format!("SUBSCRIBE {}\n", sub);
            stream.write_all(msg.as_bytes()).await?;
        }
        println!("[TCP] Souscriptions envoyées : {:?}", subscriptions);

        // Écouter les messages du serveur en boucle
        // Format attendu : "UPDATE db.host=localhost\n"
        let reader = BufReader::new(stream);
        let mut lines = reader.lines();

        while let Some(line) = lines.next_line().await? {
            if let Some(update) = parse_update(&line) {
                // Envoyer la mise à jour au client principal
                let _ = self.update_tx.send(update).await;
            }
        }

        Ok(())
    }
}

// Parse "UPDATE db.host=localhost" → UpdateMessage
fn parse_update(line: &str) -> Option<UpdateMessage> {
    let line = line.trim();
    
    if !line.starts_with("UPDATE ") {
        return None;
    }

    let rest = &line["UPDATE ".len()..];  // "db.host=localhost"
    
    let mut parts = rest.splitn(2, '=');
    let key = parts.next()?.trim().to_string();
    let value = parts.next()?.trim().to_string();

    Some(UpdateMessage { key, value })
}