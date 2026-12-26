// SPDX-License-Identifier: GPL-3.0-only
//! Component tests of mutual TLS, enrollment, and renewal (AGT-08).
//!
//! A fake enrollment endpoint (HTTPS, `POST /enroll` and `POST /renew` with the
//! rules of the `internal/pki` package) and a fake `ControllerService` over
//! mutual TLS run in process on loopback ports. Both use a CA that the test
//! makes with rcgen. The real controller runs in `tests/controller_e2e.sh`.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use fps_agent::identity::{Identity, IdentityError, TlsConfig, TokenSource};
use fps_agent::pb::controller_service_server::{ControllerService, ControllerServiceServer};
use fps_agent::pb::{self, session_request};
use fps_agent::session::{serve, Backoff, Config, SessionError};
use http_body_util::{BodyExt as _, Full};
use hyper::service::service_fn;
use hyper::{Request, Response as HttpResponse, StatusCode};
use hyper_util::rt::TokioIo;
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, CertificateSigningRequestParams,
    DistinguishedName, DnType, DnValue, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::WebPkiClientVerifier;
use rustls::RootCertStore;
use rustls_pki_types::PrivatePkcs8KeyDer;
use sha2::{Digest, Sha256};
use tokio::sync::{oneshot, Notify};
use tokio_stream::wrappers::TcpListenerStream;
use tokio_stream::Stream;
use tonic::transport::{Certificate as TonicCert, Identity as TonicIdentity, ServerTlsConfig};
use tonic::{Request as GrpcRequest, Response, Status, Streaming};

const WAIT: Duration = Duration::from_secs(20);
const AGENT: &str = "mtls-agent";

fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn key_pair() -> KeyPair {
    KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("key")
}

/// A test CA.
struct Pki {
    cert: Certificate,
    key: KeyPair,
}

/// A certificate with its key.
struct Leaf {
    cert_pem: String,
    key_pem: String,
    cert_der: rustls_pki_types::CertificateDer<'static>,
    key_der: Vec<u8>,
}

impl Pki {
    fn new(name: &str) -> Self {
        let key = key_pair();
        let mut p = CertificateParams::new(Vec::<String>::new()).expect("ca params");
        p.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, name);
        p.distinguished_name = dn;
        let cert = p.self_signed(&key).expect("ca cert");
        Self { cert, key }
    }

    fn pem(&self) -> String {
        self.cert.pem()
    }

    fn fingerprint(&self) -> [u8; 32] {
        Sha256::digest(self.cert.der().as_ref()).into()
    }

    /// A certificate for `127.0.0.1` with the server authentication usage.
    fn server(&self) -> Leaf {
        let key = key_pair();
        let mut p = CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("server params");
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let cert = p
            .signed_by(&key, &self.cert, &self.key)
            .expect("server cert");
        Leaf {
            cert_pem: cert.pem(),
            key_pem: key.serialize_pem(),
            cert_der: cert.der().clone(),
            key_der: key.serialize_der(),
        }
    }

    /// A client certificate for `id`, as the controller would issue it.
    fn client(&self, id: &str) -> Leaf {
        let key = key_pair();
        let mut p = CertificateParams::new(Vec::<String>::new()).expect("client params");
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, id);
        p.distinguished_name = dn;
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let cert = p
            .signed_by(&key, &self.cert, &self.key)
            .expect("client cert");
        Leaf {
            cert_pem: cert.pem(),
            key_pem: key.serialize_pem(),
            cert_der: cert.der().clone(),
            key_der: key.serialize_der(),
        }
    }

    /// A client certificate for `id` that was valid from two days ago until
    /// one day ago, like that of an agent that was off.
    fn expired_client(&self, id: &str) -> Leaf {
        let key = key_pair();
        let mut p = CertificateParams::new(Vec::<String>::new()).expect("client params");
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, id);
        p.distinguished_name = dn;
        p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let now = time::OffsetDateTime::now_utc();
        p.not_before = now - time::Duration::hours(48);
        p.not_after = now - time::Duration::hours(24);
        let cert = p
            .signed_by(&key, &self.cert, &self.key)
            .expect("client cert");
        Leaf {
            cert_pem: cert.pem(),
            key_pem: key.serialize_pem(),
            cert_der: cert.der().clone(),
            key_der: key.serialize_der(),
        }
    }

    /// Signs the public key of a CSR for client authentication, as the
    /// controller does, and returns the common name and the PEM.
    fn issue(&self, csr_pem: &str) -> (String, String) {
        let mut csr = CertificateSigningRequestParams::from_pem(csr_pem).expect("a valid CSR");
        let cn = match csr.params.distinguished_name.get(&DnType::CommonName) {
            Some(DnValue::Utf8String(s)) => s.clone(),
            Some(DnValue::PrintableString(s)) => s.as_str().to_owned(),
            other => panic!("the CSR has no common name: {other:?}"),
        };
        csr.params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth];
        let cert = csr.signed_by(&self.cert, &self.key).expect("client cert");
        (cn, cert.pem())
    }
}

fn rfc3339(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).expect("after 1970").as_secs() as i64;
    time::OffsetDateTime::from_unix_timestamp(secs)
        .expect("time")
        .format(&time::format_description::well_known::Rfc3339)
        .expect("format")
}

