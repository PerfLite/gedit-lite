use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
    System::Threading::CreateMutexW,
};

use crate::settings;

#[derive(Serialize, Deserialize)]
struct Endpoint {
    port: u16,
    token: String,
}

#[derive(Serialize, Deserialize)]
pub struct OpenRequest {
    pub path: Option<PathBuf>,
    token: String,
}

pub struct Primary {
    _mutex: Mutex,
    pub receiver: Option<Receiver<OpenRequest>>,
}

struct Mutex(HANDLE);

impl Drop for Mutex {
    fn drop(&mut self) {
        // SAFETY: this is the live handle returned by CreateMutexW, owned only here.
        unsafe { CloseHandle(self.0) };
    }
}

fn endpoint_path() -> Result<PathBuf, String> {
    Ok(settings::data_dir()
        .ok_or("Не удалось определить папку приложения")?
        .join("ipc.json"))
}

fn forward(path: Option<PathBuf>) -> Result<(), String> {
    let endpoint_path = endpoint_path()?;
    for _ in 0..50 {
        if let Ok(data) = std::fs::read(&endpoint_path)
            && let Ok(endpoint) = serde_json::from_slice::<Endpoint>(&data)
        {
            let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, endpoint.port);
            if let Ok(mut stream) =
                TcpStream::connect_timeout(&address.into(), Duration::from_millis(150))
            {
                let request = OpenRequest {
                    path: path.clone(),
                    token: endpoint.token,
                };
                if let Ok(data) = serde_json::to_vec(&request) {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    if stream.write_all(&data).is_ok() && stream.write_all(b"\n").is_ok() {
                        let mut response = String::new();
                        if BufReader::new(stream).read_line(&mut response).is_ok()
                            && response == "OK\n"
                        {
                            return Ok(());
                        }
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err("Не удалось передать файл работающему редактору".into())
}

/// Returns None when this launch has forwarded its path to the running instance.
pub fn acquire(path: Option<PathBuf>) -> Result<Option<Primary>, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut hash = DefaultHasher::new();
    executable.to_string_lossy().to_lowercase().hash(&mut hash);
    let name = format!("Local\\gedit-lite-{:016x}", hash.finish());
    let wide = std::ffi::OsStr::new(&name)
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    // SAFETY: the name is null-terminated and remains alive for the call.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    if handle.is_null() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: GetLastError immediately follows CreateMutexW on this thread.
    let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let mutex = Mutex(handle);
    if existing {
        forward(path)?;
        return Ok(None);
    }

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let token = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    );
    let endpoint = Endpoint {
        port: listener.local_addr().map_err(|e| e.to_string())?.port(),
        token: token.clone(),
    };
    let destination = endpoint_path()?;
    std::fs::create_dir_all(
        destination
            .parent()
            .ok_or("Некорректная папка приложения")?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        &destination,
        serde_json::to_vec(&endpoint).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for connection in listener.incoming() {
            let Ok(mut stream) = connection else { break };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut line = String::new();
            if BufReader::new(&stream)
                .take(1_048_576)
                .read_line(&mut line)
                .is_ok()
                && let Ok(request) = serde_json::from_str::<OpenRequest>(&line)
                && request.token == token
                && sender.send(request).is_ok()
            {
                let _ = stream.write_all(b"OK\n");
            }
        }
    });
    Ok(Some(Primary {
        _mutex: mutex,
        receiver: Some(receiver),
    }))
}
