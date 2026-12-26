use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::LazyLock,
    time::Duration,
};

use crate::dropship::DROPSHIP_API_URL;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub struct Notice {
    pub title: String,
    pub date: String,
    pub paragraph: String,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub struct ApiServers {
    pub overwatch: Vec<KnownServer>,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub struct DropshipApiData {
    pub notices: Vec<Notice>,
    pub servers: ApiServers,
    // Keep the last successful additions if Google is temporarily unavailable.
    #[serde(default)]
    extra_ranges: HashMap<String, Vec<String>>,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub struct KnownServer {
    pub title: String,
    pub token: String,
    pub block: String,
    pub bit: u8,
    pub ping: String,
}

impl KnownServer {
    #[allow(dead_code)]
    pub fn bit(&self) -> u8 {
        self.bit
    }
}

impl PartialEq for KnownServer {
    fn eq(&self, other: &Self) -> bool {
        self.bit == other.bit
    }
}

impl Eq for KnownServer {}

impl Hash for KnownServer {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bit.hash(state);
    }
}

#[derive(serde::Deserialize)]
struct ExtraScope {
    scope: String,
    token: String,
    server: Option<NewServer>,
}

#[derive(serde::Deserialize)]
struct NewServer {
    title: String,
    bit: u8,
    ping: String,
}

static EXTRA_SCOPES: LazyLock<Vec<ExtraScope>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../scripts/ips/extra-scopes.json"))
        .expect("invalid bundled Overwatch scope definitions")
});

#[derive(serde::Deserialize)]
struct CloudRanges {
    prefixes: Vec<CloudPrefix>,
}

#[derive(serde::Deserialize)]
struct CloudPrefix {
    scope: String,
    #[serde(rename = "ipv4Prefix", alias = "ipv6Prefix")]
    cidr: String,
}

impl DropshipApiData {
    // A local build can be newer than the published ips.json. Only supplement
    // the named regions, preserving all upstream ranges and selection bits.
    fn collect_extra_ranges(&mut self, cloud: CloudRanges) {
        for extra in EXTRA_SCOPES.iter() {
            let ranges: Vec<_> = cloud
                .prefixes
                .iter()
                .filter(|p| p.scope == extra.scope)
                .map(|p| p.cidr.clone())
                .collect();
            if ranges.is_empty()
                || !ranges.iter().all(|cidr| {
                    cidr.parse::<ipnet::IpNet>()
                        .is_ok_and(|net| net.prefix_len() > 0)
                })
            {
                log::warn!("missing or invalid Google Cloud ranges for {}", extra.scope);
                continue;
            }
            self.extra_ranges.insert(extra.scope.clone(), ranges);
        }
    }

    pub fn prepare_refresh(&mut self, previous: Option<&Self>) -> Result<(), String> {
        let servers = &mut self.servers.overwatch;
        // Persisted selections identify a region only by bit. A future feed
        // must not silently apply a saved block to a different server.
        if let Some(previous) = previous {
            for old in &previous.servers.overwatch {
                if servers
                    .iter()
                    .any(|s| (s.bit == old.bit) != (s.token == old.token))
                {
                    return Err(format!("server bit changed for {}", old.token));
                }
            }
        }
        for extra in EXTRA_SCOPES.iter() {
            if !self.extra_ranges.contains_key(&extra.scope)
                && let Some(cached) = previous.and_then(|p| p.extra_ranges.get(&extra.scope))
            {
                self.extra_ranges
                    .insert(extra.scope.clone(), cached.clone());
            }
            let Some(ranges) = self.extra_ranges.get(&extra.scope) else {
                continue;
            };
            if let Some(server) = servers.iter_mut().find(|s| s.token == extra.token) {
                for cidr in ranges {
                    if !server.block.split(',').any(|s| s == cidr) {
                        server.block.push(',');
                        server.block.push_str(cidr);
                    }
                }
            } else if let Some(new) = &extra.server {
                if servers.iter().any(|s| s.bit == new.bit) {
                    log::warn!("cannot add {}: bit {} already used", extra.token, new.bit);
                    continue;
                }
                servers.push(KnownServer {
                    token: extra.token.clone(),
                    title: new.title.clone(),
                    bit: new.bit,
                    ping: new.ping.clone(),
                    block: ranges.join(","),
                });
            }
        }
        Ok(())
    }
}

