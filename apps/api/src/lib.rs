use std::{net::SocketAddr, num::NonZeroU32, time::Duration};

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Extension, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use gta6rp_update_engine::{
    RELEASE_KEY_ID, ReleaseChannel, ReleaseMetadata, SigningKeyHandle, Version, parse_version,
    sign_release_metadata, validate_secure_url_str,
};
use serde::Serialize;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceBuilder;
use tower_governor::{GovernorLayer, governor::GovernorConfigBuilder};
use tower_http::{
    cors::CorsLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, RequestId, SetRequestIdLayer},
    trace::TraceLayer,
};
use tracing::info_span;

mod auth;
pub mod contracts;

/// Release signing key material held by the server process.
///
/// The key never leaves the server: the client only receives the matching
/// verification key. The raw bytes are kept instead of a
/// [`SigningKeyHandle`] because that type is deliberately not cloneable.
#[derive(Clone)]
pub struct ReleaseSigningKey {
    key_id: String,
    bytes: [u8; 32],
}

impl ReleaseSigningKey {
    /// Parse a hex-encoded private seed.
    ///
    /// The value is the Ed25519 private seed: it can sign releases but cannot
    /// verify them. It stays on the server and never leaves the process.
    ///
    /// # Errors
    /// Returns an error when the value is not valid hex, not 32 bytes long, or
    /// when the key ID is not acceptable.
    pub fn from_hex(
        key_id: &str,
        hex_key: &str,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let bytes =
            hex::decode(hex_key.trim()).map_err(|_| "release signing key must be hex-encoded")?;
        let bytes: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "release signing key must be 32 bytes long")?;
        // Validate the key material and the key ID at configuration time, so
        // a misconfiguration is reported at startup instead of at request time.
        SigningKeyHandle::from_bytes(key_id, &bytes)
            .map_err(|_| "release signing key ID or material is invalid")?;
        Ok(Self {
            key_id: key_id.to_owned(),
            bytes,
        })
    }

    /// The hex-encoded public key that clients use to verify releases.
    ///
    /// # Errors
    /// Returns an error when the stored key material is not usable.
    pub fn verification_key_hex(&self) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
        let handle = self
            .handle()
            .ok_or_else(|| "release signing key is invalid".to_owned())?;
        Ok(hex::encode(handle.verification_key().as_bytes()))
    }

    /// Build a signing handle for one operation.
    fn handle(&self) -> Option<SigningKeyHandle> {
        SigningKeyHandle::from_bytes(&self.key_id, &self.bytes).ok()
    }
}

#[derive(Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub allowed_origin: HeaderValue,
    /// Key used to sign launcher release metadata. When absent, the release
    /// endpoint reports that release publishing is not configured.
    pub release_signing_key: Option<ReleaseSigningKey>,
    database_url: String,
    requests_per_second: NonZeroU32,
    burst_size: NonZeroU32,
}

impl Config {
    /// Read API settings from the process environment.
    ///
    /// # Errors
    /// Returns an error if `DATABASE_URL` is missing, or if an address, origin, or rate limit is invalid.
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let bind_addr = env_or("API_BIND_ADDR", "127.0.0.1:8080").parse()?;
        let allowed_origin =
            HeaderValue::from_str(&env_or("API_ALLOWED_ORIGIN", "http://localhost:3000"))?;
        let database_url = std::env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL must be set to connect to PostgreSQL")?;
        let requests_per_second = parse_nonzero("API_RATE_LIMIT_PER_SECOND", "5")?;
        if u32::from(requests_per_second) > 1_000 {
            return Err("API_RATE_LIMIT_PER_SECOND must not exceed 1000".into());
        }
        let burst_size = parse_nonzero("API_RATE_LIMIT_BURST", "20")?;
        let release_signing_key = release_signing_key_from_env()?;

