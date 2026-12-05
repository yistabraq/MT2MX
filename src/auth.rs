use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Json, Response},
};
use jsonwebtoken::{
    decode, decode_header,
    jwk::JwkSet,
    Algorithm, DecodingKey, Validation,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::{Arc, RwLock}, time::{Duration, Instant}};
use tracing::{info, warn};

use crate::types::mt2mxError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Convert,
    Admin,
    AuditRead,
    AuditReadAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    #[default]
    None,
    ApiKey,
    Jwt,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ApiKeyConfig {
    pub client_id: String,
    pub key_hash: String,
    pub roles: Vec<Role>,
}

impl Default for ApiKeyConfig {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            key_hash: String::new(),
            roles: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AuthConfig {
    pub mode: AuthMode,
    pub allow_unauthenticated_admin: bool,
    pub api_keys: Vec<ApiKeyConfig>,
    pub jwt: JwtConfig,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            mode: AuthMode::None,
            allow_unauthenticated_admin: false,
            api_keys: Vec::new(),
            jwt: JwtConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct JwtConfig {
    pub issuer: String,
    pub audience: String,
    pub jwks_url: Option<String>,
    pub jwks_file: Option<String>,
    pub algorithms: Vec<String>,
    pub leeway_seconds: i64,
    pub jwks_cache_seconds: u64,
    pub client_id_claim: String,
    pub roles_claim: String,
    pub role_mapping: HashMap<String, Role>,
}

impl Default for JwtConfig {
    fn default() -> Self {
        Self {
            issuer: String::new(),
            audience: String::new(),
            jwks_url: None,
            jwks_file: None,
            algorithms: vec!["RS256".to_string()],
            leeway_seconds: 30,
            jwks_cache_seconds: 300,
            client_id_claim: "azp".to_string(),
            roles_claim: "realm_access.roles".to_string(),
            role_mapping: HashMap::new(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AuthConfigError {
    #[error("Invalid authentication configuration: issuer is required when auth.mode is jwt")]
    MissingIssuer,
    #[error("Invalid authentication configuration: audience is required when auth.mode is jwt")]
    MissingAudience,
    #[error("Invalid authentication configuration: algorithms is required and must contain only asymmetric algorithms")]
    InvalidAlgorithms,
    #[error("Invalid authentication configuration: exactly one of jwks_url or jwks_file must be configured")]
    InvalidJwksSource,
    #[error("Invalid authentication configuration: cannot read jwks_file: {0}")]
    JwksFile(String),
    #[error("Invalid authentication configuration: jwks_file contains invalid JSON")]
    InvalidJwksFile,
}

#[derive(Clone)]
struct JwksCache {
    set: Arc<RwLock<JwkSet>>,
    loaded_at: Arc<RwLock<Instant>>,
    last_refresh_attempt: Arc<RwLock<Instant>>,
    http: Client,
    source: JwksSource,
    cache_seconds: u64,
}

#[derive(Clone)]
enum JwksSource {
    Url(String),
    File(String),
}

#[derive(Clone)]
pub struct JwtValidator {
    config: JwtConfig,
    cache: JwksCache,
}

#[derive(Debug, Clone)]
pub struct Identity {
    pub client_id: String,
    pub roles: Vec<Role>,
}

impl Identity {
    pub fn anonymous() -> Self {
        Self {
            client_id: "anonymous".to_string(),
            roles: vec![Role::Convert, Role::Admin, Role::AuditRead, Role::AuditReadAll],
        }
    }

    pub fn has_role(&self, role: Role) -> bool {
        self.roles.contains(&role)
    }
}

#[derive(Clone, Default)]
pub struct AuthState {
    pub config: AuthConfig,
    pub jwt: Option<JwtValidator>,
}

impl AuthState {
    pub fn from_config(mut config: AuthConfig) -> Result<Self, AuthConfigError> {
        if let Ok(mode) = std::env::var("AUTH_MODE") {
            config.mode = match mode.to_lowercase().as_str() {
                "api_key" => AuthMode::ApiKey,
                "jwt" => AuthMode::Jwt,
                "none" => AuthMode::None,
                _ => return Err(AuthConfigError::InvalidAlgorithms),
            };
        }
        if let Ok(value) = std::env::var("AUTH_ALLOW_UNAUTHENTICATED_ADMIN")
            && let Ok(enabled) = value.parse::<bool>()
        {
            config.allow_unauthenticated_admin = enabled;
        }
        if let Ok(raw) = std::env::var("AUTH_API_KEYS")
            && let Ok(keys) = serde_json::from_str::<Vec<ApiKeyConfig>>(&raw)
        {
            config.api_keys = keys;
        }

        if let Ok(value) = std::env::var("AUTH_JWT_ISSUER") { config.jwt.issuer = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_AUDIENCE") { config.jwt.audience = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_JWKS_URL") { config.jwt.jwks_url = Some(value); }
        if let Ok(value) = std::env::var("AUTH_JWT_JWKS_FILE") { config.jwt.jwks_file = Some(value); }
        if let Ok(value) = std::env::var("AUTH_JWT_ALGORITHMS")
            && let Ok(values) = serde_json::from_str::<Vec<String>>(&value)
        { config.jwt.algorithms = values; }
        if let Ok(value) = std::env::var("AUTH_JWT_LEEWAY_SECONDS")
            && let Ok(value) = value.parse::<i64>()
        { config.jwt.leeway_seconds = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_CACHE_SECONDS")
            && let Ok(value) = value.parse::<u64>()
        { config.jwt.jwks_cache_seconds = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_CLIENT_ID_CLAIM") { config.jwt.client_id_claim = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_ROLES_CLAIM") { config.jwt.roles_claim = value; }
        if let Ok(value) = std::env::var("AUTH_JWT_ROLE_MAPPING")
            && let Ok(mapping) = serde_json::from_str::<HashMap<String, Role>>(&value)
        { config.jwt.role_mapping = mapping; }

        if config.mode != AuthMode::Jwt {
            return Ok(Self { config, jwt: None });
        }

        validate_jwt_config(&config.jwt)?;
        let jwt = JwtValidator::new(config.jwt.clone())?;
        Ok(Self { config, jwt: Some(jwt) })
    }
}

fn hash_api_key(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right.iter())
        .fold(0u8, |difference, (l, r)| difference | (l ^ r))
        == 0
}
/** 
fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        encoded.push(HEX[(byte >> 4) as usize] as char);
        encoded.push(HEX[(byte & 0x0f) as usize] as char);
    }
    encoded
}
**/
fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.len() != 64 || value.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    let chars: Vec<char> = value.chars().collect();
    for pair in chars.chunks_exact(2) {
        let high = pair[0].to_digit(16)?;
        let low = pair[1].to_digit(16)?;
        bytes.push(((high << 4) | low) as u8);
    }
    Some(bytes)
}

pub fn verify_api_key(key: &str, key_hash: &str) -> bool {
    let Some(hex_hash) = key_hash.strip_prefix("sha256:") else {
        return false;
    };
    let Some(expected) = decode_hex(hex_hash) else {
        return false;
    };
    constant_time_equal(&hash_api_key(key), &expected)
}

fn find_api_key(config: &AuthConfig, key: &str) -> Option<ApiKeyConfig> {
    config.api_keys.iter().find(|entry| verify_api_key(key, &entry.key_hash)).cloned()
}

fn structured_auth_error(status: StatusCode, code: &'static str, message: &'static str) -> Response {
    let error = mt2mxError::internal_error(message.to_string());
    let mut response = Json(serde_json::json!({
        "error_type": "internal",
        "code": code,
        "message": message,
        "field": null,
        "location": null,
        "details": null,
        "error": error,
    }))
    .into_response();
    *response.status_mut() = status;
    response
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteRole {
    Public,
    Role(Role),
}

pub fn required_role(method: &str, path: &str) -> Option<RouteRole> {
    match (method, path) {
        (_, "/health") | (_, "/swagger-ui") | (_, "/swagger-ui/") | (_, "/api-docs/openapi.json") => {
            Some(RouteRole::Public)
        }
        ("POST", "/api/transform")
        | ("POST", "/api/validate")
        | ("POST", "/api/generate") => Some(RouteRole::Role(Role::Convert)),
        ("POST", "/graphql") | ("GET", "/graphql/playground") => {
            Some(RouteRole::Role(Role::AuditRead))
        }
        ("POST", "/admin/reload-workflows") | ("GET", "/api/packages") => {
            Some(RouteRole::Role(Role::Admin))
        }
        _ => None,
    }
}

fn is_admin_route(path: &str) -> bool {
    path.starts_with("/admin/")
}

pub async fn authorization_middleware(
    State(state): State<AuthState>,
    mut req: Request,
    next: Next,
) -> Response {
    req.extensions_mut().insert(Identity::anonymous());

    if state.config.mode == AuthMode::None {
        if is_admin_route(req.uri().path()) && !state.config.allow_unauthenticated_admin {
            warn!(path = %req.uri().path(), "Unauthenticated admin route rejected because authentication is disabled");
            return structured_auth_error(
                StatusCode::NOT_FOUND,
                "ROUTE_NOT_FOUND",
                "Route is not available",
            );
        }
        return next.run(req).await;
    }

    let role = match required_role(req.method().as_str(), req.uri().path()) {
        Some(RouteRole::Public) => None,
        Some(RouteRole::Role(role)) => Some(role),
        None => {
            warn!(path = %req.uri().path(), "Request denied because route has no declared role");
            return structured_auth_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Insufficient role for this operation",
            );
        }
    };

    if role.is_none() {
        return next.run(req).await;
    }

    if state.config.mode == AuthMode::Jwt {
        let headers: &HeaderMap = req.headers();
        let token = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .filter(|value| !value.is_empty());

        let Some(token) = token else {
            return jwt_unauthorized(req.uri().path());
        };

        let Some(jwt) = state.jwt.as_ref() else {
            return jwt_unauthorized(req.uri().path());
        };
        let Ok(identity) = jwt.validate(token).await else {
            return jwt_unauthorized(req.uri().path());
        };

        if let Some(required) = role
            && !identity.has_role(required)
        {
            return structured_auth_error(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Insufficient role for this operation",
            );
        }

        req.extensions_mut().insert(identity);
        return next.run(req).await;
    }

    let headers: &HeaderMap = req.headers();
    let key = headers
        .get("x-api-key")
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && value.len() >= 32);

    let Some(key) = key else {
        return structured_auth_error(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "Authentication required",
        );
    };

    let Some(entry) = find_api_key(&state.config, key) else {
        return structured_auth_error(
            StatusCode::UNAUTHORIZED,
            "UNAUTHORIZED",
            "Authentication required",
        );
    };

    let identity = Identity {
        client_id: entry.client_id,
        roles: entry.roles,
    };

    info!(
        client_id = %identity.client_id,
        path = %req.uri().path(),
        "Authenticated request"
    );

    if let Some(required) = role
        && !identity.has_role(required)
    {
        return structured_auth_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Insufficient role for this operation",
        );
    }

    req.extensions_mut().insert(identity);
    next.run(req).await
}

pub fn add_client_to_message(message: &mut dataflow_rs::engine::message::Message, client_id: &str) {
    if let Some(context) = message.context.as_object_mut() {
        context.insert("client_id".to_string(), serde_json::Value::String(client_id.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, EncodingKey, Header};
    use rsa::pkcs1::EncodeRsaPrivateKey;
    fn encode_hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut encoded = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 0x0f) as usize] as char);
        }
        encoded
    }
    fn key_entry(client_id: &str, roles: Vec<Role>) -> ApiKeyConfig {
        let hash = format!("sha256:{}", encode_hex(&hash_api_key("a-long-random-api-key-32-characters")));
        ApiKeyConfig { client_id: client_id.to_string(), key_hash: hash, roles }
    }

