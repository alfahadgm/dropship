use std::{collections::HashMap, net::IpAddr};

use rand::random;
use surge_ping::{Client, Config, ICMP, PingSequence};
use tokio::{net, sync::mpsc::UnboundedSender, time};

use crate::{api::KnownServer, dropship::Command};

const PING_TIMEOUT: time::Duration = time::Duration::from_millis(1500);
const PING_INTERVAL: time::Duration = time::Duration::from_millis(500);

#[derive(Debug, PartialEq)]
pub struct Measurement {
    pub ms: f32,
    pub fallback_region: Option<&'static str>,
}

pub type PingResult = Result<Measurement, String>;

#[derive(Default)]
pub struct Pings {
    // A present key with no result means a request is already in flight.
    by_ip: HashMap<String, Option<PingResult>>,
}

impl Pings {
    pub fn get(&self, ip: &str) -> Option<&PingResult> {
        self.by_ip.get(ip)?.as_ref()
    }

    pub fn is_checking(&self) -> bool {
        self.by_ip.values().any(Option::is_none)
    }

    pub fn clear(&mut self) {
        self.by_ip.clear();
    }

    pub fn request_missing(&mut self, servers: &[KnownServer], tx: &UnboundedSender<Command>) {
        for server in servers {
            let ip = &server.ping;
            if self.by_ip.contains_key(ip) {
                continue;
            }
            let state = match tx.send(Command::Ping {
                ip: ip.clone(),
                region: fallback_region(&server.token),
            }) {
                Ok(()) => None,
                Err(_) => Some(Err("ping service unavailable".into())),
            };
            self.by_ip.insert(ip.clone(), state);
        }
    }

    pub fn finish(&mut self, ip: String, result: PingResult) {
        self.by_ip.insert(ip, Some(result));
    }
}

// Regional endpoints terminate connections in the named region. They are
// measurement targets only and must never be added to the firewall rules.
// https://docs.cloud.google.com/storage/docs/regional-endpoints
fn fallback_region(token: &str) -> Option<&'static str> {
    match token {
        "ams1" => Some("europe-west4"),
        "gbr1" => Some("southamerica-east1"),
        "gen1" => Some("europe-north1"),
        "gmec1" => Some("me-central1"),
        "gmec2" => Some("me-central2"),
        "gsg1" => Some("asia-southeast1"),
        "gtk1" => Some("asia-northeast1"),
        "gue4" => Some("us-east4"),
        "las1" => Some("us-west4"),
        "ord1" => Some("us-central1"),
        "syd2" => Some("australia-southeast1"),
        "tpe1" => Some("asia-east1"),
        _ => None,
    }
}

pub async fn measure(ip: &str, region: Option<&'static str>) -> PingResult {
    match ping_ip(ip).await {
        Ok(ms) => Ok(Measurement {
            ms,
            fallback_region: None,
        }),
        Err(error) => {
            let Some(region) = region else {
                return Err(error);
            };
            let ms = time::timeout(PING_TIMEOUT, regional_latency(region))
                .await
                .map_err(|_| format!("{error}, regional estimate timed out"))?
                .map_err(|e| format!("{error}, regional estimate failed: {e}"))?;
            Ok(Measurement {
                ms,
                fallback_region: Some(region),
            })
        }
    }
}

async fn regional_latency(region: &str) -> std::io::Result<f32> {
    let host = format!("storage.{region}.rep.googleapis.com");
    let address = net::lookup_host((host.as_str(), 443))
        .await?
        .min_by_key(|addr| addr.is_ipv6())
        .ok_or_else(|| std::io::Error::other("missing regional address"))?;
    // Time the TCP handshake only, excluding DNS and without sending a request.
    let start = time::Instant::now();
    let _connection = net::TcpStream::connect(address).await?;
    Ok(start.elapsed().as_secs_f32() * 1000.0)
}

async fn ping_ip(ip: &str) -> Result<f32, String> {
    let ip = ip.parse::<IpAddr>().map_err(|e| e.to_string())?;
    let config = match ip {
        IpAddr::V4(_) => Config::default(),
        IpAddr::V6(_) => Config::builder().kind(ICMP::V6).build(),
    };
    let client = Client::new(&config).map_err(|e| e.to_string())?;
    let mut pinger = client
        .pinger(ip, surge_ping::PingIdentifier(random::<u16>()))
        .await;
    pinger.timeout(PING_TIMEOUT);

    let mut interval = time::interval(PING_INTERVAL);
    let mut total_ms = 0.0;
    let mut replies = 0;
    for idx in 0..4 {
        interval.tick().await;
        match pinger.ping(PingSequence(idx), &[0; 56]).await {
            Ok((_, elapsed)) => {
                total_ms += elapsed.as_secs_f32() * 1000.0;
                replies += 1;
            }
            // Retry a missed first packet, but don't wait for four timeouts.
            Err(surge_ping::SurgeError::Timeout { .. }) if idx == 0 => continue,
            Err(_) if replies > 0 => break,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(total_ms / replies as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(ip: &str) -> KnownServer {
        KnownServer {
            title: "test".into(),
            token: "test".into(),
            bit: 1,
            block: "192.0.2.0/24".into(),
            ping: ip.into(),
        }
    }

    #[test]
    fn refresh_rechecks_every_unique_ip_without_touching_the_firewall() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let servers = [
            server("192.0.2.1"),
            server("192.0.2.2"),
            server("192.0.2.1"),
        ];
        let mut pings = Pings::default();
        for _ in 0..2 {
            pings.clear();
            pings.request_missing(&servers, &tx);
            pings.request_missing(&servers, &tx); // API response during measurement
            assert!(pings.is_checking());
            assert!(pings.get("192.0.2.1").is_none());
            for expected in ["192.0.2.1", "192.0.2.2"] {
                assert!(matches!(rx.try_recv(), Ok(Command::Ping {ip, ..}) if ip == expected));
            }
            pings.finish(
                "192.0.2.1".into(),
                Ok(Measurement {
                    ms: 42.6,
                    fallback_region: None,
                }),
            );
            assert!(pings.is_checking());
            pings.finish("192.0.2.2".into(), Err("timeout".into()));
            assert!(!pings.is_checking());
            assert_eq!(pings.get("192.0.2.1").unwrap().as_ref().unwrap().ms, 42.6);
            assert!(matches!(pings.get("192.0.2.2"), Some(Err(_))));
            pings.request_missing(&servers, &tx);
            assert!(rx.try_recv().is_err());
        }
    }

    #[tokio::test]
    #[ignore = "measures the endpoints in a freshly generated scripts/output/ips.json"]
    async fn live_region_pings() {
        let data: crate::api::DropshipApiData =
            serde_json::from_slice(&std::fs::read("../scripts/output/ips.json").unwrap()).unwrap();
        let mut checks = tokio::task::JoinSet::new();
        for server in data.servers.overwatch {
            checks.spawn(async move {
                let result = measure(&server.ping, fallback_region(&server.token)).await;
                (server.token, result)
            });
        }
        while let Some(check) = checks.join_next().await {
            let (token, result) = check.unwrap();
            println!("{token}: {result:?}");
            assert!(result.is_ok_and(|reading| reading.ms.is_finite() && reading.ms > 0.0));
        }
    }
}