        Ok(Self {
            bind_addr,
            allowed_origin,
            release_signing_key,
            database_url,
            requests_per_second,
            burst_size,
        })
    }
}

/// Read the release signing key from the environment.
///
/// The key never leaves the server process; the client only receives the
/// matching verification key.
fn release_signing_key_from_env()
-> Result<Option<ReleaseSigningKey>, Box<dyn std::error::Error + Send + Sync>> {
    let Ok(hex_key) = std::env::var(RELEASE_SIGNING_KEY_ENV) else {
        return Ok(None);
    };
    let key_id = signing_key_id_from(std::env::var(RELEASE_SIGNING_KEY_ID_ENV).ok().as_deref())?;
    let key = ReleaseSigningKey::from_hex(&key_id, &hex_key).map_err(|error| {
        format!(
            "{RELEASE_SIGNING_KEY_ENV} must be a hex-encoded 32-byte key with a valid key ID ({RELEASE_SIGNING_KEY_ID_ENV}): {error}"
        )
    })?;
    Ok(Some(key))
}

/// Resolve the signing key ID from the environment value.
///
/// A missing variable means the default key ID; a value that is empty or
/// only whitespace is a configuration error, so a misconfigured key ID is
/// reported at startup instead of producing signatures nobody can trust.
fn signing_key_id_from(
    env_value: Option<&str>,
) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    match env_value {
        Some(value) => {
            let value = value.trim();
            if value.is_empty() {
                Err(format!("{RELEASE_SIGNING_KEY_ID_ENV} must not be empty").into())
            } else {
                Ok(value.to_owned())
            }
        }
        None => Ok(RELEASE_KEY_ID.to_owned()),
    }
}

/// The public release verification key, derived from the configured signing
/// key.
///
/// Operators use it to configure clients: the launcher only needs the public
/// half of the key pair.
///
/// # Errors
/// Returns an error when no signing key is configured or it is invalid.
pub fn release_verification_key_hex_from_env()
-> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let key = release_signing_key_from_env()?
        .ok_or("GTA6RP_RELEASE_SIGNING_KEY must be set to derive the release verification key")?;
    key.verification_key_hex()
}

/// Construct the API router and its request middleware.
///
/// # Errors
/// Returns an error if the rate-limit settings cannot form a governor quota.
pub fn app(config: &Config, pool: PgPool) -> Result<Router, std::io::Error> {
    let rate_limit = GovernorConfigBuilder::default()
        .per_millisecond(u64::from((1_000 / config.requests_per_second).max(1)))
        .burst_size(config.burst_size.get())
        .finish()
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid rate limit configuration",
            )
        })?;

    let limiter = rate_limit.limiter().clone();
    let login_rate_limit = GovernorConfigBuilder::default()
        .per_second(12)
        .burst_size(5)
        .finish()
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid login rate limit configuration",
            )
        })?;
    let login_limiter = login_rate_limit.limiter().clone();
    tokio::spawn(async move {
        let mut cleanup = tokio::time::interval(Duration::from_secs(60));
        loop {
            cleanup.tick().await;
            limiter.retain_recent();
            login_limiter.retain_recent();
        }
    });

    let cors = CorsLayer::new()
        .allow_origin(config.allowed_origin.clone())
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::HeaderName::from_static("x-request-id"),
        ])
        .max_age(Duration::from_secs(600));

    let login_route = Router::new()
        .route("/api/v1/auth/login", axum::routing::post(auth::login))
        .route_layer(
            GovernorLayer::new(login_rate_limit).error_handler(|_error| {
                ApiError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "rate_limited",
                    "Login rate limit exceeded",
                    None,
                )
                .into_response()
            }),
        );

    Ok(Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/launcher/release", get(launcher_release))
        .route("/api/v1/openapi.yaml", get(openapi))
        .route("/api/v1/auth/register", axum::routing::post(auth::register))
        .route("/api/v1/auth/refresh", axum::routing::post(auth::refresh))
        .route("/api/v1/auth/logout", axum::routing::post(auth::logout))
        .route("/api/v1/users/me", get(auth::current_user))
        .merge(login_route)
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(
            ServiceBuilder::new()
                .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
                .layer(PropagateRequestIdLayer::x_request_id())
                .layer(
                    TraceLayer::new_for_http().make_span_with(|request: &Request<Body>| {
                        info_span!(
                            "http_request",
                            method = %request.method(),
                            path = %request.uri().path(),
                        )
                    }),
                )
                .layer(cors)
                .layer(DefaultBodyLimit::max(16 * 1024))
                .layer(Extension(config.release_signing_key.clone()))
                .layer(GovernorLayer::new(rate_limit).error_handler(|_error| {
                    ApiError::new(
                        StatusCode::TOO_MANY_REQUESTS,
                        "rate_limited",
                        "Request rate limit exceeded",
                        None,
                    )
                    .into_response()
                })),
        )
        .with_state(pool))
}