    #[test]
    fn test_api_key_hash_and_verify() {
        let key = "a-long-random-api-key-32-characters";
        let hash = format!("sha256:{}", encode_hex(&hash_api_key(key)));
        assert!(verify_api_key(key, &hash));
        assert!(!verify_api_key("wrong-key", &hash));
    }

    #[test]
    fn test_parse_auth_config_defaults_and_api_key_mode() {
        let config: AuthConfig = serde_json::from_value(serde_json::json!({
            "mode": "api_key",
            "allow_unauthenticated_admin": false,
            "api_keys": [{ "client_id": "banque-a", "key_hash": "sha256:abc", "roles": ["convert"] }]
        })).expect("auth config should parse");
        assert_eq!(config.mode, AuthMode::ApiKey);
        assert_eq!(config.api_keys[0].roles, vec![Role::Convert]);
    }

    #[test]
    fn test_route_role_table_and_deny_default() {
        assert_eq!(required_role("GET", "/health"), Some(RouteRole::Public));
        assert_eq!(required_role("POST", "/api/transform"), Some(RouteRole::Role(Role::Convert)));
        assert_eq!(required_role("POST", "/graphql"), Some(RouteRole::Role(Role::AuditRead)));
        assert_eq!(required_role("POST", "/admin/reload-workflows"), Some(RouteRole::Role(Role::Admin)));
        assert_eq!(required_role("GET", "/new-undocumented-route"), None);
    }

