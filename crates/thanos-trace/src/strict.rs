use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::{collections::BTreeSet, fmt};
struct Checked;
impl<'de> Deserialize<'de> for Checked {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(CheckedVisitor)
    }
}
struct CheckedVisitor;
impl<'de> Visitor<'de> for CheckedVisitor {
    type Value = Checked;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON without duplicate keys")
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_none<E: de::Error>(self) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_unit<E: de::Error>(self) -> Result<Checked, E> {
        Ok(Checked)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Checked, A::Error> {
        while a.next_element::<Checked>()?.is_some() {}
        Ok(Checked)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Checked, A::Error> {
        let mut keys = BTreeSet::new();
        while let Some(k) = a.next_key::<String>()? {
            if !keys.insert(k.clone()) {
                return Err(de::Error::custom("duplicate JSON key"));
            }
            a.next_value::<Checked>()?;
        }
        Ok(Checked)
    }
}
pub fn check(bytes: &[u8]) -> crate::Result<()> {
    if bytes.len() as u64 > thanos_core::MAX_TRACE_BYTES {
        return Err(thanos_core::invalid("trace byte limit exceeded"));
    }
    let mut d = serde_json::Deserializer::from_slice(bytes);
    Checked::deserialize(&mut d)
        .map_err(|e| thanos_core::invalid(format!("malformed JSON: {e}")))?;
    d.end().map_err(|e| thanos_core::invalid(e.to_string()))?;
    // Inspect only identity/address map levels; numeric register names are ordinary names.
    let v: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| thanos_core::invalid(e.to_string()))?;
    fn numeric_keys(v: &serde_json::Value) -> crate::Result<()> {
        if let Some(m) = v.as_object() {
            for k in m.keys() {
                let n = k
                    .parse::<u64>()
                    .map_err(|_| thanos_core::invalid("invalid numeric map key"))?;
                if n.to_string() != *k {
                    return Err(thanos_core::invalid("noncanonical numeric map key"));
                }
            }
        }
        Ok(())
    }
    if let Some(cs) = v["payload"]["checkpoints"].as_array() {
        for c in cs {
            let s = &c["state"];
            numeric_keys(&s["memory"])?;
            numeric_keys(&s["registers"])?;
            if v["schema_version"] == 2 {
                if let Some(m) = s["memory"].as_object() {
                    for values in m.values() {
                        numeric_keys(values)?;
                    }
                }
                if let Some(m) = s["mappings"].as_object() {
                    for k in m.keys() {
                        let n = k
                            .parse::<u64>()
                            .map_err(|_| thanos_core::invalid("invalid space key"))?;
                        if n.to_string() != *k {
                            return Err(thanos_core::invalid("noncanonical space key"));
                        }
                    }
                }
                if let Some(m) = s["registers"].as_object() {
                    for values in m.values() {
                        numeric_keys(values)?;
                    }
                }
            }
        }
    }
    Ok(())
}
