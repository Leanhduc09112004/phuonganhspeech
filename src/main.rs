mod mp3;
mod splitter;
mod tts;

use axum::{
    extract::{DefaultBodyLimit, Json},
    http::{header, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

const INDEX_HTML: &str = include_str!("../static/index.html");

#[derive(Deserialize)]
struct PreviewRequest {
    text: String,
    #[serde(default)]
    split_clauses: bool,
}

#[derive(Serialize)]
struct PreviewResponse {
    segments: Vec<String>,
    word_count: usize,
    estimated_speak_seconds: usize,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "phuonganhspeech=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/health", get(health_handler))
        .route("/api/voices", get(voices_handler))
        .route("/api/samples", get(samples_handler))
        .route("/api/preview-segments", post(preview_segments_handler))
        .route("/api/synthesize", post(synthesize_handler))
        .layer(DefaultBodyLimit::max(5 * 1024 * 1024))
        .layer(cors);

    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{port}");

    tracing::info!("PhuongAnh Speech C1 Studio listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TCP listener");

    axum::serve(listener, app).await.expect("Server error");
}

async fn index_handler() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn health_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "phuonganhspeech",
        "engine": "Microsoft Edge Neural TTS"
    }))
}

async fn voices_handler() -> impl IntoResponse {
    Json(tts::curated_c1_voices())
}

async fn samples_handler() -> impl IntoResponse {
    Json(tts::sample_c1_passages())
}

async fn preview_segments_handler(Json(payload): Json<PreviewRequest>) -> impl IntoResponse {
    let segments = splitter::split_text(&payload.text, payload.split_clauses);
    let word_count: usize = segments.iter().map(|s| s.split_whitespace().count()).sum();
    // Average C1 clear speaking speed ~145 words/min (~2.4 words/sec)
    let estimated_speak_seconds = ((word_count as f64) / 2.4).ceil() as usize;

    Json(PreviewResponse {
        segments,
        word_count,
        estimated_speak_seconds,
    })
}

async fn synthesize_handler(Json(payload): Json<tts::SynthesizeRequest>) -> Response {
    match tts::synthesize_practice_mp3(payload).await {
        Ok(result) => {
            let mut resp = Response::new(axum::body::Body::from(result.mp3_bytes));
            let headers = resp.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("audio/mpeg"),
            );
            headers.insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"phuonganhspeech-c1.mp3\""),
            );
            if let Ok(v) = HeaderValue::from_str(&result.segment_count.to_string()) {
                headers.insert("x-segment-count", v);
            }
            if let Ok(v) = HeaderValue::from_str(&result.total_duration_ms.to_string()) {
                headers.insert("x-total-duration-ms", v);
            }
            resp
        }
        Err(err) => {
            tracing::error!("Synthesis failed: {err}");
            (StatusCode::BAD_REQUEST, Json(ErrorResponse { error: err })).into_response()
        }
    }
}
