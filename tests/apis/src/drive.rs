//! Google Drive: a related multipart upload, a resumable one, and downloads as a stream.

mod calls;
mod support;
mod types;

pub use support::*;
pub use types::*;

use concord_api::read::Stream;
use concord_api::{by_cursor, json, Body, ByteStream, Json, Secret};

concord_api::api! {
    /// Google Drive API v3: files listed, read, uploaded with their metadata, changed, deleted.
    pub client Drive(token: Secret) {
        base "https://www.googleapis.com";
        headers { "authorization" = "Bearer {token}"; }
        read Json;
        problem DriveProblem;

        part listing(q?: String, page_size?: u32, page_token?: String, fields?: String) {
            query { q; "pageSize" = page_size; "pageToken" = page_token; fields; }
            paginate by_cursor(page_token, FileList::next_page_token);
        }

        GET list(..listing) -> FileList { path "drive/v3/files"; }

        GET get(file_id: String, fields?: String) -> File {
            path "drive/v3/files/{file_id}";
            query { fields; }
        }

        /// The bytes of a file that is not a Google document (those are exported instead).
        GET download(file_id: String) -> ByteStream {
            path "drive/v3/files/{file_id}";
            query { "alt" = "media"; }
            read Stream;
        }

        /// The metadata and the content in one request, `multipart/related`: metadata first.
        POST upload(metadata: NewFile, content: Body) -> File {
            path "upload/drive/v3/files";
            query { "uploadType" = "multipart"; }
            body related(metadata, content);
        }

        PATCH update(file_id: String, changes: NewFile) -> File {
            path "drive/v3/files/{file_id}";
            body json(changes);
        }

        DELETE delete(file_id: String) {
            path "drive/v3/files/{file_id}";
            idempotent false;
        }
    }
}

concord_api::api! {
    /// Sends bytes to an established Drive resumable upload session.
    pub client DriveSessions {
        base "https://www.googleapis.com";

        /// Returns whether Drive completed the upload.
        PUT chunk(content_range: String, bytes: concord_api::Body) -> bool {
            headers { "content-range" = content_range; }
            body bytes;
            status { 308 => false, 2xx => true }
        }
    }
}

/// Sends one chunk to the returned session URL.
pub async fn send_chunk(
    sessions: &DriveSessions,
    session_url: &str,
    content_range: &str,
    bytes: concord_api::Body,
) -> drive_sessions::Result<bool> {
    concord_api::transfer::at_call(sessions.chunk(content_range, bytes), session_url)?.await
}
