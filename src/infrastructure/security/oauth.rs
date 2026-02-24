use async_trait::async_trait;
use oauth2::{
    basic::BasicClient, reqwest::async_http_client, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken,
    RedirectUrl, RevocationUrl, Scope, TokenResponse, TokenUrl,
};
use serde::{Deserialize, Serialize};

use crate::{
    config::AppConfig,
    domain::{
        security::{ClientType, OAuthStrategyFacade},
        DomainError, OAuthProvider, OAuthState, OAuthUser,
    },
};

#[derive(Debug, Serialize, Deserialize)]
struct GitHubUser {
    pub id: i64,
    pub login: String,
    pub email: Option<String>,
    pub name: Option<String>,
    pub avatar_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct GitHubEmail {
    pub email: String,
    pub primary: bool,
    pub verified: bool,
    pub visibility: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GoogleUser {
    pub sub: String,
    pub email: String,
    pub email_verified: bool,
    pub name: Option<String>,
    pub given_name: Option<String>,
    pub family_name: Option<String>,
    pub picture: Option<String>,
}

pub struct OAuthStrategyFacadeImpl {
    github_client_web: BasicClient,
    github_client_cli: BasicClient,
    google_client_web: BasicClient,
    google_client_cli: BasicClient,
}

impl OAuthStrategyFacadeImpl {
    pub fn new(config: &AppConfig) -> Self {
        let github_client_web = BasicClient::new(
            ClientId::new(config.oauth.github_web.client_id.clone()),
            Some(ClientSecret::new(config.oauth.github_web.client_secret.clone())),
            AuthUrl::new("https://github.com/login/oauth/authorize".to_string()).unwrap(),
            Some(TokenUrl::new("https://github.com/login/oauth/access_token".to_string()).unwrap()),
        )
        .set_redirect_uri(RedirectUrl::new(config.oauth.github_web.redirect_url.clone()).unwrap());

        let github_client_cli = BasicClient::new(
            ClientId::new(config.oauth.github_cli.client_id.clone()),
            Some(ClientSecret::new(config.oauth.github_cli.client_secret.clone())),
            AuthUrl::new("https://github.com/login/oauth/authorize".to_string()).unwrap(),
            Some(TokenUrl::new("https://github.com/login/oauth/access_token".to_string()).unwrap()),
        )
        .set_redirect_uri(RedirectUrl::new(config.oauth.github_cli.redirect_url.clone()).unwrap());

        let google_client_web = BasicClient::new(
            ClientId::new(config.oauth.google_web.client_id.clone()),
            Some(ClientSecret::new(config.oauth.google_web.client_secret.clone())),
            AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string()).unwrap(),
            Some(TokenUrl::new("https://oauth2.googleapis.com/token".to_string()).unwrap()),
        )
        .set_redirect_uri(RedirectUrl::new(config.oauth.google_web.redirect_url.clone()).unwrap())
        .set_revocation_uri(
            RevocationUrl::new("https://oauth2.googleapis.com/revoke".to_string())
                .expect("Invalid revocation endpoint URL"),
        );

        let google_client_cli = BasicClient::new(
            ClientId::new(config.oauth.google_cli.client_id.clone()),
            Some(ClientSecret::new(config.oauth.google_cli.client_secret.clone())),
            AuthUrl::new("https://accounts.google.com/o/oauth2/v2/auth".to_string()).unwrap(),
            Some(TokenUrl::new("https://oauth2.googleapis.com/token".to_string()).unwrap()),
        )
        .set_redirect_uri(RedirectUrl::new(config.oauth.google_cli.redirect_url.clone()).unwrap())
        .set_revocation_uri(
            RevocationUrl::new("https://oauth2.googleapis.com/revoke".to_string())
                .expect("Invalid revocation endpoint URL"),
        );

        Self {
            github_client_web,
            github_client_cli,
            google_client_web,
            google_client_cli,
        }
    }
}

#[async_trait]
impl OAuthStrategyFacade for OAuthStrategyFacadeImpl {
    fn get_authentication_uri(&self, strategy: &OAuthProvider, state: &OAuthState) -> Result<String, DomainError> {
        match strategy {
            // For github strategy need two client, because github not support multiple redirect uri
            // In this situation don't set redirect uri dynamically
            OAuthProvider::GitHub => match state.client_type {
                ClientType::Web => {
                    let (auth_url, _csrf_token) = self
                        .github_client_web
                        .authorize_url(|| CsrfToken::new(state.to_base64()))
                        .add_scope(Scope::new("user:email".to_string()))
                        .add_scope(Scope::new("read:user".to_string()))
                        .url();

                    Ok(auth_url.to_string())
                },
                ClientType::Cli => {
                    let (auth_url, _csrf_token) = self
                        .github_client_cli
                        .authorize_url(|| CsrfToken::new(state.to_base64()))
                        .add_scope(Scope::new("user:email".to_string()))
                        .add_scope(Scope::new("read:user".to_string()))
                        .url();

                    Ok(auth_url.to_string())
                },
            },

            OAuthProvider::Google => match state.client_type {
                ClientType::Web => {
                    let (auth_url, _csrf_token) = self
                        .google_client_web
                        .authorize_url(|| CsrfToken::new(state.to_base64()))
                        .add_scope(Scope::new("https://www.googleapis.com/auth/userinfo.email".to_string()))
                        .add_scope(Scope::new(
                            "https://www.googleapis.com/auth/userinfo.profile".to_string(),
                        ))
                        .url();

                    Ok(auth_url.to_string())
                },
                ClientType::Cli => {
                    let (auth_url, _csrf_token) = self
                        .google_client_cli
                        .authorize_url(|| CsrfToken::new(state.to_base64()))
                        .add_scope(Scope::new("https://www.googleapis.com/auth/userinfo.email".to_string()))
                        .add_scope(Scope::new(
                            "https://www.googleapis.com/auth/userinfo.profile".to_string(),
                        ))
                        .url();

                    Ok(auth_url.to_string())
                },
            },
        }
    }

