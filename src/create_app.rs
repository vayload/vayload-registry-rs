use crate::config::{AppConfig, AppState};
use crate::container::Container;
use crate::transports::http::{handlers::auth_handler, handlers::plugin_handler, public};
use actix_cors::Cors;
use actix_web::body::MessageBody;
use actix_web::dev::{ServiceFactory, ServiceRequest, ServiceResponse};
use actix_web::middleware::Logger;
use actix_web::{web, App, Error};
use std::sync::Arc;

#[allow(unused)]
pub fn create_app(
    container: Arc<Container>,
    config: &AppConfig,
    state: AppState,
) -> App<
    impl ServiceFactory<
        ServiceRequest,
        Response = ServiceResponse<impl MessageBody>,
        Config = (),
        InitError = (),
        Error = Error,
    >,
> {
    let origins = config.server.origins.clone();
    let mut cors = Cors::default()
        .allowed_methods(vec!["GET", "POST", "PUT", "DELETE", "PATCH", "OPTIONS", "HEAD"])
        .allowed_headers(vec![
            actix_web::http::header::AUTHORIZATION,
            actix_web::http::header::ACCEPT,
            actix_web::http::header::CONTENT_TYPE,
        ])
        .supports_credentials()
        .max_age(3600);

    for origin in origins {
        cors = cors.allowed_origin(&origin);
    }

    App::new()
        .app_data(web::Data::new(state))
        .wrap(Logger::default())
        .wrap(cors)
        .wrap(
            actix_web::middleware::DefaultHeaders::new()
                .add(("X-Content-Type-Options", "nosniff"))
                .add(("X-Frame-Options", "DENY"))
                .add(("X-XSS-Protection", "1; mode=block"))
                .add(("Strict-Transport-Security", "max-age=31536000; includeSubDomains")),
        )
        .service(
            web::scope("/api/v1")
                .route("/ping", web::get().to(|| async { "pong" }))
                //
                // Public routes for autentication
                .route("/auth/register", web::post().to(auth_handler::register_user))
                .route("/auth/login", web::post().to(auth_handler::login_with_password))
                .route("/auth/refresh-token", web::post().to(auth_handler::refresh_token))
                .route(
                    "/auth/oauth/{provider}",
                    web::post().to(auth_handler::get_oauth_authorization_url),
                )
                .route(
                    "/auth/oauth/{provider}/callback",
                    web::get().to(auth_handler::exchange_oauth_code),
                )
                .route(
                    "/auth/oauth/{provider}/exchange",
                    web::post().to(auth_handler::exchange_oauth_code_raw),
                )
                //
                // Routes with authentication middleware
                .route("/auth/logout", web::post().to(auth_handler::logout_user))
                .route("/auth/me", web::get().to(auth_handler::get_user_profile))
                .route("/auth/me/password", web::patch().to(auth_handler::update_password))
                .service(
                    web::scope("/auth/me/api-tokens")
                        .route("", web::get().to(auth_handler::list_api_tokens))
                        .route("", web::post().to(auth_handler::create_api_token))
                        .route("/{id}", web::delete().to(auth_handler::delete_api_token))
                        .route("/{id}/revoke", web::patch().to(auth_handler::revoke_api_token)),
                )
                //
                // Plugin admin routes
                .route("/plugins/me", web::get().to(plugin_handler::search_my_plugins))
                .route("/plugins/publish", web::post().to(plugin_handler::publish_plugin))
                .route(
                    "/plugins/{name}/{version}/status",
                    web::patch().to(plugin_handler::update_plugin_status),
                )
                .route(
                    "/plugins/{name}/{version}",
                    web::delete().to(plugin_handler::delete_plugin),
                )
                //
                // Free plugins routes
                .route("/plugins", web::get().to(plugin_handler::search_plugins))
                .route("/plugins/{name}", web::get().to(plugin_handler::get_plugin_detail))
                .route(
                    "/plugins/{name}/download",
                    web::get().to(plugin_handler::download_plugin),
                ),
        )
        .default_service(web::route().to(public::not_found))
}