pub async fn fetch_dropship_api_data() -> Result<DropshipApiData, String> {
    let client = reqwest::Client::builder()
        .user_agent("dropship")
        .build()
        .unwrap();

    #[cfg(debug_assertions)]
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

    let (data, cloud) = tokio::join!(
        async {
            client
                .get(DROPSHIP_API_URL)
                .send()
                .await?
                .error_for_status()?
                .json::<DropshipApiData>()
                .await
        },
        async {
            client
                .get("https://www.gstatic.com/ipranges/cloud.json")
                .timeout(Duration::from_secs(5))
                .send()
                .await?
                .error_for_status()?
                .json::<CloudRanges>()
                .await
        }
    );
    let mut data = data.map_err(|e| e.to_string())?;
    data.extra_ranges.clear();
    match cloud {
        Ok(cloud) => data.collect_extra_ranges(cloud),
        Err(e) => log::warn!("could not refresh additional Google Cloud ranges: {e}"),
    }

    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original_list() -> DropshipApiData {
        serde_json::from_str(r#"{
            "notices": [],
            "servers": { "overwatch": [
                {"token":"gtk1","title":"japan 2","bit":6,"ping":"34.84.0.0","block":"34.84.0.0/16"},
                {"token":"gmec2","title":"saudi arabia","bit":4,"ping":"34.166.0.84","block":"34.166.0.0/16"}
            ]}
        }"#).unwrap()
    }

    fn updated_list() -> DropshipApiData {
        let mut data = original_list();
        data.collect_extra_ranges(
            serde_json::from_str(
                r#"{"prefixes":[
            {"scope":"asia-northeast2","ipv4Prefix":"34.97.0.0/16"},
            {"scope":"asia-northeast2","ipv6Prefix":"2001:db8:2::/48"},
            {"scope":"asia-northeast3","ipv4Prefix":"34.64.64.0/18"},
            {"scope":"me-central1","ipv4Prefix":"34.18.0.0/16"}
        ]}"#,
            )
            .unwrap(),
        );
        data.prepare_refresh(None).unwrap();
        data
    }

    #[test]
    fn supplement_is_idempotent_and_keeps_selection_bits() {
        let mut data = updated_list();
        data.prepare_refresh(None).unwrap();
        let servers = &data.servers.overwatch;
        assert_eq!(servers.len(), 3);
        assert_eq!(
            servers[0].block,
            "34.84.0.0/16,34.97.0.0/16,2001:db8:2::/48"
        );
        assert_eq!(servers[0].bit, 6);
        assert_eq!(servers[1].block, "34.166.0.0/16");
        assert_eq!(servers[1].bit, 4);
        assert_eq!(servers[2].token, "gmec1");
        assert_eq!(servers[2].bit, 13);
        assert_eq!(servers[2].block, "34.18.0.0/16");
    }

    #[test]
    fn incomplete_refresh_keeps_last_good_scope_but_replaces_updated_ranges() {
        let cached = updated_list();
        let mut fresh = original_list();
        fresh.collect_extra_ranges(
            serde_json::from_str(
                r#"{"prefixes":[
            {"scope":"asia-northeast2","ipv4Prefix":"0.0.0.0/0"},
            {"scope":"me-central1","ipv4Prefix":"34.1.32.0/20"}
        ]}"#,
            )
            .unwrap(),
        );
        fresh.prepare_refresh(Some(&cached)).unwrap();
        assert_eq!(
            fresh.servers.overwatch[0].block,
            cached.servers.overwatch[0].block
        );
        assert_eq!(fresh.servers.overwatch[2].block, "34.1.32.0/20");
    }

    #[test]
    fn upstream_bit_collision_does_not_block_a_different_region() {
        let mut fresh = original_list();
        let mut other = fresh.servers.overwatch[1].clone();
        other.bit = 13;
        other.token = "other".into();
        fresh.servers.overwatch.push(other);
        assert!(fresh.prepare_refresh(Some(&updated_list())).is_err());
    }

    #[tokio::test]
    #[ignore = "requires live feeds and a freshly generated scripts/output/ips.json"]
    async fn live_client_matches_generated_list() {
        let mut actual = fetch_dropship_api_data().await.unwrap();
        actual.prepare_refresh(None).unwrap();
        let generated: DropshipApiData =
            serde_json::from_slice(&std::fs::read("../scripts/output/ips.json").unwrap()).unwrap();
        // KnownServer's PartialEq only compares bits. Check all fields.
        assert_eq!(
            serde_json::to_value(actual.servers).unwrap(),
            serde_json::to_value(generated.servers).unwrap()
        );
    }
}