/// What the fake enrollment endpoint saw.
#[derive(Default)]
struct EnrollState {
    tokens: Mutex<HashSet<String>>,
    enrolls: AtomicU32,
    renews: AtomicU32,
    /// The requests whose headers and body arrived, whatever they asked.
    posts: AtomicU32,
    /// The TLS handshakes that completed on the server side.
    handshakes: AtomicU32,
    /// The common name of every CSR.
    names: Mutex<Vec<String>>,
    /// How long after an enrollment `renew_at` lies, in milliseconds.
    renew_after_ms: Mutex<u64>,
    /// While true, a `/renew` request waits before the endpoint counts or
    /// answers it. A test sets it to read the state of the enrollment without
    /// racing the renewal, which the agent starts on its own clock.
    renew_held: AtomicBool,
    /// Wakes the held `/renew` request when `renew_held` clears.
    renew_released: Notify,
    /// Answers every `/renew` with 401, as for a revoked identity.
    revoked: AtomicBool,
    /// Answers every `/renew` with 500.
    broken: AtomicBool,
}

impl EnrollState {
    /// Holds every `/renew` request until [`EnrollState::release_renewals`].
    fn hold_renewals(&self) {
        self.renew_held.store(true, Ordering::SeqCst);
    }

    fn release_renewals(&self) {
        self.renew_held.store(false, Ordering::SeqCst);
        self.renew_released.notify_one();
    }

    async fn renewal_may_proceed(&self) {
        while self.renew_held.load(Ordering::SeqCst) {
            self.renew_released.notified().await;
        }
    }
}

struct Enroller {
    addr: SocketAddr,
    state: Arc<EnrollState>,
}

/// Serves the endpoint on a loopback port. The server certificate comes from
/// `server_pki` and the CA of the certificates that it issues is `issuer`. Like
/// the controller since CTL-31, the endpoint presents the leaf and its CA.
async fn enroller(server_pki: &Pki, issuer: Arc<Pki>, tokens: &[&str]) -> Enroller {
    let leaf = server_pki.server();
    let chain = vec![leaf.cert_der.clone(), server_pki.cert.der().clone()];
    enroller_with_chain(leaf, chain, issuer, tokens).await
}

/// Like [`enroller`] with a leaf and the chain that the endpoint presents.
async fn enroller_with_chain(
    leaf: Leaf,
    chain: Vec<rustls_pki_types::CertificateDer<'static>>,
    issuer: Arc<Pki>,
    tokens: &[&str],
) -> Enroller {
    let verifier = webpki_clients(&issuer);
    serve_enroller(leaf, chain, issuer, tokens, verifier).await
}

/// Refuses an expired client certificate in the handshake, as the controller
/// did before 1.1.1.
fn webpki_clients(issuer: &Pki) -> Arc<dyn ClientCertVerifier> {
    let mut roots = RootCertStore::empty();
    roots.add(issuer.cert.der().clone()).expect("root");
    WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider())
        .allow_unauthenticated()
        .build()
        .expect("client verifier")
}

/// Takes a certificate that expired a day ago, as `POST /renew` does since
/// 1.1.1, by verifying it at a time before that.
#[derive(Debug)]
struct ExpiredAllowed(Arc<dyn ClientCertVerifier>);

impl ClientCertVerifier for ExpiredAllowed {
    fn client_auth_mandatory(&self) -> bool {
        false
    }
    fn root_hint_subjects(&self) -> &[rustls::DistinguishedName] {
        self.0.root_hint_subjects()
    }
    fn verify_client_cert(
        &self,
        end_entity: &rustls_pki_types::CertificateDer<'_>,
        intermediates: &[rustls_pki_types::CertificateDer<'_>],
        now: rustls_pki_types::UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let past = Duration::from_secs(now.as_secs() - 36 * 3600);
        self.0.verify_client_cert(
            end_entity,
            intermediates,
            rustls_pki_types::UnixTime::since_unix_epoch(past),
        )
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls12_signature(message, cert, dss)
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls_pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls13_signature(message, cert, dss)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.supported_verify_schemes()
    }
}

/// The endpoint of a controller since 1.1.1.
async fn renewing_enroller(pki: &Arc<Pki>, tokens: &[&str]) -> Enroller {
    let leaf = pki.server();
    let chain = vec![leaf.cert_der.clone(), pki.cert.der().clone()];
    let verifier = Arc::new(ExpiredAllowed(webpki_clients(pki)));
    serve_enroller(leaf, chain, Arc::clone(pki), tokens, verifier).await
}

async fn serve_enroller(
    leaf: Leaf,
    chain: Vec<rustls_pki_types::CertificateDer<'static>>,
    issuer: Arc<Pki>,
    tokens: &[&str],
    verifier: Arc<dyn ClientCertVerifier>,
) -> Enroller {
    let state = Arc::new(EnrollState::default());
    state
        .tokens
        .lock()
        .expect("tokens")
        .extend(tokens.iter().map(|t| (*t).to_owned()));
    *state.renew_after_ms.lock().expect("renew_after") = 3_600_000;
    let mut config = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_client_cert_verifier(verifier)
        .with_single_cert(chain, PrivatePkcs8KeyDer::from(leaf.key_der.clone()).into())
        .expect("server config");
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let st = Arc::clone(&state);
    tokio::spawn(async move {
        loop {
            let Ok((tcp, _)) = listener.accept().await else {
                return;
            };
            let acceptor = acceptor.clone();
            let st = Arc::clone(&st);
            let issuer = Arc::clone(&issuer);
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else {
                    return;
                };
                st.handshakes.fetch_add(1, Ordering::SeqCst);
                let has_cert = tls.get_ref().1.peer_certificates().is_some();
                let svc = service_fn(move |req| {
                    let st = Arc::clone(&st);
                    let issuer = Arc::clone(&issuer);
                    async move {
                        Ok::<_, std::convert::Infallible>(handle(req, &st, &issuer, has_cert).await)
                    }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(tls), svc)
                    .await;
            });
        }
    });
    Enroller { addr, state }
}

