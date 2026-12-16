use std::time::Duration;

use axum::extract::DefaultBodyLimit;
use axum::http::{Method, header};
use axum::middleware;
use axum::response::IntoResponse;
use axum::{
    Router,
    routing::{delete, get, patch, post, put},
};
use tower_governor::{
    GovernorLayer, errors::GovernorError, governor::GovernorConfigBuilder,
    key_extractor::SmartIpKeyExtractor,
};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::handlers;
use crate::handlers::error::ApiError;
use crate::mcp;
use crate::middleware::api_token;
use crate::state::AppState;

/// Governor's default 429/500 responses are plain text - map them to the
/// same `{"error": ...}` shape every other rejection in this API uses.
fn governor_error_response(error: GovernorError) -> axum::response::Response {
    match error {
        GovernorError::TooManyRequests { .. } => ApiError::TooManyRequests.into_response(),
        _ => ApiError::Internal(anyhow::anyhow!("rate limiter error: {error}")).into_response(),
    }
}

pub fn build_router(state: AppState) -> Router {
    // SmartIpKeyExtractor reads X-Forwarded-For/X-Real-IP/Forwarded (falling
    // back to peer IP) - PeerIpKeyExtractor (tower_governor's default) would
    // key every request behind the nginx reverse proxy PROJECT_OVERVIEW
    // describes on the same peer IP (the proxy's), turning this into one
    // shared bucket for every client. Only safe because the app's port is
    // bound to 127.0.0.1 in docker-compose.yml - nothing but that trusted
    // proxy can set these headers directly.
    let auth_governor_config = GovernorConfigBuilder::default()
        .key_extractor(SmartIpKeyExtractor)
        .per_second(10)
        .burst_size(5)
        .finish()
        .expect("valid governor config");

    // governor's keyed rate limiter store grows unboundedly without this.
    let auth_limiter = auth_governor_config.limiter().clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(300));
            auth_limiter.retain_recent();
        }
    });

    // Signup, login, refresh, password change and account deletion all either
    // run Argon2 or write a DB row - all get the same per-IP throttle so none
    // is a free CPU/DB sink.
    // logout/me are cheap, authenticated-only reads/writes and don't need it.
    let throttled_auth_routes = Router::new()
        .route("/signup", post(handlers::auth::signup))
        .route("/login", post(handlers::auth::login))
        .route("/refresh", post(handlers::auth::refresh))
        .route("/password", post(handlers::auth::change_password))
        .route("/delete-account", post(handlers::auth::delete_account))
        .route_layer(
            GovernorLayer::new(auth_governor_config).error_handler(governor_error_response),
        );

    let auth_routes = throttled_auth_routes
        .route("/logout", post(handlers::auth::logout))
        .route("/me", get(handlers::auth::me));

    let node_routes = Router::new()
        .route(
            "/",
            get(handlers::nodes::list).post(handlers::nodes::create),
        )
        .route(
            "/order",
            put(handlers::nodes::reorder).delete(handlers::nodes::clear_order),
        )
        .route(
            "/{id}",
            get(handlers::nodes::get)
                .patch(handlers::nodes::update)
                .delete(handlers::nodes::delete),
        )
        .route("/{id}/topics", post(handlers::nodes::attach_topic))
        .route(
            "/{id}/topics/{topic_id}",
            delete(handlers::nodes::detach_topic),
        )
        .route(
            "/{id}/pokes",
            get(handlers::pokes::list).post(handlers::pokes::create),
        )
        .route(
            "/{id}/checklist",
            get(handlers::checklist::list).post(handlers::checklist::create),
        )
        .route(
            "/{id}/tasks",
            get(handlers::planner::list_for_node).post(handlers::planner::create_task),
        )
        .route(
            "/{id}/periods",
            get(handlers::active_periods::list).post(handlers::active_periods::create),
        );

    let checklist_routes = Router::new().route(
        "/{id}",
        patch(handlers::checklist::update).delete(handlers::checklist::delete),
    );

    let task_routes = Router::new()
        .route("/", patch(handlers::planner::update_tasks))
        .route("/delete", post(handlers::planner::delete_tasks))
        .route(
            "/{id}",
            patch(handlers::planner::update_task).delete(handlers::planner::delete_task),
        );

    let planner_routes = Router::new()
        .route("/", get(handlers::planner::get))
        .route("/now", put(handlers::planner::set_now))
        .route("/sections", post(handlers::planner::create_section))
        .route(
            "/sections/{id}",
            patch(handlers::planner::update_section).delete(handlers::planner::delete_section),
        )
        .route("/rows", post(handlers::planner::create_row))
        .route(
            "/rows/{id}",
            patch(handlers::planner::update_row).delete(handlers::planner::delete_row),
        );

    let period_routes = Router::new().route(
        "/{id}",
        patch(handlers::active_periods::update).delete(handlers::active_periods::delete),
    );

    let topic_routes = Router::new()
        .route(
            "/",
            get(handlers::topics::list).post(handlers::topics::create),
        )
        .route(
            "/{id}",
            get(handlers::topics::get)
                .patch(handlers::topics::update)
                .delete(handlers::topics::delete),
        );

    let edge_routes = Router::new()
        .route(
            "/",
            get(handlers::edges::list).post(handlers::edges::create),
        )
        .route("/{id}", delete(handlers::edges::delete));

    let canvas_routes = Router::new()
        .route("/notes", post(handlers::canvas::create_note))
        .route(
            "/notes/{id}",
            patch(handlers::canvas::update_note).delete(handlers::canvas::delete_note),
        )
        .route("/arrows", post(handlers::canvas::create_arrow))
        .route("/arrows/{id}", delete(handlers::canvas::delete_arrow));

    let import_routes = Router::new()
        .route("/", post(handlers::transfer::import))
        .route("/preview", post(handlers::transfer::preview))
        .route_layer(DefaultBodyLimit::max(handlers::transfer::MAX_IMPORT_BYTES));

    let token_routes = Router::new()
        .route(
            "/",
            get(handlers::access_tokens::list).post(handlers::access_tokens::create),
        )
        .route("/{id}", delete(handlers::access_tokens::delete));
    let mcp_routes = Router::new().route("/info", get(handlers::mcp::info));
    // Account route: session JWT only, like /auth and /tokens.
    let settings_routes = Router::new().route(
        "/",
        get(handlers::settings::get).patch(handlers::settings::patch),
    );

    // Data routes also accept personal access tokens; everything else on
    // the API (auth, tokens, OAuth) stays web-session-only.
    let data_routes = Router::new()
        .route("/board/canvas", get(handlers::board::canvas))
        .route("/board/timeline", get(handlers::board::timeline))
        .route("/dashboard", get(handlers::dashboard::get))
        .nest("/nodes", node_routes)
        .nest("/topics", topic_routes)
        .nest("/edges", edge_routes)
        .nest("/checklist", checklist_routes)
        .nest("/periods", period_routes)
        .nest("/tasks", task_routes)
        .nest("/planner", planner_routes)
        .nest("/canvas", canvas_routes)
        .route("/export", get(handlers::transfer::export))
        .nest("/import", import_routes)
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            api_token::authenticate,
        ));

    let mut api_routes = Router::new()
        .route("/health", get(health))
        .merge(data_routes)
        .nest("/auth", auth_routes)
        .nest("/tokens", token_routes)
        .nest("/settings", settings_routes)
        .nest("/mcp", mcp_routes);
    let mut app = Router::new();
    let mut mcp_router = None;

    // The MCP server and the OAuth flow its connector clients sign in
    // through only exist when MCP_ENABLED=true.
    if let Some(public_url) = &state.mcp_public_url {
        // Registration and token exchange are unauthenticated DB writes, so
        // they're throttled per IP too - but in their own, roomier bucket:
        // no Argon2 behind them, and a connector signing in (or refreshing
        // hourly) mustn't eat into the login budget.
        let oauth_governor_config = GovernorConfigBuilder::default()
            .key_extractor(SmartIpKeyExtractor)
            .per_second(2)
            .burst_size(20)
            .finish()
            .expect("valid governor config");
        let oauth_limiter = oauth_governor_config.limiter().clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(300));
                oauth_limiter.retain_recent();
            }
        });
        let throttled_oauth_routes = Router::new()
            .route("/register", post(handlers::oauth::register))
            .route("/token", post(handlers::oauth::token))
            .route_layer(
                GovernorLayer::new(oauth_governor_config).error_handler(governor_error_response),
            );
        let oauth_routes = throttled_oauth_routes
            .route(
                "/authorize",
                get(handlers::oauth::preview).post(handlers::oauth::decide),
            )
            .route("/clients", get(handlers::oauth::list_clients))
            .route(
                "/clients/{client_id}",
                delete(handlers::oauth::revoke_client),
            );
        api_routes = api_routes.nest("/oauth", oauth_routes);
        app = app
            .route(
                "/.well-known/oauth-protected-resource",
                get(handlers::oauth::protected_resource_metadata),
            )
            .route(
                "/.well-known/oauth-protected-resource/mcp",
                get(handlers::oauth::protected_resource_metadata),
            )
            .route(
                "/.well-known/oauth-authorization-server",
                get(handlers::oauth::authorization_server_metadata),
            );
        mcp_router = Some(mcp::router(state.clone(), public_url));
    }

    // Outermost layer on the API, so preflight requests are answered
    // before any auth. No credentials: the refresh cookie stays same-origin.
    if !state.cors_origins.is_empty() {
        api_routes = api_routes.layer(
            CorsLayer::new()
                .allow_origin(state.cors_origins.clone())
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PATCH,
                    Method::PUT,
                    Method::DELETE,
                ])
                .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
                .max_age(Duration::from_secs(3600)),
        );
    }

    let app = app.nest("/api", api_routes).with_state(state);
    match mcp_router {
        Some(mcp_router) => app.merge(mcp_router),
        None => app,
    }
    .layer(TraceLayer::new_for_http())
}

async fn health() -> &'static str {
    "ok"
}
