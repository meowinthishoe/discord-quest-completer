//! Shows an activity in every Discord client that is running, for example the normal one and
//! Canary, through the local connection that each of them offers.
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::PathBuf;
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::Duration;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

const MAX_MESSAGE_SIZE: u32 = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);

trait Connection: Read + Write + Send {}
impl<T: Read + Write + Send> Connection for T {}

/// Discord shows the activity for as long as the connection is open.
static CONNECTIONS: Mutex<Vec<Box<dyn Connection>>> = Mutex::new(Vec::new());

#[derive(Deserialize)]
struct ActivityParams {
    app_id: String,
    details: Option<String>,
    state: Option<String>,
    #[serde(rename = "largeImageKey")]
    large_image_key: Option<String>,
    #[serde(rename = "largeImageText")]
    large_image_text: Option<String>,
    timestamp: Option<i64>,
    activity_kind: Option<u8>,
}

impl ActivityParams {
    fn to_activity(&self) -> Value {
        let mut activity = json!({
            "type": self.activity_kind.unwrap_or(0),
            "instance": false,
        });
        let filled = |value: &Option<String>| value.clone().filter(|text| !text.is_empty());

        if let Some(details) = filled(&self.details) {
            activity["details"] = details.into();
        }
        if let Some(state) = filled(&self.state) {
            activity["state"] = state.into();
        }
        if let Some(start) = self.timestamp {
            activity["timestamps"] = json!({ "start": start });
        }
        if let Some(image) = filled(&self.large_image_key) {
            activity["assets"] = json!({ "large_image": image });
            if let Some(text) = filled(&self.large_image_text) {
                activity["assets"]["large_text"] = text.into();
            }
        }
        activity
    }
}

/// Every running client listens on the first free number.
#[cfg(windows)]
fn addresses() -> Vec<PathBuf> {
    (0..10)
        .map(|id| PathBuf::from(format!(r"\\.\pipe\discord-ipc-{}", id)))
        .collect()
}

#[cfg(unix)]
fn addresses() -> Vec<PathBuf> {
    let folder = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(std::env::var_os)
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    // The other folders are used by the Flatpak versions
    [
        "",
        "app/com.discordapp.Discord",
        "app/com.discordapp.DiscordCanary",
    ]
    .iter()
    .flat_map(|app| (0..10).map(move |id| (app, id)))
    .map(|(app, id)| folder.join(app).join(format!("discord-ipc-{}", id)))
    .collect()
}

#[cfg(windows)]
fn open(address: &PathBuf) -> Result<Box<dyn Connection>> {
    let pipe = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(address)?;
    Ok(Box::new(pipe))
}

#[cfg(unix)]
fn open(address: &PathBuf) -> Result<Box<dyn Connection>> {
    Ok(Box::new(std::os::unix::net::UnixStream::connect(address)?))
}

fn send(connection: &mut dyn Connection, code: u32, data: &[u8]) -> Result<()> {
    let mut message = Vec::with_capacity(data.len() + 8);
    message.extend_from_slice(&code.to_le_bytes());
    message.extend_from_slice(&(data.len() as u32).to_le_bytes());
    message.extend_from_slice(data);
    connection.write_all(&message)?;
    connection.flush()
}

/// Waits for the next answer and turns the ones that report a problem into errors.
fn receive(connection: &mut dyn Connection) -> Result<Value> {
    loop {
        let mut number = [0; 4];
        connection.read_exact(&mut number)?;
        let code = u32::from_le_bytes(number);
        connection.read_exact(&mut number)?;
        let size = u32::from_le_bytes(number);
        if size > MAX_MESSAGE_SIZE {
            return Err(Error::new(ErrorKind::InvalidData, "Unexpected answer"));
        }
        let mut data = vec![0; size as usize];
        connection.read_exact(&mut data)?;

        let refused = |answer: &Value| {
            let message = answer["message"].as_str().unwrap_or("Unknown reason");
            Error::other(format!("Discord refused: {}", message))
        };
        match code {
            PING => send(connection, PONG, &data)?,
            CLOSE => return Err(refused(&serde_json::from_slice(&data)?)),
            FRAME => {
                let answer: Value = serde_json::from_slice(&data)?;
                if answer["evt"] == "ERROR" {
                    return Err(refused(&answer["data"]));
                }
                return Ok(answer);
            }
            _ => return Err(Error::new(ErrorKind::InvalidData, "Unexpected answer")),
        }
    }
}

