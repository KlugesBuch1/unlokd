use crate::auth::models::{OAuthParseError, parse_oauth_response};
use crate::error::Error;

pub const DEFAULT_CLIENT_ID: &str = "000000004424da1f";

const AUTHORIZE_URL: &str = "https://login.live.com/oauth20_authorize.srf";
const TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
const DESKTOP_REDIRECT: &str = "https://login.live.com/oauth20_desktop.srf";
const SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";

pub fn authorization_url(client_id: &str) -> String {
    let client_id = resolve_client_id(client_id);
    let mut url = reqwest::Url::parse(AUTHORIZE_URL).expect("authorize url");
    url.query_pairs_mut()
        .append_pair("client_id", &client_id)
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", DESKTOP_REDIRECT)
        .append_pair("response_mode", "query")
        .append_pair("scope", SCOPE)
        .append_pair("prompt", "select_account");
    url.into()
}

pub fn authorization_code_from_redirect(url: &str) -> Option<Result<String, Error>> {
    let url = reqwest::Url::parse(url).ok()?;
    let mut code = None;
    let mut error = None;
    let mut description = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            "error_description" => description = Some(value.into_owned()),
            _ => {}
        }
    }
    if code.as_ref().is_none_or(|value| value.is_empty())
        && error.as_ref().is_none_or(|value| value.is_empty())
        && description.as_ref().is_none_or(|value| value.is_empty())
    {
        return None;
    }
    if let Some(code) = code.filter(|value| !value.is_empty())
        && error.as_ref().is_none_or(|value| value.is_empty())
    {
        return Some(Ok(code));
    }
    Some(Err(Error::OAuth(
        description
            .filter(|value| !value.is_empty())
            .or(error)
            .unwrap_or_else(|| "sign-in failed".into()),
    )))
}

pub async fn exchange_authorization_code(
    client_id: &str,
    code: &str,
) -> Result<crate::auth::MicrosoftOAuthResponse, Error> {
    if code.is_empty() {
        return Err(Error::OAuth("authorization code is empty".into()));
    }
    let client_id = resolve_client_id(client_id);
    let response = reqwest::Client::new()
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("redirect_uri", DESKTOP_REDIRECT),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("scope", SCOPE),
        ])
        .send()
        .await?
        .text()
        .await?;
    let mut token = parse_oauth_response(&response).map_err(|err| match err {
        OAuthParseError::OAuth(oauth) => oauth_failure(oauth),
        OAuthParseError::Json(err) => err.into(),
    })?;
    token.client_id = client_id;
    Ok(token)
}

pub async fn interactive_sign_in() -> Result<crate::auth::MicrosoftOAuthResponse, Error> {
    let client_id = resolve_client_id("");
    let url = authorization_url(&client_id);
    let code = tokio::task::spawn_blocking(move || crate::auth::browser::capture_code(&url))
        .await
        .map_err(|err| Error::OAuth(format!("sign-in window stopped: {err}")))??;
    exchange_authorization_code(&client_id, &code).await
}

pub async fn refresh_token_grant(
    refresh_token: &str,
) -> Result<crate::auth::MicrosoftOAuthResponse, Error> {
    if refresh_token.is_empty() {
        return Err(Error::OAuth("refresh token is empty".into()));
    }
    let client_id = resolve_client_id("");
    let response = reqwest::Client::new()
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
            ("scope", SCOPE),
        ])
        .send()
        .await?
        .text()
        .await?;
    let mut token = parse_oauth_response(&response).map_err(|err| match err {
        OAuthParseError::OAuth(oauth) => oauth_failure(oauth),
        OAuthParseError::Json(err) => err.into(),
    })?;
    token.client_id = client_id;
    Ok(token)
}

pub(crate) fn oauth_failure(err: crate::auth::models::MicrosoftOAuthError) -> Error {
    if err.error == "invalid_grant" {
        Error::InvalidGrant
    } else {
        Error::OAuth(err.error_description.unwrap_or(err.error))
    }
}

pub(crate) fn resolve_client_id(explicit: &str) -> String {
    if let Ok(from_env) = std::env::var("UNLOKD_OAUTH_CLIENT_ID") {
        let from_env = from_env.trim();
        if !from_env.is_empty() {
            return from_env.to_owned();
        }
    }
    let explicit = explicit.trim();
    if !explicit.is_empty() {
        return explicit.to_owned();
    }
    DEFAULT_CLIENT_ID.to_owned()
}
