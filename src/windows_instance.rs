use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{FromRawHandle, RawHandle},
    },
    path::PathBuf,
    ptr, thread,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, ERROR_PIPE_CONNECTED,
        GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    },
    Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING, PIPE_ACCESS_DUPLEX},
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, WaitNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
            PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
        Threading::CreateMutexW,
    },
};

const MUTEX_NAME: &str = "Local\\in.tl2a.airEcho";
const PIPE_NAME: &str = "\\\\.\\pipe\\in.tl2a.airEcho";
const MAX_FRAME_SIZE: usize = 1024 * 1024;
const PIPE_BUFFER_SIZE: u32 = MAX_FRAME_SIZE as u32;
const PIPE_RETRY_TIMEOUT: Duration = Duration::from_secs(10);

pub struct PrimaryInstance {
    _mutex: HANDLE,
    pub requests: async_channel::Receiver<Vec<PathBuf>>,
}

impl Drop for PrimaryInstance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self._mutex) };
    }
}

pub enum Startup {
    Primary(PrimaryInstance),
    Forwarded,
}

pub fn start_or_forward(args: impl IntoIterator<Item = OsString>) -> io::Result<Startup> {
    let mutex_name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(Some(0)).collect();
    unsafe { SetLastError(0) };
    let mutex = unsafe { CreateMutexW(ptr::null(), 0, mutex_name.as_ptr()) };
    if mutex.is_null() {
        return Err(io::Error::last_os_error());
    }

    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(mutex) };
        send_request(args.into_iter().map(PathBuf::from).collect())?;
        return Ok(Startup::Forwarded);
    }

    let (sender, requests) = async_channel::unbounded();
    thread::Builder::new()
        .name("airecho-instance-pipe".into())
        .spawn(move || serve_requests(sender))?;

    Ok(Startup::Primary(PrimaryInstance {
        _mutex: mutex,
        requests,
    }))
}

fn serve_requests(sender: async_channel::Sender<Vec<PathBuf>>) {
    let pipe_name: Vec<u16> = PIPE_NAME.encode_utf16().chain(Some(0)).collect();
    loop {
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER_SIZE,
                PIPE_BUFFER_SIZE,
                0,
                ptr::null(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            eprintln!(
                "[windows] failed to create instance pipe: {}",
                io::Error::last_os_error()
            );
            return;
        }

        let connected = unsafe { ConnectNamedPipe(pipe, ptr::null_mut()) } != 0
            || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if connected {
            let mut stream = unsafe { File::from_raw_handle(pipe as RawHandle) };
            if let Err(error) = read_request(&mut stream).and_then(|request| {
                sender
                    .send_blocking(request)
                    .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "app is shutting down"))
            }) {
                eprintln!("[windows] failed to receive instance request: {error}");
            }
        } else {
            unsafe { CloseHandle(pipe) };
        }
    }
}

fn send_request(paths: Vec<PathBuf>) -> io::Result<()> {
    let frame = encode_paths(&paths)?;
    let pipe_name: Vec<u16> = PIPE_NAME.encode_utf16().chain(Some(0)).collect();
    let deadline = Instant::now() + PIPE_RETRY_TIMEOUT;

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the running AirEcho instance did not accept the request",
            ));
        }
        let wait_ms = remaining.as_millis().min(u32::MAX as u128) as u32;
        if unsafe { WaitNamedPipeW(pipe_name.as_ptr(), wait_ms) } == 0 {
            let error = io::Error::last_os_error();
            if Instant::now() >= deadline {
                return Err(error);
            }
            thread::sleep(Duration::from_millis(100));
            continue;
        }

        let pipe = unsafe {
            CreateFileW(
                pipe_name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                ptr::null_mut(),
            )
        };
        if pipe == INVALID_HANDLE_VALUE {
            if Instant::now() >= deadline {
                return Err(io::Error::last_os_error());
            }
            continue;
        }

        let mut stream = unsafe { File::from_raw_handle(pipe as RawHandle) };
        stream.write_all(&(frame.len() as u32).to_le_bytes())?;
        stream.write_all(&frame)?;
        stream.flush()?;
        return Ok(());
    }
}

fn read_request(stream: &mut File) -> io::Result<Vec<PathBuf>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_FRAME_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "instance request is too large",
        ));
    }
    let mut frame = vec![0; length];
    stream.read_exact(&mut frame)?;
    decode_paths(&frame)
}

fn encode_paths(paths: &[PathBuf]) -> io::Result<Vec<u8>> {
    let count = u32::try_from(paths.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many files"))?;
    let mut frame = Vec::new();
    frame.extend_from_slice(&count.to_le_bytes());

    for path in paths {
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        let length = u32::try_from(wide.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "file path is too long"))?;
        frame.extend_from_slice(&length.to_le_bytes());
        for unit in wide {
            frame.extend_from_slice(&unit.to_le_bytes());
        }
        if frame.len() > MAX_FRAME_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "instance request is too large",
            ));
        }
    }
    Ok(frame)
}

fn decode_paths(frame: &[u8]) -> io::Result<Vec<PathBuf>> {
    let mut cursor = 0;
    let count = read_u32(frame, &mut cursor)? as usize;
    let mut paths = Vec::with_capacity(count.min(frame.len() / 4));

    for _ in 0..count {
        let length = read_u32(frame, &mut cursor)? as usize;
        let byte_length = length.checked_mul(2).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid file path length")
        })?;
        let end = cursor.checked_add(byte_length).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid file path length")
        })?;
        let bytes = frame
            .get(cursor..end)
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "truncated file path"))?;
        let wide = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        paths.push(PathBuf::from(OsString::from_wide(&wide)));
        cursor = end;
    }

    if cursor != frame.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "instance request has trailing data",
        ));
    }
    Ok(paths)
}

fn read_u32(frame: &[u8], cursor: &mut usize) -> io::Result<u32> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid instance request"))?;
    let bytes = frame.get(*cursor..end).ok_or_else(|| {
        io::Error::new(io::ErrorKind::UnexpectedEof, "truncated instance request")
    })?;
    *cursor = end;
    Ok(u32::from_le_bytes(
        bytes.try_into().expect("slice length checked"),
    ))
}

#[cfg(test)]
mod tests {
    use super::{decode_paths, encode_paths};
    use std::{ffi::OsString, path::PathBuf};

    #[test]
    fn encodes_and_decodes_file_requests() {
        let paths = vec![
            PathBuf::from(r"C:\Users\Public\photo.jpg"),
            PathBuf::from(r"D:\Shared Files\report.pdf"),
        ];
        assert_eq!(decode_paths(&encode_paths(&paths).unwrap()).unwrap(), paths);
    }

    #[test]
    fn empty_request_is_an_activate_request() {
        assert_eq!(
            decode_paths(&encode_paths(&[]).unwrap()).unwrap(),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn rejects_truncated_request() {
        let frame = encode_paths(&[PathBuf::from(OsString::from("file.txt"))]).unwrap();
        assert!(decode_paths(&frame[..frame.len() - 1]).is_err());
    }
}