fn show_activity(connection: &mut dyn Connection, app_id: &str, activity: &Value) -> Result<()> {
    let handshake = json!({ "v": 1, "client_id": app_id });
    send(connection, HANDSHAKE, handshake.to_string().as_bytes())?;
    receive(connection)?;

    let command = json!({
        "cmd": "SET_ACTIVITY",
        "nonce": "1",
        "args": { "pid": std::process::id(), "activity": activity },
    });
    send(connection, FRAME, command.to_string().as_bytes())?;
    receive(connection)?;
    Ok(())
}

/// Shows the activity in all clients at the given addresses, and fails only if none accepts it.
fn connect_all(
    addresses: Vec<PathBuf>,
    params: &ActivityParams,
    timeout: Duration,
) -> std::result::Result<Vec<Box<dyn Connection>>, String> {
    let (sender, results) = mpsc::channel();
    for address in addresses {
        // Not running, or its connection is busy
        let Ok(mut connection) = open(&address) else {
            continue;
        };
        let (sender, app_id, activity) =
            (sender.clone(), params.app_id.clone(), params.to_activity());
        // On a thread of its own, so a client that doesn't answer can't block the others
        thread::spawn(move || {
            let result = show_activity(connection.as_mut(), &app_id, &activity);
            let _ = sender.send(result.map(|_| connection));
        });
    }
    drop(sender);

    let deadline = std::time::Instant::now() + timeout;
    let mut connections = Vec::new();
    let mut problem = "No running Discord was found".to_string();
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match results.recv_timeout(left) {
            Ok(Ok(connection)) => connections.push(connection),
            Ok(Err(e)) => problem = e.to_string(),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                problem = "Discord did not answer".to_string();
                break;
            }
        }
    }

    if connections.is_empty() {
        return Err(problem);
    }
    Ok(connections)
}

/// Shows the activity in every running Discord client and returns how many there are.
#[tauri::command(rename_all = "snake_case")]
pub async fn connect_to_discord(activity_json: String) -> std::result::Result<usize, String> {
    let params: ActivityParams = serde_json::from_str(&activity_json)
        .map_err(|e| format!("Failed to parse activity JSON: {}", e))?;

    disconnect_from_discord();
    let connections =
        tauri::async_runtime::spawn_blocking(move || connect_all(addresses(), &params, TIMEOUT))
            .await
            .map_err(|e| e.to_string())??;
    let count = connections.len();
    *CONNECTIONS.lock().unwrap() = connections;
    Ok(count)
}