async fn openapi() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/yaml; charset=utf-8")],
        include_str!("../../../docs/api/openapi.yaml"),
    )
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    service: &'static str,
    version: &'static str,
}

async fn health(
    State(pool): State<PgPool>,
    Extension(request_id): Extension<RequestId>,
) -> Result<Json<HealthResponse>, ApiError> {
    sqlx::query("SELECT 1").execute(&pool).await.map_err(|_| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "database_unavailable",
            "The database is unavailable",
            request_id.header_value().to_str().ok().map(str::to_owned),
        )
    })?;

    Ok(Json(HealthResponse {
        status: "ok",
        service: "gta6rp-api",
        version: env!("CARGO_PKG_VERSION"),
    }))
}

/// Environment variable holding the hex-encoded release signing key.
const RELEASE_SIGNING_KEY_ENV: &str = "GTA6RP_RELEASE_SIGNING_KEY";
/// Environment variable holding the key ID used to sign releases.
///
/// The key ID is part of the signature, so the rotation moves the server to a
/// new key ID while the clients still trust the old key.
const RELEASE_SIGNING_KEY_ID_ENV: &str = "GTA6RP_RELEASE_SIGNING_KEY_ID";
/// Environment variable holding the version of the published release.
const RELEASE_VERSION_ENV: &str = "GTA6RP_RELEASE_VERSION";
/// Environment variable holding the URL of the release package.
const RELEASE_URL_ENV: &str = "GTA6RP_RELEASE_URL";
/// Environment variable holding the size of the release package in bytes.
const RELEASE_SIZE_ENV: &str = "GTA6RP_RELEASE_SIZE";
/// Environment variable holding the SHA-256 digest of the release package.
const RELEASE_SHA256_ENV: &str = "GTA6RP_RELEASE_SHA256";

/// Current launcher release metadata.
///
/// The metadata is signed with the server-side signing key before it leaves
/// the API. The client verifies the signature against its own verification key
/// before trusting the version, size, or download URL.
///
/// The release itself is a synthetic fixture configured through the
/// environment, so the whole chain can be exercised locally without a
/// publishing backend.
async fn launcher_release(
    Extension(signing_key): Extension<Option<ReleaseSigningKey>>,
) -> Result<Json<ReleaseMetadata>, ApiError> {
    let Some(signing_key) = signing_key.and_then(|key| key.handle()) else {
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "release_not_configured",
            "Launcher release signing is not configured",
            None,
        ));
    };

    let mut metadata = release_fixture().map_err(|message| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "release_invalid_configuration",
            "Launcher release configuration is invalid",
            Some(message),
        )
    })?;

    sign_release_metadata(&mut metadata, &signing_key).map_err(|_| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "release_signing_failed",
            "Launcher release metadata could not be signed",
            None,
        )
    })?;

    Ok(Json(metadata))
}

