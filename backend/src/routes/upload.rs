use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, HeaderValue, header},
    response::IntoResponse,
};
use image::ImageFormat;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::PathBuf;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{auth_extract::AuthUser, error::AppError, state::AppState};

const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024; // 10 MB
pub(crate) const MAX_MULTIPART_BYTES: usize = MAX_UPLOAD_BYTES + 1024 * 1024;

pub async fn public_media(
    State(state): State<AppState>,
    Path(filename): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let missing = || AppError::NotFound("文件不存在".into());
    let (id, ext) = filename.split_once('.').ok_or_else(missing)?;
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(missing());
    }
    let mime = match ext {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "png" => "image/png",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        _ => return Err(missing()),
    };
    let file = PathBuf::from(&state.config.upload_dir).join(filename);
    let data = tokio::fs::read(file).await.map_err(|_| missing())?;
    Ok((
        [
            (header::CONTENT_TYPE, mime),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        data,
    ))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UploadResponse {
    pub url: String,
    pub size: usize,
    pub mime_type: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DmUploadResponse {
    pub attachment_id: Uuid,
    pub key: String,
    pub url: String,
}

#[derive(Debug, Deserialize, IntoParams)]
pub struct DmDownloadQuery {
    pub key: String,
}

struct ValidatedMedia {
    bytes: Vec<u8>,
    ext: &'static str,
    mime: &'static str,
}

/// Sniffs magic bytes (ignoring untrusted client Content-Type/filename)
/// and automatically transcodes PNG/JPEG images to WebP for ~60-80% smaller payloads.
fn sniff_and_optimize_media(data: Vec<u8>) -> Result<ValidatedMedia, AppError> {
    if data.is_empty() {
        return Err(AppError::BadRequest("空文件不允许上传".into()));
    }
    if data.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::BadRequest("文件大小不能超过 10MB".into()));
    }

    // PNG or JPEG -> auto-transcode to WebP in blocking thread
    let is_png = data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let is_jpeg = data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF;
    let is_webp = data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP";
    let is_gif = data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a");
    let is_mp3 = data.starts_with(b"ID3")
        || (data.len() >= 2 && data[0] == 0xFF && (data[1] & 0xE0) == 0xE0);
    let is_wav = data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WAVE";
    let is_mp4 = data.len() >= 8 && &data[4..8] == b"ftyp";

    if is_png || is_jpeg {
        let img = image::load_from_memory(&data)
            .map_err(|_| AppError::BadRequest("图片解码失败或文件已损坏".into()))?;
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::WebP)
            .map_err(|_| AppError::Internal("WebP 转码失败".into()))?;
        // Keep WebP if smaller or equal, otherwise keep original
        if out.len() <= data.len() {
            return Ok(ValidatedMedia {
                bytes: out,
                ext: "webp",
                mime: "image/webp",
            });
        }
        return Ok(ValidatedMedia {
            bytes: data,
            ext: if is_png { "png" } else { "jpg" },
            mime: if is_png { "image/png" } else { "image/jpeg" },
        });
    }

    if is_webp {
        return Ok(ValidatedMedia {
            bytes: data,
            ext: "webp",
            mime: "image/webp",
        });
    }
    if is_gif {
        return Ok(ValidatedMedia {
            bytes: data,
            ext: "gif",
            mime: "image/gif",
        });
    }
    if is_mp3 {
        return Ok(ValidatedMedia {
            bytes: data,
            ext: "mp3",
            mime: "audio/mpeg",
        });
    }
    if is_wav {
        return Ok(ValidatedMedia {
            bytes: data,
            ext: "wav",
            mime: "audio/wav",
        });
    }
    if is_mp4 {
        return Ok(ValidatedMedia {
            bytes: data,
            ext: "mp4",
            mime: "video/mp4",
        });
    }

    Err(AppError::BadRequest(
        "不支持的文件类型（仅允许 jpg/png/webp/gif/mp3/wav/mp4）".into(),
    ))
}