    #[test]
    fn test_find_api_key_for_one_client() {
        let config = AuthConfig {
            mode: AuthMode::ApiKey,
            allow_unauthenticated_admin: false,
            api_keys: vec![key_entry("banque-a", vec![Role::Convert])],
            jwt: JwtConfig::default(),
        };
        let found = find_api_key(&config, "a-long-random-api-key-32-characters");
        assert_eq!(found.map(|entry| entry.client_id), Some("banque-a".to_string()));
    }

    fn jwt_config(jwks_file: &str) -> JwtConfig {
        let mut role_mapping = HashMap::new();
        role_mapping.insert("mt2mx-convert".to_string(), Role::Convert);
        role_mapping.insert("mt2mx-admin".to_string(), Role::Admin);
        role_mapping.insert("mt2mx-audit".to_string(), Role::AuditRead);
        JwtConfig {
            issuer: "https://issuer.example".to_string(),
            audience: "mt2mx".to_string(),
            jwks_url: None,
            jwks_file: Some(jwks_file.to_string()),
            algorithms: vec!["RS256".to_string()],
            leeway_seconds: 30,
            jwks_cache_seconds: 300,
            client_id_claim: "azp".to_string(),
            roles_claim: "realm_access.roles".to_string(),
            role_mapping,
        }
    }

