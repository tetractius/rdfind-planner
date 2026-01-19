//! REST API server for rdfind planner
//! 
//! Provides endpoints to upload rdfind output files and create shareable sessions.

use axum::{
    body::Bytes,
    extract::{Multipart, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::{Duration, Instant}};
use tower_http::{cors::CorsLayer, services::ServeDir};
use uuid::Uuid;

use crate::rdfind_parser::RdfindData;

/// Session data stored on the server
#[derive(Clone)]
pub struct Session {
    pub id: String,
    pub data: RdfindData,
    pub created_at: Instant,
    pub filename: Option<String>,
}

/// Session store - thread-safe storage for all sessions
#[derive(Default)]
pub struct SessionStore {
    sessions: RwLock<HashMap<String, Session>>,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Create a new session with the given rdfind data
    pub fn create_session(&self, data: RdfindData, filename: Option<String>) -> String {
        let id = Uuid::new_v4().to_string();
        let session = Session {
            id: id.clone(),
            data,
            created_at: Instant::now(),
            filename,
        };
        self.sessions.write().insert(id.clone(), session);
        id
    }
    
    /// Get a session by ID
    pub fn get_session(&self, id: &str) -> Option<Session> {
        self.sessions.read().get(id).cloned()
    }
    
    /// Clean up old sessions (older than max_age)
    pub fn cleanup_old_sessions(&self, max_age: Duration) {
        let mut sessions = self.sessions.write();
        sessions.retain(|_, session| session.created_at.elapsed() < max_age);
    }
    
    /// Get the number of active sessions
    pub fn session_count(&self) -> usize {
        self.sessions.read().len()
    }
}

/// Application state shared across all handlers
pub type AppState = Arc<SessionStore>;

/// Request body for file upload
#[derive(Deserialize)]
pub struct UploadRequest {
    /// The rdfind output content
    pub content: String,
    /// Optional filename
    pub filename: Option<String>,
}

/// Response for successful upload
#[derive(Serialize)]
pub struct UploadResponse {
    /// Session ID
    pub session_id: String,
    /// Full URL to access the session
    pub url: String,
    /// Number of duplicate groups found
    pub groups: usize,
    /// Total files found
    pub total_files: usize,
    /// Total wasted space in bytes
    pub wasted_space: u64,
}

/// Response for session data
#[derive(Serialize)]
pub struct SessionResponse {
    pub session_id: String,
    pub data: RdfindData,
    pub filename: Option<String>,
}

/// Error response
#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Query parameters for upload
#[derive(Deserialize, Default)]
pub struct UploadQuery {
    /// Optional filename
    pub filename: Option<String>,
}

/// Create the API router
pub fn create_api_router(state: AppState) -> Router {
    Router::new()
        // JSON upload: curl -X POST -H "Content-Type: application/json" -d '{"content":"..."}' 
        .route("/api/upload", post(upload_json_handler))
        // Raw file upload: curl -X POST -d @file.txt /api/upload/file
        .route("/api/upload/file", post(upload_raw_handler))
        // Multipart form upload: curl -F 'file=@file.txt' /api/upload/form
        .route("/api/upload/form", post(upload_multipart_handler))
        .route("/api/session/:id", get(get_session_handler))
        .route("/api/health", get(health_handler))
        .route("/api/stats", get(stats_handler))
        .with_state(state)
}

/// Create the full application router with static file serving
pub fn create_router(state: AppState, static_dir: &str) -> Router {
    let api_router = create_api_router(state);
    
    // Serve static files from the dist directory
    let static_service = ServeDir::new(static_dir)
        .append_index_html_on_directories(true);
    
    Router::new()
        .merge(api_router)
        .nest_service("/", static_service)
        .layer(CorsLayer::permissive())
}

/// Helper function to create a session from content
fn create_session_from_content(
    store: &AppState,
    content: &str,
    filename: Option<String>,
) -> Result<UploadResponse, (StatusCode, Json<ErrorResponse>)> {
    // Parse the rdfind content
    let data = RdfindData::parse(content).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: e }),
        )
    })?;
    
    let groups = data.groups.len();
    let total_files = data.total_files;
    let wasted_space = data.total_wasted_space;
    
    // Create the session
    let session_id = store.create_session(data, filename);
    
    // Build the response
    Ok(UploadResponse {
        url: format!("/?session={}", session_id),
        session_id,
        groups,
        total_files,
        wasted_space,
    })
}

/// Handler for JSON upload
/// Usage: curl -X POST -H "Content-Type: application/json" -d '{"content":"...", "filename":"results.txt"}' http://localhost:8080/api/upload
async fn upload_json_handler(
    State(store): State<AppState>,
    Json(payload): Json<UploadRequest>,
) -> Result<Json<UploadResponse>, (StatusCode, Json<ErrorResponse>)> {
    let response = create_session_from_content(&store, &payload.content, payload.filename)?;
    Ok(Json(response))
}

