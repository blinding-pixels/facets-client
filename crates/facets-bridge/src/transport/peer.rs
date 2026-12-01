use std::path::PathBuf;

use crate::transport::local_socket::UnixStream;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifiedPeerFacts {
    pub uid: u32,
    pub gid: u32,
    pub pid: Option<u32>,
    pub executable_path: Option<PathBuf>,
}

#[derive(Debug)]
pub enum PeerError {
    Io(std::io::Error),
    Unsupported,
}

#[cfg(target_os = "macos")]
pub fn capture_peer_facts(
    stream: &UnixStream,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Result<VerifiedPeerFacts, PeerError> {
    let (uid, gid) = macos_peer_ids(stream)?;
    let pid = macos_peer_pid(stream);
    let executable_path = pid.and_then(|pid| macos_executable_path(pid, diagnostics));
    Ok(VerifiedPeerFacts {
        uid,
        gid,
        pid,
        executable_path,
    })
}

#[cfg(target_os = "macos")]
fn macos_peer_ids(stream: &UnixStream) -> Result<(u32, u32), PeerError> {
    use std::os::fd::AsRawFd;

    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    let rc = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    if rc != 0 {
        return Err(PeerError::Io(std::io::Error::last_os_error()));
    }
    Ok((uid, gid))
}

#[cfg(target_os = "macos")]
fn macos_peer_pid(stream: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;

    let mut pid: libc::pid_t = 0;
    let mut pid_size = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERPID,
            &mut pid as *mut _ as *mut libc::c_void,
            &mut pid_size,
        )
    };
    (rc == 0 && pid > 0).then_some(pid as u32)
}

#[cfg(target_os = "macos")]
fn macos_executable_path(
    pid: u32,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Option<PathBuf> {
    use std::ffi::CStr;

    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let len = unsafe {
        libc::proc_pidpath(
            pid as libc::c_int,
            buffer.as_mut_ptr() as *mut libc::c_void,
            buffer.len() as u32,
        )
    };
    if len <= 0 {
        return None;
    }
    let path = match CStr::from_bytes_until_nul(&buffer) {
        Ok(path) => path,
        Err(std::ffi::FromBytesUntilNulError { .. }) => return None,
    };
    let path = match path.to_str() {
        Ok(path) => path,
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "bridge-peer-executable-utf8",
                facets_runtime::RuntimeDiagnosticStage::BRIDGE_AUTHORITY_CHECK,
                match error.error_len() {
                    Some(_) => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_PEER_EXECUTABLE_UTF8_INVALID,
                    None => facets_runtime::RuntimeDiagnosticErrorClass::BRIDGE_PEER_EXECUTABLE_UTF8_INCOMPLETE,
                },
                false,
            );
            return None;
        }
    };
    Some(PathBuf::from(path))
}

#[cfg(target_os = "linux")]
pub fn capture_peer_facts(
    stream: &UnixStream,
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Result<VerifiedPeerFacts, PeerError> {
    let credentials = linux_peer_credentials(stream)?;
    let executable_path = match std::fs::read_link(format!("/proc/{}/exe", credentials.pid)) {
        Ok(path) => Some(path),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "bridge-peer-executable-read-link",
                facets_runtime::RuntimeDiagnosticStage::BRIDGE_AUTHORITY_CHECK,
                facets_runtime::IoFailureSite::BridgePeerExecutableReadLinkIo.class(error.kind()),
                false,
            );
            None
        }
    };
    Ok(VerifiedPeerFacts {
        uid: credentials.uid,
        gid: credentials.gid,
        pid: Some(credentials.pid as u32),
        executable_path,
    })
}

#[cfg(target_os = "linux")]
fn linux_peer_credentials(stream: &UnixStream) -> Result<libc::ucred, PeerError> {
    use std::os::fd::AsRawFd;

    let mut credentials = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let rc = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut credentials as *mut _ as *mut libc::c_void,
            &mut size,
        )
    };
    if rc != 0 {
        return Err(PeerError::Io(std::io::Error::last_os_error()));
    }
    Ok(credentials)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn capture_peer_facts(
    _stream: &UnixStream,
    _diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Result<VerifiedPeerFacts, PeerError> {
    Err(PeerError::Unsupported)
}

#[cfg(test)]
pub fn current_process_peer_facts_for_tests() -> VerifiedPeerFacts {
    VerifiedPeerFacts {
        uid: current_effective_uid_for_tests(),
        gid: current_effective_gid_for_tests(),
        pid: Some(std::process::id()),
        executable_path: std::env::current_exe().ok(),
    }
}

#[cfg(test)]
fn current_effective_uid_for_tests() -> u32 {
    unsafe { libc::geteuid() }
}

#[cfg(test)]
fn current_effective_gid_for_tests() -> u32 {
    unsafe { libc::getegid() }
}
