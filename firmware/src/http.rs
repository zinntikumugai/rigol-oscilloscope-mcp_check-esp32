//! HTTP API + web UI. Handlers are thin: parsing/validation/status live in sigcore.
use crate::net;
use crate::state::State;
use anyhow::{anyhow, Result};
use esp_idf_svc::http::server::{Configuration, EspHttpConnection, EspHttpServer, Request};
use esp_idf_svc::http::Method;
use esp_idf_svc::io::{Read, Write};
use esp_idf_svc::nvs::{EspNvs, NvsDefault};
use sigcore::status::Status;
use sigcore::wifi::{Credentials, WifiInfo};
use sigcore::{api, pins, Mode};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("../web/index.html");
const MAX_BODY: usize = 4096;
type Req<'a, 'b> = Request<&'a mut EspHttpConnection<'b>>;

fn send(req: Req, status: u16, ctype: &str, body: &str) -> Result<()> {
    let mut r = req.into_response(status, None, &[("Content-Type", ctype), ("Cache-Control", "no-store")])?;
    r.write_all(body.as_bytes())?;
    Ok(())
}

fn json(req: Req, status: u16, v: &impl serde::Serialize) -> Result<()> {
    send(req, status, "application/json", &serde_json::to_string(v)?)
}

fn body(req: &mut Req) -> Result<Vec<u8>> {
    // Non-simple content type forces a CORS preflight (which we never answer), so other web pages can't drive the device.
    let ctype = req.connection().header("Content-Type").unwrap_or("");
    if !ctype.starts_with("application/json") {
        return Err(anyhow!("Content-Type must be application/json"));
    }
    let len: usize = req.connection().header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY {
        return Err(anyhow!("body too large ({len} > {MAX_BODY} bytes)"));
    }
    let mut buf = vec![0; len];
    req.read_exact(&mut buf).map_err(|e| anyhow!("read body: {e:?}"))?;
    Ok(buf)
}

/// Waits (bounded) until the generator runs the new mode, so the returned status is truthful.
fn wait_applied(state: &State, gen: u32) {
    let start = Instant::now();
    while !state.is_applied(gen) && start.elapsed() < Duration::from_millis(1500) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn reboot_soon() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(500));
        esp_idf_svc::hal::reset::restart();
    });
}

pub fn start(state: Arc<State>, wifi: WifiInfo, nvs: Arc<Mutex<EspNvs<NvsDefault>>>, boot: Instant) -> Result<EspHttpServer<'static>> {
    let mut server = EspHttpServer::new(&Configuration { max_uri_handlers: 16, stack_size: 12 * 1024, ..Default::default() })?;

    let status = {
        let (state, wifi) = (state.clone(), wifi.clone());
        move || {
            let (mode, err, frames, applied) = state.snapshot();
            Status::new(&mode, frames, err, applied, boot.elapsed().as_secs(), wifi.clone())
        }
    };

    server.fn_handler("/", Method::Get, |req| send(req, 200, "text/html; charset=utf-8", INDEX))?;
    server.fn_handler("/api", Method::Get, |req| json(req, 200, &api::describe()))?;
    server.fn_handler("/api/pins", Method::Get, |req| json(req, 200, &pins::all()))?;
    {
        let status = status.clone();
        server.fn_handler("/api/status", Method::Get, move |req| json(req, 200, &status()))?;
    }
    {
        let (state, status) = (state.clone(), status.clone());
        server.fn_handler("/api/mode", Method::Put, move |mut req| {
            let parsed = body(&mut req).map_err(|e| sigcore::ApiError::new(e.to_string())).and_then(|b| Mode::from_json(&b));
            match parsed {
                Ok(m) => {
                    // The generator finishes its current frame (<= 1 s by validation) before switching.
                    let gen = state.set_mode(m);
                    wait_applied(&state, gen);
                    json(req, 200, &status())
                }
                Err(e) => json(req, 400, &e),
            }
        })?;
    }
    {
        let (state, status) = (state.clone(), status.clone());
        server.fn_handler("/api/stop", Method::Post, move |req| {
            let gen = state.set_mode(Mode::Idle);
            wait_applied(&state, gen);
            json(req, 200, &status())
        })?;
    }
    {
        let (wifi, nvs) = (wifi.clone(), nvs.clone());
        server.fn_handler("/api/wifi", Method::Get, move |req| {
            let saved = net::load_credentials(&nvs.lock().unwrap()).map(|(s, _)| s);
            json(req, 200, &serde_json::json!({"current": wifi, "saved_ssid": saved, "hostname": format!("{}.local", net::HOSTNAME)}))
        })?;
    }
    {
        let nvs = nvs.clone();
        server.fn_handler("/api/wifi", Method::Post, move |mut req| {
            let creds = body(&mut req).map_err(|e| sigcore::ApiError::new(e.to_string())).and_then(|b| Credentials::from_json(&b));
            match creds {
                Ok(c) => {
                    net::save_credentials(&nvs.lock().unwrap(), &c.ssid, &c.password)?;
                    json(req, 200, &serde_json::json!({"ok": true, "message": format!(
                        "saved; rebooting to join '{}'. Then open http://{}.local/ (or check the router / serial log for the IP). \
                         If joining fails the setup AP comes back.", c.ssid, net::HOSTNAME)}))?;
                    reboot_soon();
                    Ok(())
                }
                Err(e) => json(req, 400, &e),
            }
        })?;
    }
    server.fn_handler("/api/wifi", Method::Delete, move |req| {
        net::erase_credentials(&nvs.lock().unwrap())?;
        json(req, 200, &serde_json::json!({"ok": true, "message": "credentials erased; rebooting into setup AP"}))?;
        reboot_soon();
        Ok::<(), anyhow::Error>(())
    })?;
    Ok(server)
}
