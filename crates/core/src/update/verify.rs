//! Checking a downloaded asset against its detached minisign signature.

use minisign_verify::{PublicKey, Signature};

use super::UpdateError;

/// Verifies `data` (the asset named `file_name`) against the minisign signature text `signature`.
///
/// Besides the signature itself, the signed trusted comment must name the file (`file:<name>`, which the
/// minisign CLI writes by default), so a validly signed asset can't be served under another asset's name.
/// Only pre-hashed (BLAKE2b, minisign's default) signatures are accepted.
pub fn verify_signature(
    public_key: &str,
    data: &[u8],
    signature: &str,
    file_name: &str,
) -> Result<(), UpdateError> {
    let key = decode_public_key(public_key)?;
    let signature =
        Signature::decode(signature).map_err(|e| UpdateError::BadSignature(e.to_string()))?;
    key.verify(data, &signature, false)
        .map_err(|e| UpdateError::BadSignature(e.to_string()))?;
    let signed_name = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("file:"));
    if signed_name != Some(file_name) {
        return Err(UpdateError::SignedNameMismatch {
            expected: file_name.to_owned(),
            signed: signed_name.map(str::to_owned),
        });
    }
    Ok(())
}

/// Accepts the public key as the base64 line alone or as the whole `.pub` file (comment line + key line).
fn decode_public_key(public_key: &str) -> Result<PublicKey, UpdateError> {
    let key = public_key.trim();
    let result = if key.contains('\n') {
        PublicKey::decode(key)
    } else {
        PublicKey::from_base64(key)
    };
    result.map_err(|e| UpdateError::InvalidPublicKey(e.to_string()))
}