fn reply(status: StatusCode, body: String) -> HttpResponse<Full<Bytes>> {
    HttpResponse::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .expect("response")
}

async fn handle(
    req: Request<hyper::body::Incoming>,
    st: &EnrollState,
    issuer: &Pki,
    has_cert: bool,
) -> HttpResponse<Full<Bytes>> {
    let path = req.uri().path().to_owned();
    let body = req.into_body().collect().await.expect("body").to_bytes();
    st.posts.fetch_add(1, Ordering::SeqCst);
    let json: serde_json::Value = serde_json::from_slice(&body).expect("a JSON body");
    let denied = || {
        reply(
            StatusCode::UNAUTHORIZED,
            r#"{"error":"credentials not accepted"}"#.into(),
        )
    };
    match path.as_str() {
        "/enroll" => {
            let token = json["token"].as_str().expect("token").to_owned();
            if !st.tokens.lock().expect("tokens").remove(&token) {
                return denied();
            }
            st.enrolls.fetch_add(1, Ordering::SeqCst);
        }
        "/renew" => {
            st.renewal_may_proceed().await;
            if st.broken.load(Ordering::SeqCst) {
                return reply(StatusCode::INTERNAL_SERVER_ERROR, "{}".into());
            }
            if !has_cert || st.revoked.load(Ordering::SeqCst) {
                return denied();
            }
            st.renews.fetch_add(1, Ordering::SeqCst);
        }
        _ => return reply(StatusCode::NOT_FOUND, "{}".into()),
    }
    let (cn, cert_pem) = issuer.issue(json["csr_pem"].as_str().expect("csr_pem"));
    st.names.lock().expect("names").push(cn.clone());
    let now = SystemTime::now();
    // The answer to a renewal pushes `renew_at` far out, so the agent renews
    // once. Resetting the delay after reading it would let the answer to the
    // first renewal carry the short delay, and the agent would renew twice.
    let renew_in = if path == "/renew" {
        Duration::from_millis(3_600_000)
    } else {
        Duration::from_millis(*st.renew_after_ms.lock().expect("renew_after"))
    };
    let answer = serde_json::json!({
        "agent_id": cn,
        "certificate_pem": cert_pem,
        "ca_pem": issuer.pem(),
        "not_before": rfc3339(now),
        "not_after": rfc3339(now + Duration::from_secs(7200)),
        "renew_at": rfc3339(now + renew_in),
    });
    reply(StatusCode::OK, answer.to_string())
}

/// What the fake controller saw and how it behaves.
#[derive(Default)]
struct ControllerState {
    /// Whether the peer certificate named the agent, per registration.
    registrations: Mutex<Vec<(String, bool)>>,
    sessions: AtomicU32,
    /// Ends every open session, so the agent dials again.
    end_sessions: Notify,
    /// Answers every `Register` with `UNAUTHENTICATED`.
    unauthenticated: bool,
}

struct Fake(Arc<ControllerState>);

#[tonic::async_trait]
impl ControllerService for Fake {
    async fn register(
        &self,
        req: GrpcRequest<pb::RegisterRequest>,
    ) -> Result<Response<pb::RegisterResponse>, Status> {
        if self.0.unauthenticated {
            return Err(Status::unauthenticated("no identity"));
        }
        let named = req.peer_certs().is_some_and(|certs| {
            certs.iter().any(|c| {
                c.as_ref()
                    .windows(AGENT.len())
                    .any(|w| w == AGENT.as_bytes())
            })
        });
        let id = req.into_inner().agent_id;
        self.0
            .registrations
            .lock()
            .expect("registrations")
            .push((id.clone(), named));
        Ok(Response::new(pb::RegisterResponse {
            controller_id: "fake".into(),
            agent_id: id,
            session_token: "token".into(),
            heartbeat_interval: Some(prost_types::Duration {
                seconds: 0,
                nanos: 200_000_000,
            }),
            heartbeat_timeout: Some(prost_types::Duration {
                seconds: 60,
                nanos: 0,
            }),
        }))
    }

    async fn upload_capture(
        &self,
        _req: GrpcRequest<tonic::Streaming<pb::UploadCaptureRequest>>,
    ) -> Result<Response<pb::UploadCaptureResponse>, Status> {
        Err(Status::unimplemented(
            "the fake controller takes no uploads",
        ))
    }

    type SessionStream =
        Pin<Box<dyn Stream<Item = Result<pb::SessionResponse, Status>> + Send + 'static>>;

    async fn session(
        &self,
        req: GrpcRequest<Streaming<pb::SessionRequest>>,
    ) -> Result<Response<Self::SessionStream>, Status> {
        let mut stream = req.into_inner();
        match stream.message().await?.and_then(|m| m.body) {
            Some(session_request::Body::Open(_)) => {}
            _ => return Err(Status::unauthenticated("open first")),
        }
        self.0.sessions.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move { while let Ok(Some(_)) = stream.message().await {} });
        let state = Arc::clone(&self.0);
        let (end, rx) = tokio::sync::mpsc::channel::<Result<pb::SessionResponse, Status>>(1);
        tokio::spawn(async move {
            state.end_sessions.notified().await;
            drop(end);
        });
        Ok(Response::new(Box::pin(
            tokio_stream::wrappers::ReceiverStream::new(rx),
        )))
    }
}