    async fn exchange_code(
        &self,
        strategy: &OAuthProvider,
        client_type: &ClientType,
        code: &str,
    ) -> Result<OAuthUser, DomainError> {
        println!("The exchanged for {} {}", strategy.name(), code);
        match strategy {
            OAuthProvider::GitHub => {
                let client = match client_type {
                    ClientType::Cli => self.github_client_cli.clone(),
                    ClientType::Web => self.github_client_web.clone(),
                };

                let token_result = client
                    .exchange_code(AuthorizationCode::new(code.to_string()))
                    .request_async(async_http_client)
                    .await
                    .map_err(|e| DomainError::Unauthorized(format!("GitHub exchange failed: {}", e)))?;

                let access_token = token_result.access_token().secret();

                let client = reqwest::Client::new();
                let github_user: GitHubUser = client
                    .get("https://api.github.com/user")
                    .header("User-Agent", "plug-backend")
                    .header("Authorization", format!("Bearer {}", access_token))
                    .send()
                    .await
                    .map_err(|e| DomainError::Internal(format!("Failed to fetch GitHub user: {}", e)))?
                    .json()
                    .await
                    .map_err(|e| DomainError::Internal(format!("Failed to parse GitHub user: {}", e)))?;

                let mut email = github_user.email;

                if email.is_none() {
                    let emails: Vec<GitHubEmail> = client
                        .get("https://api.github.com/user/emails")
                        .header("User-Agent", "plug-backend")
                        .header("Authorization", format!("Bearer {}", access_token))
                        .send()
                        .await
                        .map_err(|e| DomainError::Internal(format!("Failed to fetch GitHub emails: {}", e)))?
                        .json()
                        .await
                        .map_err(|e| DomainError::Internal(format!("Failed to parse GitHub emails: {}", e)))?;

                    email = emails.into_iter().find(|e| e.primary && e.verified).map(|e| e.email).or_else(|| None);
                }

                let email =
                    email.ok_or_else(|| DomainError::Unauthorized("GitHub account has no email".to_string()))?;

                Ok(OAuthUser {
                    sid: github_user.id.to_string(),
                    email: email.clone(),
                    email_verified: true,
                    name: github_user.name.clone().unwrap_or(github_user.login.clone()),
                    first_name: github_user.name.clone().unwrap_or(github_user.login.clone()),
                    last_name: String::new(),
                    avatar_url: github_user.avatar_url,
                })
            },
            OAuthProvider::Google => {
                let client = match client_type {
                    ClientType::Web => self.google_client_web.clone(),
                    ClientType::Cli => self.google_client_cli.clone(),
                };

                let token_result = client
                    .exchange_code(AuthorizationCode::new(code.to_string()))
                    .request_async(async_http_client)
                    .await
                    .map_err(|e| DomainError::Unauthorized(format!("Google exchange failed: {}", e.to_string())))?;

                let access_token = token_result.access_token().secret();

                let client = reqwest::Client::new();
                let google_user: GoogleUser = client
                    .get("https://www.googleapis.com/oauth2/v3/userinfo")
                    .header("User-Agent", "vayload-marketplace-backend")
                    .header("Authorization", format!("Bearer {}", access_token))
                    .send()
                    .await
                    .map_err(|e| DomainError::Internal(format!("Failed to fetch Google user: {}", e)))?
                    .json()
                    .await
                    .map_err(|e| DomainError::Internal(format!("Failed to parse Google user: {}", e)))?;

                Ok(OAuthUser {
                    sid: google_user.sub.clone(),
                    email: google_user.email.clone(),
                    email_verified: google_user.email_verified,
                    name: google_user.name.clone().unwrap_or(google_user.email.clone()),
                    first_name: google_user.family_name.unwrap_or(String::new()),
                    last_name: google_user.given_name.unwrap_or(String::new()),
                    avatar_url: google_user.picture.unwrap_or(String::new()),
                })
            },
        }
    }
}
