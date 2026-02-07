use anyhow::{Result, anyhow};
use base64::Engine;
use rand::{Rng, distributions::Alphanumeric};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::ToSocketAddrs};
use tiny_http::{Response, Server};
use url::Url;

use crate::cache::{self, TokenCache};

const REDIRECT_URI: &str = "http://127.0.0.1:8888/callback";
const LISTEN_ADDR: &str = "127.0.0.1:8888";

const AUTH_URL: &str = "https://accounts.spotify.com/authorize";
const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";

const SCOPE: &str = "user-read-currently-playing user-read-playback-state user-modify-playback-state \
     playlist-read-private playlist-read-collaborative";

const OK_HTML: &str = "<html><body><h3>OK. You can close this window.</h3></body></html>";

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct RefreshResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

pub fn oauth_pkce_login(client_id: &str) -> Result<TokenCache> {
    let verifier = random_string(64);
    let challenge = pkce_challenge(&verifier);
    let state = random_string(24);

    let auth_url = build_auth_url(client_id, &challenge, &state)?;
    open::that(auth_url.as_str())?;

    // Small preflight check (keeps the original behavior)
    let _ = LISTEN_ADDR
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| anyhow!("Invalid listen address: {}", LISTEN_ADDR))?;

    let server = Server::http(LISTEN_ADDR)
        .map_err(|e| anyhow!("Server::http({}) failed: {e}", LISTEN_ADDR))?;

    println!("Waiting for Spotify callback on {} …", REDIRECT_URI);

    let request = server.recv().map_err(|e| anyhow!("HTTP recv error: {e}"))?;

    let params = parse_callback_query(request.url())?;

    // Always answer the browser quickly.
    let _ = request.respond(Response::from_string(OK_HTML));

    let code = params
        .get("code")
        .ok_or_else(|| anyhow!("Missing `code` query parameter in callback"))?
        .to_string();

    let got_state = params
        .get("state")
        .ok_or_else(|| anyhow!("Missing `state` query parameter in callback"))?;

    if got_state != &state {
        return Err(anyhow!("State mismatch (CSRF protection)"));
    }

    let client = Client::new();
    let tr = exchange_code_for_token(&client, client_id, &code, &verifier)?;

    let refresh = tr
        .refresh_token
        .ok_or_else(|| anyhow!("No refresh_token returned — check scopes/flow"))?;

    Ok(TokenCache {
        access_token: tr.access_token,
        refresh_token: refresh,
        expires_in: tr.expires_in,
        obtained_at_unix: cache::unix_now()?,
    })
}

pub fn refresh_access_token(
    client: &Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<(String, u64, Option<String>)> {
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];

    let resp = client.post(TOKEN_URL).form(&form).send()?;
    let status = resp.status();

    if !status.is_success() {
        let body = resp.text().unwrap_or_else(|_| "<no body>".to_string());

        if body.contains(r#""error":"invalid_grant""#) {
            return Err(anyhow!("SPOTIFY_INVALID_GRANT: {status} body={body}"));
        }

        return Err(anyhow!("Token refresh failed: {status} body={body}"));
    }

    let rr: RefreshResponse = resp.json()?;
    Ok((rr.access_token, rr.expires_in, rr.refresh_token))
}

// -----------------------
// Helpers
// -----------------------

fn build_auth_url(client_id: &str, challenge: &str, state: &str) -> Result<Url> {
    let mut url = Url::parse(AUTH_URL)?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", REDIRECT_URI)
        .append_pair("scope", SCOPE)
        .append_pair("state", state)
        .append_pair("code_challenge_method", "S256")
        .append_pair("code_challenge", challenge)
        .append_pair("show_dialog", "true");
    Ok(url)
}

fn parse_callback_query(request_path: &str) -> Result<HashMap<String, String>> {
    // tiny_http gives us only the path + query (e.g. "/callback?code=...&state=..."),
    // so we add the scheme/host to parse it with Url.
    let full = format!("http://{LISTEN_ADDR}{request_path}");
    let parsed = Url::parse(&full)?;
    Ok(parsed.query_pairs().into_owned().collect())
}

fn exchange_code_for_token(
    client: &Client,
    client_id: &str,
    code: &str,
    verifier: &str,
) -> Result<TokenResponse> {
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", REDIRECT_URI),
        ("client_id", client_id),
        ("code_verifier", verifier),
    ];

    let tr: TokenResponse = client
        .post(TOKEN_URL)
        .form(&form)
        .send()?
        .error_for_status()?
        .json()?;

    Ok(tr)
}

fn pkce_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let hash = hasher.finalize();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hash)
}

fn random_string(len: usize) -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(len)
        .map(char::from)
        .collect()
}
