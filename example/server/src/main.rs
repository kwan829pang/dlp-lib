mod api;
mod config;

use tiny_http::Server;

const BIND: &str = "127.0.0.1:8787";

fn main() {
    let engine = match config::load_engine() {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("config error: {err}");
            std::process::exit(1);
        }
    };
    let server = match Server::http(BIND) {
        Ok(server) => server,
        Err(err) => {
            eprintln!("bind error: {err}");
            std::process::exit(1);
        }
    };
    println!("listening on http://{BIND}");
    for request in server.incoming_requests() {
        api::handle(&engine, request);
    }
}