/// The release the API publishes.
///
/// Every field has a synthetic default, so the API starts without any
/// configuration. The environment overrides them for local testing. A value
/// that is set but cannot be used is an error: the API does not publish a
/// release that the clients would reject.
///
/// # Errors
/// Returns a description of the problem when the configuration is invalid.
fn release_fixture() -> Result<ReleaseMetadata, String> {
    release_fixture_from(
        std::env::var(RELEASE_VERSION_ENV).ok(),
        std::env::var(RELEASE_URL_ENV).ok(),
        std::env::var(RELEASE_SIZE_ENV).ok(),
        std::env::var(RELEASE_SHA256_ENV).ok(),
    )
}

/// Build the release metadata from the configured values.
///
/// # Errors
/// Returns a description of the problem when a value cannot be used.
fn release_fixture_from(
    version: Option<String>,
    manifest_url: Option<String>,
    size: Option<String>,
    sha256: Option<String>,
) -> Result<ReleaseMetadata, String> {
    let version = match version {
        Some(value) => parse_version(&value)
            .map_err(|error| format!("{RELEASE_VERSION_ENV} is not a valid version: {error}"))?,
        None => Version {
            major: 0,
            minor: 2,
            patch: 0,
            pre: None,
            build: None,
        },
    };

    let manifest_url = manifest_url
        .unwrap_or_else(|| "https://cdn.example.invalid/objects/launcher-0.2.0.zip".to_owned());
    validate_secure_url_str(&manifest_url)
        .map_err(|error| format!("{RELEASE_URL_ENV} is not usable: {error}"))?;

    let size = match size {
        Some(value) => value
            .trim()
            .parse::<u64>()
            .map_err(|_| format!("{RELEASE_SIZE_ENV} is not a number of bytes"))?,
        None => 10_485_760,
    };

    let sha256 = sha256.unwrap_or_else(|| "a".repeat(64));
    if sha256.len() != 64
        || !sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(format!(
            "{RELEASE_SHA256_ENV} must be a lowercase SHA-256 digest of 64 hex characters"
        ));
    }

    Ok(ReleaseMetadata {
        version,
        channel: ReleaseChannel::Stable,
        manifest_url,
        size,
        sha256,
        release_notes_url: Some("https://cdn.example.invalid/notes-0.2.0.md".to_owned()),
        min_supported_version: Some(Version {
            major: 0,
            minor: 1,
            patch: 0,
            pre: None,
            build: None,
        }),
        signature: None,
    })
}

async fn not_found(request: Request) -> Response {
    error_for_request(
        &request,
        StatusCode::NOT_FOUND,
        "not_found",
        "The requested resource was not found",
    )
}

async fn method_not_allowed(request: Request) -> Response {
    error_for_request(
        &request,
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "The HTTP method is not allowed for this resource",
    )
}

fn error_for_request(
    request: &Request,
    status: StatusCode,
    code: &'static str,
    message: &'static str,
) -> Response {
    let request_id = request_id(request);

    ApiError::new(status, code, message, request_id).into_response()
}

fn request_id(request: &Request) -> Option<String> {
    request
        .extensions()
        .get::<RequestId>()
        .and_then(|id| id.header_value().to_str().ok())
        .map(str::to_owned)
}

pub(crate) struct ApiError {
    status: StatusCode,
    body: contracts::ErrorEnvelope,
}