    fn rsa_test_pair() -> (rsa::RsaPrivateKey, String, String) {
        use rsa::pkcs1::EncodeRsaPrivateKey;
        use rsa::traits::PublicKeyParts;
        let mut rng = rsa::rand_core::OsRng;
        let private = rsa::RsaPrivateKey::new(&mut rng, 2048).expect("RSA key generation should succeed");
        let pem = private.to_pkcs1_pem(rsa::pkcs1::LineEnding::LF).expect("private PEM").to_string();
        let public = private.to_public_key();
        use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
        let n = URL_SAFE_NO_PAD.encode(public.n().to_bytes_be());
        let e = URL_SAFE_NO_PAD.encode(public.e().to_bytes_be());
        (private, pem, format!(r#"{{"kty":"RSA","kid":"key-1","n":"{n}","e":"{e}","use":"sig","alg":"RS256"}}"#))
    }

    fn encode_test_jwt(pem: &str, kid: &str, claims: &serde_json::Value) -> String {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(kid.to_string());
        encode(&header, claims, &EncodingKey::from_rsa_pem(pem.as_bytes()).expect("RSA PEM")).expect("JWT encoding")
    }

    #[test]
    fn test_jwt_config_requires_exactly_one_key_source() {
        let mut config = jwt_config("keys.json");
        config.jwks_url = Some("https://issuer.example/jwks".to_string());
        assert!(matches!(validate_jwt_config(&config), Err(AuthConfigError::InvalidJwksSource)));

        let mut bad_algorithms = jwt_config("keys.json");
        bad_algorithms.algorithms = vec!["HS256".to_string()];
        assert!(matches!(validate_jwt_config(&bad_algorithms), Err(AuthConfigError::InvalidAlgorithms)));
    }

    #[tokio::test]
    async fn test_jwt_valid_roles_missing_exp_client_and_dotted_claims() {
        let (_private, pem, jwk) = rsa_test_pair();
        let path = std::env::temp_dir().join(format!("mt2mx-jwks-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(&path, serde_json::json!({"keys":[serde_json::from_str::<Value>(&jwk).expect("JWK")]}).to_string()).expect("JWKS file");
        let validator = JwtValidator::new(jwt_config(path.to_string_lossy().as_ref())).expect("validator");

        let convert_claims = serde_json::json!({
            "iss":"https://issuer.example", "aud":"mt2mx", "exp": now_plus(3600), "nbf": now_minus(60),
            "azp":"bank-a", "realm_access":{"roles":["mt2mx-convert","not-mapped"]}
        });
        let token = encode_test_jwt(&pem, "key-1", &convert_claims);
        let identity = validator.validate(&token).await.expect("valid convert JWT");
        assert_eq!(identity.client_id, "bank-a");
        assert_eq!(identity.roles, vec![Role::Convert]);

        let admin_claims = serde_json::json!({
            "iss":"https://issuer.example", "aud":"mt2mx", "exp": now_plus(3600),
            "azp":"bank-admin", "realm_access":{"roles":"mt2mx-admin"}
        });
        let token = encode_test_jwt(&pem, "key-1", &admin_claims);
        let identity = validator.validate(&token).await.expect("valid admin JWT");
        assert_eq!(identity.roles, vec![Role::Admin]);

        for claims in [
            serde_json::json!({"iss":"https://issuer.example","aud":"mt2mx","azp":"bank-a","realm_access":{"roles":["mt2mx-convert"]}}),
            serde_json::json!({"iss":"wrong","aud":"mt2mx","exp":now_plus(3600),"azp":"bank-a","realm_access":{"roles":["mt2mx-convert"]}}),
            serde_json::json!({"iss":"https://issuer.example","aud":"wrong","exp":now_plus(3600),"azp":"bank-a","realm_access":{"roles":["mt2mx-convert"]}}),
            serde_json::json!({"iss":"https://issuer.example","aud":"mt2mx","exp":now_plus(3600),"realm_access":{"roles":["mt2mx-convert"]}}),
        ] {
            let token = encode_test_jwt(&pem, "key-1", &claims);
            assert!(validator.validate(&token).await.is_err());
        }
        let _ = std::fs::remove_file(path);
    }

    fn now_plus(seconds: i64) -> i64 { chrono::Utc::now().timestamp() + seconds }
    fn now_minus(seconds: i64) -> i64 { chrono::Utc::now().timestamp() - seconds }
}

fn validate_jwt_config(config: &JwtConfig) -> Result<(), AuthConfigError> {
    if config.issuer.trim().is_empty() { return Err(AuthConfigError::MissingIssuer); }
    if config.audience.trim().is_empty() { return Err(AuthConfigError::MissingAudience); }
    if config.algorithms.is_empty() { return Err(AuthConfigError::InvalidAlgorithms); }

    let url_present = config.jwks_url.as_deref().is_some_and(|v| !v.trim().is_empty());
    let file_present = config.jwks_file.as_deref().is_some_and(|v| !v.trim().is_empty());
    if url_present == file_present { return Err(AuthConfigError::InvalidJwksSource); }

    for name in &config.algorithms {
        if algorithm_from_name(name).is_none() { return Err(AuthConfigError::InvalidAlgorithms); }
    }
    Ok(())
}

fn algorithm_from_name(name: &str) -> Option<Algorithm> {
    match name {
        "RS256" => Some(Algorithm::RS256), "RS384" => Some(Algorithm::RS384), "RS512" => Some(Algorithm::RS512),
        "PS256" => Some(Algorithm::PS256), "PS384" => Some(Algorithm::PS384), "PS512" => Some(Algorithm::PS512),
        "ES256" => Some(Algorithm::ES256), "ES384" => Some(Algorithm::ES384), "EdDSA" => Some(Algorithm::EdDSA),
        _ => None,
    }
}

impl JwtValidator {
    fn new(config: JwtConfig) -> Result<Self, AuthConfigError> {
        let source = if let Some(path) = config.jwks_file.as_deref().filter(|v| !v.trim().is_empty()) {
            JwksSource::File(path.to_string())
        } else {
            JwksSource::Url(config.jwks_url.as_deref().unwrap_or_default().to_string())
        };

        let set = match &source {
            JwksSource::File(path) => read_jwks_file(path)?,
            JwksSource::Url(_) => JwkSet { keys: Vec::new() },
        };
        let http = Client::builder()
            .timeout(Duration::from_secs(3))
            .connect_timeout(Duration::from_secs(2))
            .build()
            .map_err(|_| AuthConfigError::InvalidJwksFile)?;

        Ok(Self {
            config: config.clone(),
            cache: JwksCache {
                set: Arc::new(RwLock::new(set)),
                loaded_at: Arc::new(RwLock::new(Instant::now())),
                last_refresh_attempt: Arc::new(RwLock::new(Instant::now() - Duration::from_secs(3600))),
                http,
                source,
                cache_seconds: config.jwks_cache_seconds,
            },
        })
    }

    async fn validate(&self, token: &str) -> Result<Identity, JwtValidationError> {
        let header = decode_header(token).map_err(|_| JwtValidationError::Invalid)?;
        let alg_name = format!("{:?}", header.alg);
        let alg = algorithm_from_name(&alg_name).ok_or(JwtValidationError::Invalid)?;
        if !self.config.algorithms.iter().any(|name| name == &alg_name) {
            return Err(JwtValidationError::Invalid);
        }

        let kid = header.kid.as_deref().ok_or(JwtValidationError::Invalid)?;
        let jwk = self.cache.find_and_maybe_refresh(kid).await
            .ok_or(JwtValidationError::Invalid)?;

        if !jwk_allows_algorithm(&jwk, alg) { return Err(JwtValidationError::Invalid); }
        let key = DecodingKey::from_jwk(&jwk).map_err(|_| JwtValidationError::Invalid)?;

        let mut validation = Validation::new(alg);
        validation.set_issuer(&[&self.config.issuer]);
        validation.set_audience(&[&self.config.audience]);
        validation.leeway = self.config.leeway_seconds.max(0) as u64;
        validation.validate_exp = true;
        validation.validate_nbf = true;

        let claims: JwtClaims = decode::<JwtClaims>(token, &key, &validation)
            .map_err(|_| JwtValidationError::Invalid)?
            .claims;
        if claims.exp.is_none() { return Err(JwtValidationError::Invalid); }

        let client_id = claims.extra.get(&self.config.client_id_claim)
            .or_else(|| get_claim_path(&claims.extra, &self.config.client_id_claim))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or(JwtValidationError::Invalid)?
            .to_string();

        let role_values = get_claim_path(&claims.extra, &self.config.roles_claim);
        let provider_roles = match role_values {
            Some(Value::Array(values)) => values.iter().filter_map(Value::as_str).collect::<Vec<_>>(),
            Some(Value::String(value)) => vec![value.as_str()],
            _ => Vec::new(),
        };
        let mut roles = Vec::new();
        for provider_role in provider_roles {
            if let Some(role) = self.config.role_mapping.get(provider_role)
                && !roles.contains(role)
            { roles.push(*role); }
        }

        Ok(Identity { client_id, roles })
    }
}

#[derive(Debug, Clone, Copy)]
enum JwtValidationError { Invalid }

fn read_jwks_file(path: &str) -> Result<JwkSet, AuthConfigError> {
    let contents = std::fs::read_to_string(path)
        .map_err(|error| AuthConfigError::JwksFile(error.to_string()))?;
    serde_json::from_str(&contents).map_err(|_| AuthConfigError::InvalidJwksFile)
}

fn jwk_allows_algorithm(jwk: &jsonwebtoken::jwk::Jwk, _alg: Algorithm) -> bool {
    !jwk.common.key_id.as_deref().unwrap_or_default().is_empty()
}

fn get_claim_path<'a>(claims: &'a serde_json::Map<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let first = parts.next()?;
    let mut value = claims.get(first)?;
    for part in parts {
        value = value.get(part)?;
    }
    Some(value)
}

#[derive(Debug, Deserialize)]
struct JwtClaims {
    exp: Option<i64>,
    #[serde(flatten)]
    extra: serde_json::Map<String, Value>,
}

impl JwksCache {
    fn find(&self, kid: &str) -> Option<jsonwebtoken::jwk::Jwk> {
        let set = self.set.read().ok()?;
        set.keys.iter()
            .find(|jwk| jwk.common.key_id.as_deref() == Some(kid))
            .cloned()
    }

    async fn find_and_maybe_refresh(&self, kid: &str) -> Option<jsonwebtoken::jwk::Jwk> {
        if let Some(jwk) = self.find(kid) {
            if matches!(self.source, JwksSource::Url(_))
                && self.loaded_at.read().map(|t| t.elapsed() >= Duration::from_secs(self.cache_seconds)).unwrap_or(false)
            {
                let _ = self.refresh().await;
                if let Some(refreshed) = self.find(kid) { return Some(refreshed); }
            }
            return Some(jwk);
        }

        let can_refresh = self.last_refresh_attempt
            .write()
            .map(|mut last| {
                if last.elapsed() >= Duration::from_secs(1) {
                    *last = Instant::now();
                    true
                } else { false }
            })
            .unwrap_or(false);

        if can_refresh {
            let _ = self.refresh().await;
        }
        self.find(kid)
    }

    async fn refresh(&self) -> Result<(), ()> {
        let set = match &self.source {
            JwksSource::File(path) => read_jwks_file(path).map_err(|_| ())?,
            JwksSource::Url(url) => {
                let response = self.http.get(url).send().await.map_err(|_| ())?;
                if !response.status().is_success() { return Err(()); }
                response.json::<JwkSet>().await.map_err(|_| ())?
            }
        };
        if let Ok(mut cached) = self.set.write() { *cached = set; }
        if let Ok(mut loaded) = self.loaded_at.write() { *loaded = Instant::now(); }
        Ok(())
    }
}

fn jwt_unauthorized(path: &str) -> Response {
    warn!(path = %path, "JWT authentication rejected");
    let mut response = structured_auth_error(
        StatusCode::UNAUTHORIZED,
        "UNAUTHORIZED",
        "Authentication required",
    );
    response.headers_mut().insert(
        axum::http::header::WWW_AUTHENTICATE,
        axum::http::HeaderValue::from_static("Bearer"),
    );
    response
}
