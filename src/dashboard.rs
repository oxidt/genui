//! Save only a layout and the host's opaque source key. The app owns persistence,
//! user scoping, fresh data and permission checks on every refresh.
use crate::{Registry, composition::Composition};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinnedLayout {
    pub source: String,
    pub layout: String,
}

impl PinnedLayout {
    /// Resolve a saved definition under today's component allowlist and data access.
    /// Always call this before saving and after loading a pin.
    pub fn refresh<'a>(
        &self,
        registry: &Registry,
        authorized: impl FnOnce(&str) -> Option<&'a Value>,
    ) -> Result<Composition, String> {
        if self.source.is_empty()
            || self.source.len() > 128
            || !self
                .source
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
        {
            return Err("Supply an opaque source key".into());
        }
        if self.layout.len() > 64 * 1024 {
            return Err("A pin allows up to 64 KiB of layout text".into());
        }
        let layout = registry.parse(&self.layout)?;
        let data = authorized(&self.source).ok_or("Source unavailable")?;
        Ok(layout.bind(data)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pins_reload_fresh_data_and_lose_access_when_revoked() {
        let pin = PinnedLayout {
            source: "orders".into(),
            layout: r#"Figures("Sent", count)"#.into(),
        };
        let registry = Registry::default();
        let data = json!({"count":321,"private":"hidden"});
        let first = pin
            .refresh(&registry, |id| (id == "orders").then_some(&data))
            .unwrap();
        let saved = serde_json::to_string(&pin).unwrap();
        assert!(!saved.contains("321") && !saved.contains("hidden"));
        let loaded: PinnedLayout = serde_json::from_str(&saved).unwrap();
        let newer = json!({"count":555});
        assert_ne!(first, loaded.refresh(&registry, |_| Some(&newer)).unwrap());
        assert!(loaded.refresh(&registry, |_| None).is_err());
        let mut bad = loaded;
        bad.layout = r#"Calendar("Today") from "/events""#.into();
        assert!(bad.refresh(&registry, |_| Some(&newer)).is_err());
        bad.source = "https://example.org".into();
        assert!(bad.refresh(&registry, |_| panic!()).is_err());
    }
}
