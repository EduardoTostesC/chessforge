use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::{
    aead::{rand_core::RngCore, Aead, KeyInit, OsRng, Payload},
    XChaCha20Poly1305, XNonce,
};
use sha2::{Digest, Sha256};

use crate::AppResult;

pub const BACKUP_KDF_ID: &str = "argon2id-v19-m32768-t3-p1";
pub const BACKUP_CIPHER_ID: &str = "xchacha20-poly1305";

// Parâmetros Argon2id seguros e compatíveis com RAM de smartphones Android (32 MiB, 3 iterações, 1 faixa).
const ARGON2_M_COST_KIB: u32 = 32 * 1024;
const ARGON2_T_COST: u32 = 3;
const ARGON2_P_COST: u32 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn derive_key(passphrase: &str, salt: &[u8]) -> AppResult<[u8; 32]> {
    if passphrase.len() < 6 {
        return Err("A senha de criptografia deve ter ao menos 6 caracteres.".into());
    }
    let params = Params::new(ARGON2_M_COST_KIB, ARGON2_T_COST, ARGON2_P_COST, Some(32))
        .map_err(|_| "Falha ao configurar parâmetros Argon2id.".to_owned())?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|_| "Falha ao derivar chave criptográfica.".to_owned())?;
    Ok(key)
}

/// Criptografa `plaintext` com XChaCha20-Poly1305 e chave derivada via Argon2id, autenticando
/// os metadados do manifesto (`aad`) contra adulteração.
pub fn encrypt_payload(
    plaintext: &[u8],
    passphrase: &str,
    aad: &[u8],
) -> AppResult<(String, String, String)> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce_bytes);

    let mut key = derive_key(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| "Falha ao criptografar o pacote de backup.".to_owned())?;

    // Zera a chave derivada em memória imediatamente após o uso.
    key.fill(0);

    Ok((
        B64.encode(salt),
        B64.encode(nonce_bytes),
        B64.encode(ciphertext),
    ))
}

/// Descriptografa e autentica `ciphertext_b64` com XChaCha20-Poly1305 + AAD do manifesto.
pub fn decrypt_payload(
    ciphertext_b64: &str,
    passphrase: &str,
    salt_b64: &str,
    nonce_b64: &str,
    aad: &[u8],
) -> AppResult<Vec<u8>> {
    let salt = B64
        .decode(salt_b64.trim())
        .map_err(|_| "Salt criptográfico inválido no manifesto do backup.".to_owned())?;
    let nonce_bytes = B64
        .decode(nonce_b64.trim())
        .map_err(|_| "Nonce criptográfico inválido no manifesto do backup.".to_owned())?;
    let ciphertext = B64
        .decode(ciphertext_b64.trim())
        .map_err(|_| "Conteúdo criptografado corrompido ou truncado.".to_owned())?;

    if salt.len() != SALT_LEN || nonce_bytes.len() != NONCE_LEN {
        return Err("Parâmetros criptográficos do backup com tamanho inválido.".into());
    }

    let mut key = derive_key(passphrase, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let nonce = XNonce::from_slice(&nonce_bytes);
    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &ciphertext,
                aad,
            },
        )
        .map_err(|_| "Senha incorreta ou arquivo de backup adulterado/corrompido.".to_owned())?;

    key.fill(0);
    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xchacha20_argon2id_roundtrip_and_tamper_detection() {
        let data = b"{\"hello\":\"chessforge\"}";
        let aad = b"cf-backup-v1|10|abc";
        let (salt, nonce, ct) = encrypt_payload(data, "minha-senha-segura", aad).unwrap();

        let dec = decrypt_payload(&ct, "minha-senha-segura", &salt, &nonce, aad).unwrap();
        assert_eq!(dec, data);

        // Senha incorreta falha
        assert!(decrypt_payload(&ct, "senha-errada-123", &salt, &nonce, aad).is_err());

        // Adulteração do AAD (manifesto) falha autenticação Poly1305!
        assert!(decrypt_payload(
            &ct,
            "minha-senha-segura",
            &salt,
            &nonce,
            b"cf-backup-v1|99|abc"
        )
        .is_err());
    }
}