/// Serves the fake controller over TLS and returns its address. Clients must
/// present a certificate of `client_ca`.
async fn controller(
    server: &Leaf,
    client_ca: &Pki,
    unauthenticated: bool,
) -> (SocketAddr, Arc<ControllerState>) {
    let state = Arc::new(ControllerState {
        unauthenticated,
        ..ControllerState::default()
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    let tls = ServerTlsConfig::new()
        .identity(TonicIdentity::from_pem(&server.cert_pem, &server.key_pem))
        .client_ca_root(TonicCert::from_pem(client_ca.pem()));
    let svc = ControllerServiceServer::new(Fake(Arc::clone(&state)));
    tokio::spawn(async move {
        let _ = tonic::transport::Server::builder()
            .tls_config(tls)
            .expect("tls config")
            .add_service(svc)
            .serve_with_incoming(TcpListenerStream::new(listener))
            .await;
    });
    (addr, state)
}

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("fps-mtls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("write");
}

/// Writes the files of an enrolled agent, valid for an hour and due for
/// renewal in a day.
fn seed_identity(dir: &Path, leaf: &Leaf) {
    std::fs::create_dir_all(dir).expect("cert dir");
    write(&dir.join("agent.crt"), &leaf.cert_pem);
    write(&dir.join("agent.key"), &leaf.key_pem);
    std::fs::set_permissions(
        dir.join("agent.key"),
        std::fs::Permissions::from_mode(0o600),
    )
    .expect("mode");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_secs();
    write(
        &dir.join("identity.json"),
        &format!(
            r#"{{"not_after":{},"renew_at":{}}}"#,
            now + 3600,
            now + 86_400
        ),
    );
}

struct Agent {
    stop: Option<oneshot::Sender<()>>,
    task: tokio::task::JoinHandle<Result<(), SessionError>>,
}

impl Agent {
    fn start(controller: SocketAddr, tls: TlsConfig) -> Self {
        let mut cfg = Config::new(
            format!("https://{controller}"),
            AGENT.into(),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/examples/modules"),
        );
        cfg.tls = Some(tls);
        cfg.redial_limit = Some(Duration::from_secs(3));
        cfg.backoff = Backoff {
            initial: Duration::from_millis(50),
            max: Duration::from_millis(400),
        };
        let (stop, rx) = oneshot::channel::<()>();
        let task = tokio::spawn(serve(cfg, async {
            let _ = rx.await;
        }));
        Self {
            stop: Some(stop),
            task,
        }
    }

    /// Waits for the agent to end on its own.
    async fn ended(self) -> Result<(), SessionError> {
        tokio::time::timeout(WAIT, self.task)
            .await
            .expect("the agent ends within the wait")
            .expect("the agent task")
    }

    async fn shutdown(mut self) {
        if let Some(s) = self.stop.take() {
            let _ = s.send(());
        }
        tokio::time::timeout(WAIT, self.task)
            .await
            .expect("the agent stops")
            .expect("the agent task")
            .expect("a clean stop");
    }
}

async fn wait_for(what: &str, mut cond: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + WAIT;
    while !cond() {
        assert!(std::time::Instant::now() < deadline, "timed out: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn tls(dir: &Path, enroll: SocketAddr) -> TlsConfig {
    TlsConfig {
        ca_file: None,
        ca_sha256: None,
        token: None,
        enroll_address: enroll.to_string(),
        dir: dir.to_owned(),
    }
}

fn permanent(result: Result<(), SessionError>) -> String {
    match result {
        Err(SessionError::Permanent { reason }) => reason,
        other => panic!("want a permanent failure, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_enrolls_with_a_token_registers_and_renews() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["good.token"]).await;
    // The agent renews on its own clock, so the endpoint holds the renewal
    // until the test has read the state of the enrollment. A fixed delay
    // would let a slow start overtake the assertions below, and the renewal
    // would add a second name and replace the certificate under them.
    *enroll.state.renew_after_ms.lock().expect("lock") = 100;
    enroll.state.hold_renewals();
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("enroll");
    write(&dir.path("ca.crt"), &pki.pem());
    write(&dir.path("token"), "good.token\n");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let agent = Agent::start(addr, cfg);

    wait_for("a session over mutual TLS", || {
        ctl.sessions.load(Ordering::SeqCst) == 1
    })
    .await;
    assert_eq!(
        *ctl.registrations.lock().expect("registrations"),
        vec![(AGENT.to_owned(), true)],
        "the controller reads the identity from the certificate"
    );
    assert_eq!(*enroll.state.names.lock().expect("names"), vec![AGENT]);
    assert!(!dir.path("token").exists(), "the token file is deleted");
    let key = dir.path("pki/agent.key");
    let mode = std::fs::metadata(&key).expect("key").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let first = std::fs::read_to_string(dir.path("pki/agent.crt")).expect("cert");

    enroll.state.release_renewals();
    wait_for("the renewal at renew_at", || {
        enroll.state.renews.load(Ordering::SeqCst) == 1
    })
    .await;
    wait_for("the new certificate on disk", || {
        std::fs::read_to_string(dir.path("pki/agent.crt")).is_ok_and(|c| c != first)
    })
    .await;
    // The renewal does not touch the open session.
    assert_eq!(ctl.sessions.load(Ordering::SeqCst), 1);
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 1);
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pinned_fingerprint_replaces_the_ca_file() {
    let pki = Arc::new(Pki::new("pinned ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["good.token"]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("pin");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_sha256 = Some(pki.fingerprint());
    cfg.token = Some(TokenSource::File({
        write(&dir.path("token"), "good.token");
        dir.path("token")
    }));
    let agent = Agent::start(addr, cfg);
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    assert_eq!(
        std::fs::read_to_string(dir.path("pki/ca.pem")).expect("the stored CA"),
        pki.pem()
    );
    agent.shutdown().await;

    // The next start needs neither the token nor the pin: it trusts the stored CA.
    let mut again = tls(&dir.path("pki"), enroll.addr);
    again.ca_sha256 = Some(pki.fingerprint());
    let agent = Agent::start(addr, again);
    wait_for("a second session", || {
        ctl.sessions.load(Ordering::SeqCst) == 2
    })
    .await;
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 1);
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_token_file_replaces_a_certificate_that_the_controller_refuses() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["new.token"]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("new-token");
    write(&dir.path("ca.crt"), &pki.pem());
    // The old certificate is valid on the clock of the agent, but the
    // controller revoked it, which only the controller knows.
    let old = pki.client(AGENT);
    seed_identity(&dir.path("pki"), &old);
    write(&dir.path("token"), "new.token");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let agent = Agent::start(addr, cfg);
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 1);
    assert_ne!(
        std::fs::read_to_string(dir.path("pki/agent.crt")).expect("cert"),
        old.cert_pem
    );
    assert!(!dir.path("token").exists());
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_pin_is_permanent_and_stores_nothing() {
    let pki = Arc::new(Pki::new("real ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["good.token"]).await;
    let (addr, _ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("wrong-pin");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_sha256 = Some(Pki::new("other ca").fingerprint());
    write(&dir.path("token"), "good.token");
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("pinned fingerprint"), "{reason}");
    assert!(!dir.path("pki/agent.key").exists());
    assert!(!dir.path("pki/agent.crt").exists());
    assert!(
        dir.path("token").exists(),
        "the token stays for another try"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_token_is_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["good.token"]).await;
    let (addr, _ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("refused");
    write(&dir.path("ca.crt"), &pki.pem());
    write(&dir.path("token"), "used.token");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("refused the enrollment token"), "{reason}");
    assert!(!dir.path("pki/agent.key").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_certificate_and_no_token_is_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &[]).await;
    let (addr, _ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("no-token");
    write(&dir.path("ca.crt"), &pki.pem());
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    cfg.token = Some(TokenSource::Env("FPS_TEST_NO_SUCH_TOKEN".into()));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("no enrollment token"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_controller_of_another_ca_is_a_permanent_handshake_failure() {
    let agent_ca = Arc::new(Pki::new("agent ca"));
    let rogue = Arc::new(Pki::new("rogue ca"));
    let enroll = enroller(&agent_ca, Arc::clone(&agent_ca), &[]).await;
    // The server certificate comes from the rogue CA.
    let (addr, ctl) = controller(&rogue.server(), &agent_ca, false).await;
    let dir = TestDir::new("rogue-server");
    write(&dir.path("ca.crt"), &agent_ca.pem());
    seed_identity(&dir.path("pki"), &agent_ca.client(AGENT));
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("TLS failure"), "{reason}");
    assert!(reason.contains("UnknownIssuer"), "{reason}");
    assert_eq!(ctl.sessions.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_certificate_that_the_controller_refuses_is_a_permanent_failure() {
    let pki = Arc::new(Pki::new("test ca"));
    let rogue = Pki::new("rogue ca");
    let enroll = enroller(&pki, Arc::clone(&pki), &[]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("rogue-client");
    write(&dir.path("ca.crt"), &pki.pem());
    // The agent holds a certificate that the controller CA did not issue.
    seed_identity(&dir.path("pki"), &rogue.client(AGENT));
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    // Under TLS 1.3 the client finishes its handshake before the server checks
    // the client certificate, so the server's alert races the close of the
    // connection. Either the alert arrives, or the connection closes right
    // after the handshake and before any response, and the agent confirms
    // that with one more dial. Both are permanent.
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("TLS failure"), "{reason}");
    assert_eq!(ctl.sessions.load(Ordering::SeqCst), 0);
}

/// The endpoint presents `chain` and the agent pins `pin`. The agent must end
/// permanently, and the endpoint must never see a request.
async fn pinned_refusal(name: &str, enroll: Enroller, pin: [u8; 32]) -> String {
    let pki = Arc::new(Pki::new("controller ca"));
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new(name);
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_sha256 = Some(pin);
    write(&dir.path("token"), "good.token");
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert_eq!(
        enroll.state.posts.load(Ordering::SeqCst),
        0,
        "the endpoint saw a request, so the token left the agent"
    );
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 0);
    assert!(
        enroll
            .state
            .tokens
            .lock()
            .expect("tokens")
            .contains("good.token"),
        "the endpoint holds the token, which it never received"
    );
    assert!(
        dir.path("token").exists(),
        "the token stays for another try"
    );
    assert!(!dir.path("pki/agent.key").exists());
    assert!(!dir.path("pki/ca.pem").exists());
    assert_eq!(ctl.sessions.load(Ordering::SeqCst), 0);
    reason
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endpoint_whose_chain_has_another_ca_never_sees_the_token() {
    let pinned = Pki::new("pinned ca");
    let rogue = Arc::new(Pki::new("rogue ca"));
    // The rogue endpoint presents its own leaf and its own CA.
    let enroll = enroller(&rogue, Arc::clone(&rogue), &["good.token"]).await;
    let reason = pinned_refusal("pin-other-chain", enroll, pinned.fingerprint()).await;
    assert!(reason.contains("pinned fingerprint"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endpoint_that_presents_only_its_leaf_never_sees_the_token() {
    let pki = Arc::new(Pki::new("pinned ca"));
    let leaf = pki.server();
    let chain = vec![leaf.cert_der.clone()];
    let enroll = enroller_with_chain(leaf, chain, Arc::clone(&pki), &["good.token"]).await;
    let reason = pinned_refusal("pin-leaf-only", enroll, pki.fingerprint()).await;
    assert!(reason.contains("pinned fingerprint"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_leaf_that_does_not_chain_to_the_pinned_ca_never_sees_the_token() {
    // The chain holds the pinned CA, but the leaf is from another CA.
    let pki = Arc::new(Pki::new("pinned ca"));
    let rogue = Pki::new("rogue ca");
    let leaf = rogue.server();
    let chain = vec![leaf.cert_der.clone(), pki.cert.der().clone()];
    let enroll = enroller_with_chain(leaf, chain, Arc::clone(&pki), &["good.token"]).await;
    let reason = pinned_refusal("pin-foreign-leaf", enroll, pki.fingerprint()).await;
    assert!(reason.contains("TLS failure"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pinned_ca_enrolls_when_the_chain_carries_it_and_the_token_arrives_once() {
    let pki = Arc::new(Pki::new("pinned ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &["good.token"]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("pin-ok");
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_sha256 = Some(pki.fingerprint());
    write(&dir.path("token"), "good.token");
    cfg.token = Some(TokenSource::File(dir.path("token")));
    let agent = Agent::start(addr, cfg);
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    assert_eq!(enroll.state.posts.load(Ordering::SeqCst), 1);
    assert!(enroll.state.handshakes.load(Ordering::SeqCst) >= 1);
    agent.shutdown().await;
}

/// Listens like a controller that restarts: the first `closes` connections get
/// a completed TLS handshake with the real server certificate and are then
/// closed before any HTTP/2 byte, and every later connection goes to `real`.
async fn flaky_front(server: &Leaf, ca: &Pki, real: SocketAddr, closes: u32) -> SocketAddr {
    let mut roots = RootCertStore::empty();
    roots.add(ca.cert.der().clone()).expect("root");
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .expect("client verifier");
    let mut config = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![server.cert_der.clone()],
            PrivatePkcs8KeyDer::from(server.key_der.clone()).into(),
        )
        .expect("server config");
    config.alpn_protocols = vec![b"h2".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        let mut seen = 0u32;
        while let Ok((mut tcp, _)) = listener.accept().await {
            seen += 1;
            if seen <= closes {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    if let Ok(tls) = acceptor.accept(tcp).await {
                        // Hold the connection a moment, so the client has
                        // finished its handshake, and then close it.
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        drop(tls);
                    }
                });
                continue;
            }
            tokio::spawn(async move {
                if let Ok(mut up) = tokio::net::TcpStream::connect(real).await {
                    let _ = tokio::io::copy_bidirectional(&mut tcp, &mut up).await;
                }
            });
        }
    });
    addr
}

#[tokio::test(flavor = "multi_thread")]
async fn one_close_after_the_handshake_is_redialed_and_two_in_a_row_are_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &[]).await;
    let server = pki.server();
    let (real, ctl) = controller(&server, &pki, false).await;
    let dir = TestDir::new("flaky");
    write(&dir.path("ca.crt"), &pki.pem());
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));

    // A controller that closes one connection and then serves: the agent
    // redials and registers.
    let once = flaky_front(&server, &pki, real, 1).await;
    let agent = Agent::start(once, cfg.clone());
    wait_for("a session after one close", || {
        ctl.sessions.load(Ordering::SeqCst) == 1
    })
    .await;
    agent.shutdown().await;

    // A controller that closes every connection ends the agent permanently.
    let always = flaky_front(&server, &pki, real, u32::MAX).await;
    let reason = permanent(Agent::start(always, cfg).ended().await);
    assert!(reason.contains("TLS failure"), "{reason}");
    assert!(reason.contains("two dials in a row"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn unauthenticated_is_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &[]).await;
    let (addr, _ctl) = controller(&pki.server(), &pki, true).await;
    let dir = TestDir::new("unauthenticated");
    write(&dir.path("ca.crt"), &pki.pem());
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    let mut cfg = tls(&dir.path("pki"), enroll.addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("UNAUTHENTICATED"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_peer_that_does_not_speak_tls_is_a_permanent_failure() {
    let pki = Arc::new(Pki::new("test ca"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        use tokio::io::AsyncWriteExt as _;
        while let Ok((mut s, _)) = listener.accept().await {
            let _ = s
                .write_all(b"HTTP/1.1 200 OK\r\n\r\nnot tls at all\r\n")
                .await;
        }
    });
    let dir = TestDir::new("plain-peer");
    write(&dir.path("ca.crt"), &pki.pem());
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    let mut cfg = tls(&dir.path("pki"), addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    let reason = permanent(Agent::start(addr, cfg).ended().await);
    assert!(reason.contains("TLS failure"), "{reason}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreachable_controller_is_not_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let dir = TestDir::new("unreachable");
    write(&dir.path("ca.crt"), &pki.pem());
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    // Nothing listens on port 1, so the dials fail until the limit.
    let addr: SocketAddr = "127.0.0.1:1".parse().expect("addr");
    let mut cfg = tls(&dir.path("pki"), addr);
    cfg.ca_file = Some(dir.path("ca.crt"));
    let mut full = Config::new(
        format!("https://{addr}"),
        AGENT.into(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/examples/modules"),
    );
    full.tls = Some(cfg);
    full.redial_limit = Some(Duration::from_millis(300));
    full.backoff = Backoff {
        initial: Duration::from_millis(50),
        max: Duration::from_millis(100),
    };
    let result = serve(full, std::future::pending()).await;
    assert!(
        matches!(result, Err(SessionError::RedialLimit { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn the_scheme_and_the_tls_settings_must_agree() {
    let dir = TestDir::new("scheme");
    let modules =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/examples/modules");
    let https = Config::new("https://127.0.0.1:1".into(), AGENT.into(), modules.clone());
    assert!(matches!(
        serve(https, std::future::pending()).await,
        Err(SessionError::Setup(_))
    ));
    let mut http = Config::new("http://127.0.0.1:1".into(), AGENT.into(), modules);
    http.tls = Some(tls(&dir.path("pki"), "127.0.0.1:2".parse().expect("addr")));
    assert!(matches!(
        serve(http, std::future::pending()).await,
        Err(SessionError::Setup(_))
    ));
}

fn connect(args: &[&str]) -> std::process::Output {
    let modules =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../contracts/examples/modules");
    Command::new(env!("CARGO_BIN_EXE_fps-agent"))
        .arg("connect")
        .args(["--agent-id", AGENT, "--modules"])
        .arg(modules)
        .args(args)
        .output()
        .expect("run fps-agent")
}

#[test]
fn the_binary_ends_with_exit_code_2_and_a_clear_error_on_a_handshake_failure() {
    if fps_agent::require_kernel(&fps_agent::SystemRoot::host()).is_err() {
        return;
    }
    let pki = Pki::new("test ca");
    let dir = TestDir::new("binary");
    write(&dir.path("ca.crt"), &pki.pem());
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    // A server that answers with plain text, where TLS is due.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        use std::io::Write as _;
        while let Ok((mut s, _)) = listener.accept() {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\n\r\nplain\r\n");
        }
    });
    let out = connect(&[
        "--controller",
        &format!("https://{addr}"),
        "--cert-dir",
        &dir.path("pki").to_string_lossy(),
        "--tls-ca",
        &dir.path("ca.crt").to_string_lossy(),
    ]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("fps-agent: error:"), "{stderr}");
    assert!(stderr.contains("TLS failure"), "{stderr}");
}

#[test]
fn the_tls_flags_are_checked_against_the_scheme() {
    let out = connect(&["--controller", "https://127.0.0.1:1"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("--cert-dir"), "{stderr}");

    let out = connect(&[
        "--controller",
        "https://127.0.0.1:1",
        "--cert-dir",
        "/nonexistent/fps-pki",
    ]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("--tls-ca"), "{stderr}");

    let out = connect(&[
        "--controller",
        "http://127.0.0.1:1",
        "--tls-ca",
        "/nonexistent/ca.pem",
    ]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("insecure_plain_grpc"), "{stderr}");

    let out = connect(&[
        "--controller",
        "https://127.0.0.1:1",
        "--cert-dir",
        "/nonexistent/fps-pki",
        "--tls-ca-sha256",
        "abcd",
    ]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("fingerprint"), "{stderr}");
}

/// Replaces the identity on disk by one that expired a day ago.
fn seed_expired(dir: &Path, leaf: &Leaf) {
    seed_identity(dir, leaf);
    let day_ago = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_secs()
        - 24 * 3600;
    write(
        &dir.join("identity.json"),
        &format!(
            r#"{{"not_after":{day_ago},"renew_at":{}}}"#,
            day_ago - 8 * 3600
        ),
    );
}

/// The settings of an agent that holds `dir`/pki and trusts `pki`, with no
/// token anywhere.
fn settings(dir: &TestDir, pki: &Pki, enroll: SocketAddr) -> TlsConfig {
    write(&dir.path("ca.crt"), &pki.pem());
    let mut cfg = tls(&dir.path("pki"), enroll);
    cfg.ca_file = Some(dir.path("ca.crt"));
    cfg.token = Some(TokenSource::File(dir.path("token")));
    cfg
}

// Bug #1015: the computer was off, and the certificate expired meanwhile.
#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_agent_with_an_expired_certificate_comes_back() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("off");
    let old = pki.expired_client(AGENT);
    seed_expired(&dir.path("pki"), &old);
    let agent = Agent::start(addr, settings(&dir, &pki, enroll.addr));
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 1);
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 0);
    assert_ne!(
        std::fs::read_to_string(dir.path("pki/agent.crt")).expect("cert"),
        old.cert_pem
    );
    agent.shutdown().await;
}

// The computer only slept: the process still runs, and its next dial finds
// the certificate expired.
#[tokio::test(flavor = "multi_thread")]
async fn a_running_agent_whose_certificate_expired_comes_back() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("asleep");
    seed_identity(&dir.path("pki"), &pki.client(AGENT));
    let agent = Agent::start(addr, settings(&dir, &pki, enroll.addr));
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    seed_expired(&dir.path("pki"), &pki.expired_client(AGENT));
    ctl.end_sessions.notify_waiters();
    wait_for("a second session", || {
        ctl.sessions.load(Ordering::SeqCst) == 2
    })
    .await;
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 1);
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 0);
    agent.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_renewal_task_renews_an_expired_certificate() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    let dir = TestDir::new("task");
    seed_expired(&dir.path("pki"), &pki.expired_client(AGENT));
    let identity = Arc::new(Identity::new(
        settings(&dir, &pki, enroll.addr),
        AGENT.into(),
    ));
    let task = tokio::spawn({
        let identity = Arc::clone(&identity);
        async move { identity.run_renewals().await }
    });
    wait_for("the renewal", || {
        enroll.state.renews.load(Ordering::SeqCst) == 1
    })
    .await;
    task.abort();
}

/// The agent holds an expired certificate and must end as it did before
/// 1.1.1, with the message that asks for a token.
async fn expired_refusal(dir: &TestDir, pki: &Pki, leaf: &Leaf, enroll: &Enroller) {
    let (addr, ctl) = controller(&pki.server(), pki, false).await;
    seed_expired(&dir.path("pki"), leaf);
    let reason = permanent(
        Agent::start(addr, settings(dir, pki, enroll.addr))
            .ended()
            .await,
    );
    assert!(
        reason.contains("certificate of the agent expired"),
        "{reason}"
    );
    assert!(reason.contains("no enrollment token"), "{reason}");
    assert_eq!(ctl.sessions.load(Ordering::SeqCst), 0);
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 0);
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 0);
    assert_eq!(
        std::fs::read_to_string(dir.path("pki/agent.crt")).expect("cert"),
        leaf.cert_pem
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_revoked_agent_with_an_expired_certificate_stays_out() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    enroll.state.revoked.store(true, Ordering::SeqCst);
    let dir = TestDir::new("revoked-expired");
    expired_refusal(&dir, &pki, &pki.expired_client(AGENT), &enroll).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expired_certificate_of_another_controller_stays_out() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    let dir = TestDir::new("foreign-expired");
    let leaf = Pki::new("other ca").expired_client(AGENT);
    expired_refusal(&dir, &pki, &leaf, &enroll).await;
}

// A new agent with an old controller gets the same answer as before.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_controller_refuses_an_expired_certificate_as_before() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = enroller(&pki, Arc::clone(&pki), &[]).await;
    let dir = TestDir::new("old-controller");
    expired_refusal(&dir, &pki, &pki.expired_client(AGENT), &enroll).await;
}

// The controller may still be starting, or fail for a moment. Neither may end
// the agent, because its unit does not start it again after a permanent error.
#[tokio::test(flavor = "multi_thread")]
async fn a_controller_that_cannot_renew_now_is_not_permanent() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    enroll.state.broken.store(true, Ordering::SeqCst);
    let dir = TestDir::new("starting");
    seed_expired(&dir.path("pki"), &pki.expired_client(AGENT));
    let closed = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr");
    for addr in [closed, enroll.addr] {
        let identity = Identity::new(settings(&dir, &pki, addr), AGENT.into());
        let err: IdentityError = identity.client_tls().await.expect_err("no certificate");
        assert!(!err.is_permanent(), "{err}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_token_comes_before_the_renewal_of_an_expired_certificate() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &["new.token"]).await;
    let (addr, ctl) = controller(&pki.server(), &pki, false).await;
    let dir = TestDir::new("expired-token");
    seed_expired(&dir.path("pki"), &pki.expired_client(AGENT));
    let cfg = settings(&dir, &pki, enroll.addr);
    write(&dir.path("token"), "new.token");
    let agent = Agent::start(addr, cfg);
    wait_for("a session", || ctl.sessions.load(Ordering::SeqCst) == 1).await;
    assert_eq!(enroll.state.enrolls.load(Ordering::SeqCst), 1);
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 0);
    agent.shutdown().await;
}

// The power can be lost between the writes of a renewal. The certificate is
// written first, so what stays is old metadata, which renews again.
#[tokio::test(flavor = "multi_thread")]
async fn a_renewal_that_stops_between_two_writes_renews_again() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    let dir = TestDir::new("torn");
    let old = pki.expired_client(AGENT);
    seed_expired(&dir.path("pki"), &old);
    let meta = std::fs::read_to_string(dir.path("pki/identity.json")).expect("meta");
    // A directory in the place of the temporary file fails that one write.
    std::fs::create_dir_all(dir.path("pki/identity.tmp/x")).expect("blocker");
    let identity = Identity::new(settings(&dir, &pki, enroll.addr), AGENT.into());
    let err = identity.client_tls().await.expect_err("the write fails");
    assert!(!err.is_permanent(), "{err}");
    assert_ne!(
        std::fs::read_to_string(dir.path("pki/agent.crt")).expect("cert"),
        old.cert_pem
    );
    assert_eq!(
        std::fs::read_to_string(dir.path("pki/identity.json")).expect("meta"),
        meta
    );
    std::fs::remove_dir_all(dir.path("pki/identity.tmp")).expect("unblock");
    identity.client_tls().await.expect("renewed again");
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dial_and_the_renewal_task_renew_an_expired_certificate_once() {
    let pki = Arc::new(Pki::new("test ca"));
    let enroll = renewing_enroller(&pki, &[]).await;
    enroll.state.hold_renewals();
    let dir = TestDir::new("together");
    seed_expired(&dir.path("pki"), &pki.expired_client(AGENT));
    let identity = Arc::new(Identity::new(
        settings(&dir, &pki, enroll.addr),
        AGENT.into(),
    ));
    let task = tokio::spawn({
        let identity = Arc::clone(&identity);
        async move { identity.run_renewals().await }
    });
    let dial = tokio::spawn({
        let identity = Arc::clone(&identity);
        async move { identity.client_tls().await.map(|_| ()) }
    });
    // Both are under way while the endpoint holds the first request.
    tokio::time::sleep(Duration::from_millis(500)).await;
    enroll.state.release_renewals();
    dial.await.expect("the dial").expect("renewed");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(enroll.state.renews.load(Ordering::SeqCst), 1);
    task.abort();
}