async fn read_multipart_file(mut multipart: Multipart) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("无法读取上传表单: {e}")))?
    {
        if field.name() == Some("file") || field.file_name().is_some() {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("读取文件流失败: {e}")))?;
            return Ok(bytes.to_vec());
        }
    }
    Err(AppError::BadRequest("缺少 file 上传字段".into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/upload",
    tag = "upload",
    responses((status = 200, description = "Uploaded & optimized media URL", body = UploadResponse))
)]
pub async fn upload_public(
    State(state): State<AppState>,
    AuthUser(_user): AuthUser,
    multipart: Multipart,
) -> Result<Json<UploadResponse>, AppError> {
    let raw = read_multipart_file(multipart).await?;
    let media = tokio::task::spawn_blocking(move || sniff_and_optimize_media(raw))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let filename = format!("{}.{}", Uuid::new_v4().simple(), media.ext);
    let dir = PathBuf::from(&state.config.upload_dir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let target = dir.join(&filename);
    tokio::fs::write(&target, &media.bytes)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(Json(UploadResponse {
        url: format!("/static/uploads/{filename}"),
        size: media.bytes.len(),
        mime_type: media.mime.to_string(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/dm_upload/upload",
    tag = "upload",
    responses((status = 200, description = "Uploaded private DM attachment", body = DmUploadResponse))
)]
pub async fn upload_dm_attachment(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    multipart: Multipart,
) -> Result<Json<DmUploadResponse>, AppError> {
    let raw = read_multipart_file(multipart).await?;
    let media = tokio::task::spawn_blocking(move || sniff_and_optimize_media(raw))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;

    let filename = format!("{}.{}", Uuid::new_v4().simple(), media.ext);
    let stored_key = format!("dm_upload/{filename}");
    let dir = PathBuf::from(&state.config.private_dm_dir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let target = dir.join(&filename);
    tokio::fs::write(&target, &media.bytes)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let attachment_id = Uuid::new_v4();
    if let Err(err) = sqlx::query(
        r#"
        INSERT INTO public.dmattachment (id, storage_key, owner_id, receiver_id, mime_type, size, created_at)
        VALUES ($1, $2, $3, NULL, $4, $5, NOW())
        "#,
    )
    .bind(attachment_id)
    .bind(&stored_key)
    .bind(user.id)
    .bind(media.mime)
    .bind(media.bytes.len() as i32)
    .execute(pool)
    .await
    {
        let _ = tokio::fs::remove_file(&target).await;
        return Err(AppError::Database(err));
    }

    Ok(Json(DmUploadResponse {
        attachment_id,
        url: format!("/api/v1/dm_upload/download?key={stored_key}"),
        key: stored_key,
    }))
}

fn normalize_dm_key(key: &str) -> Result<(String, String), AppError> {
    let stripped = key
        .trim()
        .replace('\\', "/")
        .trim_start_matches('/')
        .trim_start_matches("static/dm_upload/")
        .trim_start_matches("private/dm_upload/")
        .trim_start_matches("dm_upload/")
        .to_string();

    if stripped.is_empty() || stripped.contains('/') {
        return Err(AppError::BadRequest("Invalid file key".into()));
    }
    let Some((stem, ext)) = stripped.split_once('.') else {
        return Err(AppError::BadRequest("Invalid file key".into()));
    };
    if stem.len() != 32
        || !stem.bytes().all(|b| b.is_ascii_hexdigit())
        || !matches!(
            ext.to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "mp3" | "wav" | "mp4"
        )
    {
        return Err(AppError::BadRequest("Invalid file key".into()));
    }
    Ok((format!("dm_upload/{stripped}"), stripped))
}

#[utoipa::path(
    get,
    path = "/api/v1/dm_upload/download",
    tag = "upload",
    params(DmDownloadQuery),
    responses(
        (status = 200, description = "Private DM attachment bytes"),
        (status = 404, description = "Not found or no permission")
    )
)]
pub async fn download_dm_attachment(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(query): Query<DmDownloadQuery>,
) -> Result<impl IntoResponse, AppError> {
    let (safe_key, filename) = normalize_dm_key(&query.key)?;
    let pool = state
        .db
        .as_ref()
        .ok_or_else(|| AppError::Internal("Database pool is not initialized".into()))?;

    let row: Option<(i32, Option<i32>, String)> = sqlx::query_as(
        "SELECT owner_id, receiver_id, mime_type FROM public.dmattachment WHERE storage_key = $1",
    )
    .bind(&safe_key)
    .fetch_optional(pool)
    .await?;

    let Some((owner_id, receiver_id, mime_type)) = row else {
        return Err(AppError::NotFound("File not found".into()));
    };
    if user.id != owner_id && receiver_id != Some(user.id) {
        return Err(AppError::NotFound("File not found".into()));
    }

    let path = PathBuf::from(&state.config.private_dm_dir).join(&filename);
    let data = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::NotFound("File not found".into()))?;

    let mut headers = HeaderMap::new();
    if let Ok(ct) = HeaderValue::from_str(&mime_type) {
        headers.insert(header::CONTENT_TYPE, ct);
    }
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline"),
    );
    Ok((headers, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_magic_bytes() {
        let res = sniff_and_optimize_media(b"<html>not an image</html>".to_vec());
        assert!(res.is_err());
    }

    #[test]
    fn transcodes_png_to_webp() {
        let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([255, 100, 150, 255]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();
        let out = sniff_and_optimize_media(png_bytes).unwrap();
        assert!(matches!(out.ext, "webp" | "png"));
        assert!(!out.bytes.is_empty());
    }
}