/// Handler for raw file upload
/// Usage: curl -X POST -d @results.txt http://localhost:8080/api/upload/file?filename=results.txt
/// Usage: curl -X POST --data-binary @results.txt http://localhost:8080/api/upload/file
async fn upload_raw_handler(
    State(store): State<AppState>,
    Query(query): Query<UploadQuery>,
    body: Bytes,
) -> Result<Json<UploadResponse>, (StatusCode, Json<ErrorResponse>)> {
    let content = String::from_utf8(body.to_vec()).map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { 
                error: format!("Invalid UTF-8 content: {}", e) 
            }),
        )
    })?;
    
    let response = create_session_from_content(&store, &content, query.filename)?;
    Ok(Json(response))
}

/// Handler for multipart form upload
/// Usage: curl -F 'file=@results.txt' http://localhost:8080/api/upload/form
/// Usage: curl -F 'file=@results.txt' -F 'filename=my_results.txt' http://localhost:8080/api/upload/form
async fn upload_multipart_handler(
    State(store): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, (StatusCode, Json<ErrorResponse>)> {
    let mut content: Option<String> = None;
    let mut filename: Option<String> = None;
    
    // Process all form fields
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { 
                error: format!("Failed to read multipart field: {}", e) 
            }),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();
        
        match name.as_str() {
            "file" => {
                // Get filename from the field if available
                if filename.is_none() {
                    filename = field.file_name().map(|s| s.to_string());
                }
                
                // Read the file content
                let bytes = field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ErrorResponse { 
                            error: format!("Failed to read file content: {}", e) 
                        }),
                    )
                })?;
                
                content = Some(String::from_utf8(bytes.to_vec()).map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ErrorResponse { 
                            error: format!("Invalid UTF-8 content: {}", e) 
                        }),
                    )
                })?);
            }
            "filename" => {
                // Override filename if provided as a separate field
                let bytes = field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ErrorResponse { 
                            error: format!("Failed to read filename field: {}", e) 
                        }),
                    )
                })?;
                filename = Some(String::from_utf8_lossy(&bytes).to_string());
            }
            "content" => {
                // Alternative: content as a text field
                let bytes = field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ErrorResponse { 
                            error: format!("Failed to read content field: {}", e) 
                        }),
                    )
                })?;
                content = Some(String::from_utf8(bytes.to_vec()).map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(ErrorResponse { 
                            error: format!("Invalid UTF-8 content: {}", e) 
                        }),
                    )
                })?);
            }
            _ => {
                // Ignore unknown fields
            }
        }
    }
    
    let content = content.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { 
                error: "No file content provided. Use field name 'file' or 'content'.".to_string() 
            }),
        )
    })?;
    
    let response = create_session_from_content(&store, &content, filename)?;
    Ok(Json(response))
}

/// Handler to get session data
async fn get_session_handler(
    State(store): State<AppState>,
    Path(session_id): Path<String>,
) -> Result<Json<SessionResponse>, (StatusCode, Json<ErrorResponse>)> {
    let session = store.get_session(&session_id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Session not found or expired".to_string(),
            }),
        )
    })?;
    
    Ok(Json(SessionResponse {
        session_id: session.id,
        data: session.data,
        filename: session.filename,
    }))
}

/// Health check handler
async fn health_handler() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "service": "rdfind-planner"
    }))
}

/// Stats handler
async fn stats_handler(State(store): State<AppState>) -> impl IntoResponse {
    Json(serde_json::json!({
        "active_sessions": store.session_count()
    }))
}

/// Start the server
pub async fn run_server(addr: SocketAddr, static_dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    let state = Arc::new(SessionStore::new());
    
    // Spawn a task to periodically clean up old sessions (1 hour max age)
    let cleanup_state = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300)); // Every 5 minutes
        loop {
            interval.tick().await;
            cleanup_state.cleanup_old_sessions(Duration::from_secs(3600)); // 1 hour max age
        }
    });
    
    let app = create_router(state, static_dir);
    
    log::info!("🚀 Server listening on http://{}", addr);
    log::info!("📡 API endpoints:");
    log::info!("   POST /api/upload      - Upload via JSON body");
    log::info!("   POST /api/upload/file - Upload via raw file (curl -d @file.txt)");
    log::info!("   POST /api/upload/form - Upload via multipart form (curl -F 'file=@file.txt')");
    log::info!("   GET  /api/session/:id - Get session data");
    log::info!("   GET  /api/health      - Health check");
    log::info!("   GET  /api/stats       - Server stats");
    
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    
    Ok(())
}
