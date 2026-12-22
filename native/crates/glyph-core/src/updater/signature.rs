use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};

fn decoded(text: &str) -> Result<String, String> {
    let bytes = STANDARD
        .decode(text.trim())
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

pub(super) fn verify(data: &[u8], signature: &str, public_key: &str) -> Result<(), String> {
    let public_key = PublicKey::decode(&decoded(public_key)?).map_err(|error| error.to_string())?;
    let signature = Signature::decode(&decoded(signature)?).map_err(|error| error.to_string())?;
    public_key
        .verify(data, &signature, true)
        .map_err(|error| error.to_string())
}
