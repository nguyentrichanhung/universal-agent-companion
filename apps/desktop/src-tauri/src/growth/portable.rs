use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use u2ac_companion_core::growth::GrowthData;

pub(super) const MAX_JSON_BYTES: usize = 65_536;
const MAX_PAYLOAD_LEN: usize = 87_382;
const PREFIX: &str = "U2AC1-";

/// The checksum detects accidental corruption; it does not authenticate a save.
pub fn encode(data: &GrowthData) -> Result<String, &'static str> {
    let json = serialize(data)?;
    Ok(format!(
        "{PREFIX}{:016x}-{}",
        checksum(&json),
        URL_SAFE_NO_PAD.encode(json)
    ))
}

pub fn decode(code: &str) -> Result<GrowthData, &'static str> {
    let body = code
        .trim()
        .strip_prefix(PREFIX)
        .ok_or("invalid save prefix")?;
    if body.len() > 17 + MAX_PAYLOAD_LEN {
        return Err("save is too large");
    }
    let (hex, payload) = body.split_once('-').ok_or("invalid save format")?;
    if hex.len() != 16 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err("invalid checksum format");
    }
    let json = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| "invalid save payload")?;
    if json.len() > MAX_JSON_BYTES {
        return Err("save is too large");
    }
    if u64::from_str_radix(hex, 16).ok() != Some(checksum(&json)) {
        return Err("save checksum mismatch");
    }
    parse(&json)
}

pub(super) fn parse(bytes: &[u8]) -> Result<GrowthData, &'static str> {
    if bytes.len() > MAX_JSON_BYTES {
        return Err("save is too large");
    }
    let json = std::str::from_utf8(bytes).map_err(|_| "invalid save UTF-8")?;
    let data: GrowthData = serde_json::from_str(json).map_err(|_| "invalid growth JSON")?;
    data.validate()?;
    Ok(data)
}

pub(super) fn serialize(data: &GrowthData) -> Result<Vec<u8>, &'static str> {
    data.validate()?;
    let bytes = serde_json::to_vec(data).map_err(|_| "cannot serialize growth")?;
    if bytes.len() > MAX_JSON_BYTES {
        return Err("save is too large");
    }
    Ok(bytes)
}

fn checksum(json: &[u8]) -> u64 {
    u64::from_be_bytes(Sha256::digest(json)[..8].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_keyword_saves_and_exports_keep_the_g3_shape() {
        let mut data = GrowthData::new(crate::growth::service::local_time(), &mut || 0.5);
        data.prompts = 7;
        let json = serialize(&data).unwrap();
        assert!(serde_json::from_slice::<serde_json::Value>(&json)
            .unwrap()
            .get("keyword_count")
            .is_none());
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);
        data.keyword_count = 11;
        assert_eq!(decode(&encode(&data).unwrap()).unwrap(), data);
    }
}
