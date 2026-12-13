//! Jest (jest.com) signed payload verification. Jest signs player and
//! purchase payloads as HS256 JWS with the app's base64 "Shared Secret"
//! (console Apps > Secrets); `aud` is the game id and `sub` the player id.
//! Jest sets no `exp`, so player tokens are rejected after `MAX_PLAYER_TOKEN_AGE_SECS`.

use base64::Engine;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::Deserialize;

const MAX_PLAYER_TOKEN_AGE_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JestPlayer {
    pub player_id: String,
    #[serde(default)]
    pub registered: bool,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Deserialize)]
struct PlayerClaims {
    player: JestPlayer,
    sub: String,
    iat: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JestPurchase {
    pub purchase_token: String,
    pub product_sku: String,
    #[serde(default)]
    pub sandbox: Option<bool>,
}

#[derive(Deserialize)]
struct PurchaseClaims {
    #[serde(default)]
    purchase: Option<JestPurchase>,
    #[serde(default)]
    purchases: Option<Vec<JestPurchase>>,
}

pub struct JestConfig {
    pub game_id: String,
    secret: Vec<u8>,
}

impl JestConfig {
    pub fn new(game_id: &str, secret_base64: &str) -> Result<Self, String> {
        let game_id = game_id.trim();
        if game_id.is_empty() {
            return Err("Jest game id is empty".into());
        }
        let secret = base64::engine::general_purpose::STANDARD
            .decode(secret_base64.trim())
            .map_err(|e| format!("Jest shared secret is not base64: {e}"))?;
        if secret.is_empty() {
            return Err("Jest shared secret is empty".into());
        }
        Ok(Self {
            game_id: game_id.to_string(),
            secret,
        })
    }

    /// `SOW_JEST_GAME_ID` + `SOW_JEST_SHARED_SECRET`; `None` when Jest is not configured.
    pub fn from_env() -> Option<Result<Self, String>> {
        let game_id = std::env::var("SOW_JEST_GAME_ID")
            .ok()
            .filter(|v| !v.trim().is_empty())?;
        let secret = std::env::var("SOW_JEST_SHARED_SECRET")
            .ok()
            .filter(|v| !v.trim().is_empty())?;
        Some(Self::new(&game_id, &secret))
    }

    fn validation(&self, subject: Option<&str>) -> Validation {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.validate_exp = false;
        validation.required_spec_claims = ["aud", "sub"].into_iter().map(String::from).collect();
        validation.set_audience(&[self.game_id.as_str()]);
        if let Some(subject) = subject {
            validation.sub = Some(subject.to_string());
        }
        validation
    }

    /// Verify `getPlayerSigned().playerSigned`; returns the Jest player.
    pub fn verify_player(&self, token: &str, now: u64) -> Result<JestPlayer, String> {
        let data = decode::<PlayerClaims>(
            token.trim(),
            &DecodingKey::from_secret(&self.secret),
            &self.validation(None),
        )
        .map_err(|e| format!("Jest player token verification failed: {e}"))?;
        let claims = data.claims;
        if claims.player.player_id.is_empty() || claims.player.player_id != claims.sub {
            return Err("Jest player token does not name its player".into());
        }
        if claims.iat > now.saturating_add(300)
            || now.saturating_sub(claims.iat) > MAX_PLAYER_TOKEN_AGE_SECS
        {
            return Err("Jest player token is expired".into());
        }
        Ok(claims.player)
    }

    /// Verify `beginPurchase().purchaseSigned` or
    /// `getIncompletePurchases().purchasesSigned` for `player_id`.
    pub fn verify_purchases(
        &self,
        token: &str,
        player_id: &str,
    ) -> Result<Vec<JestPurchase>, String> {
        let data = decode::<PurchaseClaims>(
            token.trim(),
            &DecodingKey::from_secret(&self.secret),
            &self.validation(Some(player_id)),
        )
        .map_err(|e| format!("Jest purchase verification failed: {e}"))?;
        let claims = data.claims;
        let purchases: Vec<JestPurchase> = claims
            .purchase
            .into_iter()
            .chain(claims.purchases.unwrap_or_default())
            .collect();
        if purchases.len() > 50
            || purchases
                .iter()
                .any(|p| p.purchase_token.trim().is_empty() || p.purchase_token.len() > 256)
        {
            return Err("Jest purchase payload is invalid".into());
        }
        Ok(purchases)
    }
}
