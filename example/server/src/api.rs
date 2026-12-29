use std::io::Read;
use std::sync::Mutex;

use dlp_logic::{Engine, MAX_PAYLOAD_LEN};
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response, StatusCode};

const MAX_BODY_LEN: usize = MAX_PAYLOAD_LEN + 4096;

#[derive(Deserialize)]
struct PayloadBody {
    payload: String,
}

#[derive(Serialize)]
struct ResultBody {
    result: String,
}

#[derive(Serialize)]
struct OkBody {
    ok: bool,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

pub fn handle(engine: &Mutex<Engine>, mut request: Request) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let response = match (method, url.as_str()) {
        (Method::Get, "/health") => json_ok(&OkBody { ok: true }),
        (Method::Post, "/v1/obfuscate") => transform(engine, &mut request, true),
        (Method::Post, "/v1/deobfuscate") => transform(engine, &mut request, false),
        _ => json_error(StatusCode(404), "not found"),
    };
    let _ = request.respond(response);
}

fn transform(
    engine: &Mutex<Engine>,
    request: &mut Request,
    encode: bool,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = match read_body(request) {
        Ok(body) => body,
        Err(status_err) => return status_err,
    };
    let parsed: PayloadBody = match serde_json::from_slice(&body) {
        Ok(parsed) => parsed,
        Err(_) => return json_error(StatusCode(400), "invalid json"),
    };
    let bytes = parsed.payload.as_bytes();
    if bytes.len() > MAX_PAYLOAD_LEN {
        return json_error(StatusCode(413), "payload exceeds cap");
    }

    let mut guard = match engine.lock() {
        Ok(guard) => guard,
        Err(_) => return json_error(StatusCode(500), "engine unavailable"),
    };
    let output = if encode {
        guard.obfuscate(bytes)
    } else {
        guard.deobfuscate(bytes)
    };
    drop(guard);

    match output {
        Ok(out) => match String::from_utf8(out) {
            Ok(result) => json_ok(&ResultBody { result }),
            Err(_) => json_error(StatusCode(500), "result is not utf-8"),
        },
        Err(err) => json_error(StatusCode(400), &err.to_string()),
    }
}

fn read_body(request: &mut Request) -> Result<Vec<u8>, Response<std::io::Cursor<Vec<u8>>>> {
    let mut body = Vec::new();
    let mut limited = request.as_reader().take((MAX_BODY_LEN as u64) + 1);
    if limited.read_to_end(&mut body).is_err() {
        return Err(json_error(StatusCode(400), "invalid body"));
    }
    if body.len() > MAX_BODY_LEN {
        return Err(json_error(StatusCode(413), "payload exceeds cap"));
    }
    Ok(body)
}

fn json_ok<T: Serialize>(value: &T) -> Response<std::io::Cursor<Vec<u8>>> {
    json_response(StatusCode(200), value)
}

fn json_error(status: StatusCode, message: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    json_response(
        status,
        &ErrorBody {
            error: message.to_string(),
        },
    )
}

fn json_response<T: Serialize>(
    status: StatusCode,
    value: &T,
) -> Response<std::io::Cursor<Vec<u8>>> {
    let body =
        serde_json::to_vec(value).unwrap_or_else(|_| b"{\"error\":\"encode failed\"}".to_vec());
    let mut response = Response::from_data(body).with_status_code(status);
    if let Ok(header) = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]) {
        response = response.with_header(header);
    }
    response
}
