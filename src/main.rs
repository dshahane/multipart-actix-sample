use actix_web::{web, App, HttpServer, HttpResponse, Responder};
use actix_multipart::Multipart;
use futures_util::stream::TryStreamExt;
use log::{info, error};
use tracing_subscriber::FmtSubscriber;
use tracing::Level;
use tracing_log::LogTracer;
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::SwaggerUi;
use tokio::io::AsyncWriteExt;
use tokio::fs::{File, create_dir_all};
use serde::Serialize;

#[derive(Clone)]
pub struct AppState {}

/// Success response schema
#[derive(ToSchema, Serialize)]
struct FileUpload {
    #[schema(format = Binary, value_type = String)]
    message: Vec<u8>,
}

#[utoipa::path(
    post,
    summary = "Uploads a file to the server",
    path = "/upload-file",
    tags = ["File Upload"],
    request_body(
        content = FileUpload,
        content_type = "multipart/form-data",
        description = "A multipart form data request containing the file to upload."
    ),
    responses(
        (status = 200, description = "File upload successful", body = String),
        (status = 500, description = "Internal server error")
    )
)]
#[actix_web::post("/upload-file")]
async fn upload_file(
    _app_state: web::Data<AppState>,
    mut payload: Multipart,
) -> impl Responder {
    info!("Received request for uploading a file");

    while let Ok(Some(mut field)) = payload.try_next().await {
        let filename = field
            .content_disposition()
            .get_filename()
            .map(str::to_owned)
            .unwrap_or_else(|| "unnamed_file".to_string());

        info!("Saving file: {}", filename);

        let file_path = format!("./temp/{}", filename);

        if let Err(e) = create_dir_all("./temp").await {
            error!("Failed to create directory: {:?}", e);
            return HttpResponse::InternalServerError().body("Failed to create directory");
        }

        match File::create(&file_path).await {
            Ok(mut file) => {
                while let Ok(Some(chunk)) = field.try_next().await {
                    if let Err(e) = file.write_all(&chunk).await {
                        error!("Failed to write to file: {:?}", e);
                        return HttpResponse::InternalServerError().body("Failed to save file");
                    }
                }
                info!("File saved successfully: {}", filename);
            }
            Err(e) => {
                error!("Failed to create file: {:?}", e);
                return HttpResponse::InternalServerError().body("Failed to create file");
            }
        }
    }

    HttpResponse::Ok().body( "File upload successful".to_string())
}

#[derive(OpenApi)]
#[openapi(
    paths(upload_file),
    components(schemas(FileUpload)),
    tags((name = "File Upload", description = "Endpoints for file management"))
)]
struct ApiDoc;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    // Set up tracing/logging
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::INFO)
        .finish();

    LogTracer::init().expect("Failed to set logger");
    tracing::subscriber::set_global_default(subscriber)
        .expect("setting default subscriber failed");

    info!("Initializing application state...");
    let app_state = web::Data::new(AppState {});

    info!("Starting Actix-web server at http://127.0.0.1:8889 ...");

    HttpServer::new(move || {
        App::new()
            .app_data(app_state.clone())
            .service(upload_file)
            .service(
                SwaggerUi::new("/swagger-ui/{_:.*}")
                    .url("/api-docs/openapi.json", ApiDoc::openapi()),
            )
    })
        .bind(("127.0.0.1", 8889))?
        .run()
        .await
}