#[tauri::command]
pub fn disconnect_from_discord() {
    CONNECTIONS.lock().unwrap().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(json: Value) -> ActivityParams {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn builds_the_activity() {
        assert_eq!(
            params(json!({ "app_id": "1" })).to_activity(),
            json!({ "type": 0, "instance": false })
        );
        assert_eq!(
            params(json!({
                "app_id": "1", "details": "a", "state": "", "activity_kind": 3, "timestamp": 5,
                "largeImageKey": "image", "largeImageText": "text",
            }))
            .to_activity(),
            json!({
                "type": 3, "instance": false, "details": "a", "timestamps": { "start": 5 },
                "assets": { "large_image": "image", "large_text": "text" },
            })
        );
    }

    #[cfg(unix)]
    fn test_address(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("dqc-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_file(&path);
        path
    }

    #[cfg(windows)]
    fn test_address(name: &str) -> PathBuf {
        format!(r"\\.\pipe\dqc-{}-{}", std::process::id(), name).into()
    }

    /// Plays a Discord client that answers with the given messages. The returned channel gets
    /// what it received, and closes when the app disconnects.
    fn fake_discord(name: &str, answers: Vec<(u32, Value)>) -> (PathBuf, mpsc::Receiver<Value>) {
        let address = test_address(name);
        let (sender, received) = mpsc::channel();
        let (ready, wait) = mpsc::channel();
        let path = address.clone();
        thread::spawn(move || {
            #[cfg(unix)]
            let mut client = {
                let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
                ready.send(()).unwrap();
                listener.accept().unwrap().0
            };
            #[cfg(windows)]
            let mut client = windows_pipe::accept(&path, &ready);

            let read = |client: &mut dyn Connection| -> Result<Value> {
                let mut header = [0; 8];
                client.read_exact(&mut header)?;
                let mut data =
                    vec![0; u32::from_le_bytes(header[4..].try_into().unwrap()) as usize];
                client.read_exact(&mut data)?;
                Ok(serde_json::from_slice(&data)?)
            };
            for (code, answer) in answers {
                sender.send(read(&mut client).unwrap()).unwrap();
                send(&mut client, code, answer.to_string().as_bytes()).unwrap();
            }
            // Blocks until the app disconnects
            let _ = read(&mut client);
        });
        wait.recv().unwrap();
        (address, received)
    }

    #[cfg(windows)]
    mod windows_pipe {
        use super::*;
        use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
        use tokio::runtime::{Builder, Runtime};

        pub struct Client(Runtime, NamedPipeServer);

        pub fn accept(path: &PathBuf, ready: &mpsc::Sender<()>) -> Client {
            let runtime = Builder::new_current_thread().enable_all().build().unwrap();
            let pipe = runtime.block_on(async {
                let pipe = ServerOptions::new().create(path).unwrap();
                ready.send(()).unwrap();
                pipe.connect().await.unwrap();
                pipe
            });
            Client(runtime, pipe)
        }

        impl Read for Client {
            fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
                use tokio::io::AsyncReadExt;
                self.0.block_on(self.1.read(buffer))
            }
        }

        impl Write for Client {
            fn write(&mut self, buffer: &[u8]) -> Result<usize> {
                use tokio::io::AsyncWriteExt;
                self.0.block_on(self.1.write(buffer))
            }
            fn flush(&mut self) -> Result<()> {
                Ok(())
            }
        }
    }

    fn accepts() -> Vec<(u32, Value)> {
        vec![
            (FRAME, json!({ "cmd": "DISPATCH", "evt": "READY" })),
            (FRAME, json!({ "cmd": "SET_ACTIVITY", "evt": null })),
        ]
    }

    #[test]
    fn shows_the_activity_in_every_client() {
        let (normal, normal_received) = fake_discord("normal", accepts());
        let (canary, canary_received) = fake_discord("canary", accepts());
        let missing = test_address("missing");

        let connections = connect_all(
            vec![normal, missing, canary],
            &params(json!({ "app_id": "42" })),
            TIMEOUT,
        )
        .unwrap();
        assert_eq!(connections.len(), 2);

        for received in [&normal_received, &canary_received] {
            assert_eq!(received.recv().unwrap()["client_id"], "42");
            assert_eq!(received.recv().unwrap()["cmd"], "SET_ACTIVITY");
            // Still connected, so Discord keeps showing it
            assert_eq!(
                received.recv_timeout(Duration::from_millis(200)),
                Err(mpsc::RecvTimeoutError::Timeout)
            );
        }
        drop(connections);
        for received in [normal_received, canary_received] {
            assert_eq!(
                received.recv_timeout(Duration::from_secs(5)),
                Err(mpsc::RecvTimeoutError::Disconnected)
            );
        }
    }

    #[test]
    fn one_failing_client_does_not_affect_the_others() {
        let refusal = vec![(
            CLOSE,
            json!({ "code": 4000, "message": "Invalid Client ID" }),
        )];
        let (refusing, _refusing) = fake_discord("refusing", refusal.clone());
        let (silent, _silent) = fake_discord("silent", vec![]);
        let (working, _working) = fake_discord("working", accepts());
        let activity = params(json!({ "app_id": "42" }));

        let timeout = Duration::from_secs(1);
        let connections = connect_all(vec![refusing, silent, working], &activity, timeout);
        assert_eq!(connections.unwrap().len(), 1);

        let (refusing, _refusing) = fake_discord("refusing-2", refusal);
        let error = connect_all(vec![refusing], &activity, TIMEOUT)
            .err()
            .unwrap();
        assert!(error.contains("Invalid Client ID"), "{error}");

        let error = connect_all(vec![test_address("none")], &activity, TIMEOUT)
            .err()
            .unwrap();
        assert!(error.contains("No running Discord"), "{error}");
    }
}
