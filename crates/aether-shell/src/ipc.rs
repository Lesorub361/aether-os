use aether_proto::{default_socket_path, DaemonRequest, DaemonResponse, SystemSnapshot};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub struct DaemonClient {
    socket_path: String,
}

impl DaemonClient {
    pub fn new() -> Self {
        Self {
            socket_path: default_socket_path(),
        }
    }

    pub fn send(&self, req: &DaemonRequest) -> Option<DaemonResponse> {
        let mut stream = UnixStream::connect(&self.socket_path).ok()?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
        let mut line = serde_json::to_string(req).ok()?;
        line.push('\n');
        stream.write_all(line.as_bytes()).ok()?;
        let mut resp_line = String::new();
        BufReader::new(stream).read_line(&mut resp_line).ok()?;
        serde_json::from_str::<DaemonResponse>(&resp_line).ok()
    }

    pub fn fetch_snapshot_or_demo(&self) -> SystemSnapshot {
        match self.send(&DaemonRequest::GetSnapshot) {
            Some(DaemonResponse::Snapshot { data }) => data,
            _ => SystemSnapshot::demo_begonia(),
        }
    }
}