impl ApiError {
    pub(crate) fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
        request_id: Option<String>,
    ) -> Self {
        Self {
            status,
            body: contracts::ErrorEnvelope {
                error: contracts::ErrorDetails {
                    code,
                    message,
                    request_id,
                },
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn parse_nonzero(
    name: &str,
    default: &str,
) -> Result<NonZeroU32, Box<dyn std::error::Error + Send + Sync>> {
    let value = env_or(name, default).parse::<u32>()?;
    NonZeroU32::new(value).ok_or_else(|| format!("{name} must be greater than zero").into())
}

/// Bind the configured listener and serve requests until Ctrl+C is received.
///
/// # Errors
/// Returns an error if the listener cannot bind or serving the API fails.
pub async fn serve(config: Config) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!().run(&pool).await?;

    let listener = tokio::net::TcpListener::bind(config.bind_addr).await?;
    tracing::info!(address = %config.bind_addr, "API listener started");

    axum::serve(
        listener,
        app(&config, pool)?.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    Ok(())
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for shutdown signal");
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, extract::ConnectInfo, http::Request};
    use gta6rp_update_engine::{
        SigningKeyHandle, UpdateChecker, VerificationKey, VerificationKeySet,
    };
    use tower::ServiceExt;

    use super::*;

    /// A configuration that never touches the database.
    fn test_config(release_signing_key: Option<ReleaseSigningKey>) -> Config {
        Config {
            bind_addr: "127.0.0.1:0".parse().expect("address"),
            allowed_origin: HeaderValue::from_static("http://localhost:3000"),
            release_signing_key,
            database_url: "postgres://postgres:postgres@127.0.0.1:5432/postgres".to_owned(),
            requests_per_second: NonZeroU32::new(1_000).expect("rate limit"),
            burst_size: NonZeroU32::new(100).expect("burst size"),
        }
    }

    /// A pool that connects lazily; the release endpoint does not use it.
    fn lazy_pool() -> PgPool {
        PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:5432/postgres")
            .expect("lazy pool")
    }

    /// A signing key and the matching verification key.
    ///
    /// The server holds the private seed; the client receives the public key.
    fn key_pair() -> (ReleaseSigningKey, VerificationKey) {
        let (signing, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let hex_key = hex::encode(signing.seed_bytes());
        let key = ReleaseSigningKey::from_hex(RELEASE_KEY_ID, &hex_key).expect("release key");
        (key, verification)
    }

    /// A request for the release endpoint.
    ///
    /// The rate limiter keys requests by peer address, so the tests provide
    /// the same extension the real server adds.
    fn release_request() -> Request<Body> {
        let mut request = Request::get("/api/v1/launcher/release")
            .body(Body::empty())
            .expect("request");
        request
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 40_000))));
        request
    }

    #[tokio::test]
    async fn release_endpoint_returns_signed_metadata() {
        let (key, verification) = key_pair();
        let router = app(&test_config(Some(key)), lazy_pool()).expect("router");

        let response = router.oneshot(release_request()).await.expect("response");

        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let metadata: ReleaseMetadata = serde_json::from_slice(&body).expect("release metadata");

        assert!(metadata.signature.is_some(), "metadata must be signed");
        let checker = UpdateChecker::new(Some(verification));
        assert!(
            checker.verify_signature(&metadata).is_ok(),
            "signature must verify against the client key"
        );
    }

    #[tokio::test]
    async fn release_endpoint_signs_with_the_configured_key_id() {
        let (_old_signing, old_verification) =
            SigningKeyHandle::generate("release-key-1").expect("old key pair");
        let (signing, new_verification) =
            SigningKeyHandle::generate("release-key-2").expect("new key pair");
        let key = ReleaseSigningKey::from_hex("release-key-2", &hex::encode(signing.seed_bytes()))
            .expect("release key");
        let router = app(&test_config(Some(key)), lazy_pool()).expect("router");

        let response = router.oneshot(release_request()).await.expect("response");
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let metadata: ReleaseMetadata = serde_json::from_slice(&body).expect("release metadata");

        let signature = metadata.signature.as_ref().expect("signature");
        assert_eq!(
            signature.key_id, "release-key-2",
            "the signature must name the configured key ID"
        );

        let trusted = VerificationKeySet::from_keys(vec![old_verification, new_verification])
            .expect("trusted keys");
        let checker = UpdateChecker::with_trusted_keys(trusted);
        assert!(
            checker.verify_signature(&metadata).is_ok(),
            "a client that trusts both keys must accept the rotated signature"
        );
    }

    #[tokio::test]
    async fn release_endpoint_rejects_a_foreign_verification_key() {
        let (key, _verification) = key_pair();
        let (_other_signing, other_verification) =
            SigningKeyHandle::generate(RELEASE_KEY_ID).expect("foreign key pair");
        let router = app(&test_config(Some(key)), lazy_pool()).expect("router");

        let response = router.oneshot(release_request()).await.expect("response");

        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let metadata: ReleaseMetadata = serde_json::from_slice(&body).expect("release metadata");

        let checker = UpdateChecker::new(Some(other_verification));
        assert!(
            checker.verify_signature(&metadata).is_err(),
            "a foreign key must not verify the metadata"
        );
    }

    #[tokio::test]
    async fn release_endpoint_reports_missing_signing_key() {
        let router = app(&test_config(None), lazy_pool()).expect("router");

        let response = router.oneshot(release_request()).await.expect("response");

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = axum::body::to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("body");
        let envelope: serde_json::Value = serde_json::from_slice(&body).expect("error envelope");
        assert_eq!(envelope["error"]["code"], "release_not_configured");
    }

    #[test]
    fn release_key_requires_valid_hex_of_the_right_length() {
        assert!(ReleaseSigningKey::from_hex(RELEASE_KEY_ID, &"ab".repeat(32)).is_ok());
        assert!(ReleaseSigningKey::from_hex(RELEASE_KEY_ID, "not hex").is_err());
        assert!(ReleaseSigningKey::from_hex(RELEASE_KEY_ID, &"ab".repeat(16)).is_err());
    }

    #[test]
    fn the_release_configuration_is_checked() {
        assert!(
            release_fixture_from(None, None, None, None).is_ok(),
            "the defaults have to be usable"
        );
        assert!(
            release_fixture_from(Some("0.3.0".to_owned()), None, None, None).is_ok(),
            "a valid version has to be accepted"
        );
    }

    #[test]
    fn an_unusable_release_configuration_is_rejected() {
        let cases = [
            (
                Some("not-a-version".to_owned()),
                None,
                None,
                None,
                "version",
            ),
            (
                None,
                Some("http://cdn.example.invalid/launcher.zip".to_owned()),
                None,
                None,
                "URL",
            ),
            (None, None, Some("many".to_owned()), None, "number"),
            (None, None, None, Some("A".repeat(64)), "digest"),
            (None, None, None, Some("ab".repeat(16)), "digest"),
        ];
        for (version, url, size, digest, expected) in cases {
            let error = release_fixture_from(version, url, size, digest)
                .expect_err("an unusable configuration must be rejected");
            assert!(
                error.contains(expected),
                "unexpected error: {error} (expected {expected})"
            );
        }
    }

    #[test]
    fn the_signing_key_id_comes_from_the_environment_or_the_default() {
        assert_eq!(
            signing_key_id_from(None).expect("default key ID"),
            RELEASE_KEY_ID,
            "a missing variable means the default key ID"
        );
        assert_eq!(
            signing_key_id_from(Some(" release-key-2 ")).expect("a padded key ID"),
            "release-key-2",
            "the key ID is trimmed"
        );
        assert!(signing_key_id_from(Some("")).is_err());
        assert!(signing_key_id_from(Some("   ")).is_err());
    }

    #[test]
    fn verification_key_is_the_public_half_of_the_pair() {
        let (signing, verification) = SigningKeyHandle::generate(RELEASE_KEY_ID).expect("key pair");
        let key = ReleaseSigningKey::from_hex(RELEASE_KEY_ID, &hex::encode(signing.seed_bytes()))
            .expect("release key");

        let public_hex = key.verification_key_hex().expect("verification key");
        assert_eq!(
            public_hex,
            hex::encode(verification.as_bytes()),
            "the published key must be the public half"
        );
    }
}
