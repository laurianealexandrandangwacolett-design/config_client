use criterion::{criterion_group, criterion_main, Criterion};
use config_client::ConfigClient;
use std::sync::Arc;
use tokio::runtime::Runtime;

// Test 1 : 1000 clients font un get() simultanément
fn bench_1000_get(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();

    // Créer un seul client partagé entre tous les threads
    let client = rt.block_on(async {
        ConfigClient::new(
            "http://127.0.0.1:3000".to_string(),
            "127.0.0.1:9000".to_string(),
            "db",
        ).await
    });

    c.bench_function("1000 clients get simultané", |b| {
        b.to_async(&rt).iter(|| async {
            let mut handles = vec![];

            for _ in 0..1000 {
                let c = Arc::clone(&client);
                handles.push(tokio::spawn(async move {
                    c.get("db.host")
                }));
            }

            // Attendre que tous les clients finissent
            for h in handles {
                let _ = h.await;
            }
        });
    });
}

// Test 2 : 1000 clients font un get_or_fetch() simultanément
fn bench_1000_fetch(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();

    let client = rt.block_on(async {
        ConfigClient::new(
            "http://127.0.0.1:3000".to_string(),
            "127.0.0.1:9000".to_string(),
            "db",
        ).await
    });

    c.bench_function("1000 clients fetch simultané", |b| {
        b.to_async(&rt).iter(|| async {
            let mut handles = vec![];

            for _ in 0..1000 {
                let c = Arc::clone(&client);
                handles.push(tokio::spawn(async move {
                    c.get_or_fetch("db", "db.host").await
                }));
            }

            for h in handles {
                let _ = h.await;
            }
        });
    });
}

criterion_group!(benches, bench_1000_get, bench_1000_fetch);
criterion_main!(benches);