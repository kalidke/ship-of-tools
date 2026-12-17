//! The process table, read in this process (Windows): one Toolhelp snapshot of every process's parent and executable
//! file name, one process's creation time and command line from one handle, and its executable path from another. No
//! PowerShell, WMI or other child, so no service whose first query can be cold and no wait to bound: the CIM listing
//! that took this place ran past 30 s in hosted runs (`docs/defects.md`,
//! WIN-CIM-LISTING-30S, WIN-CAPSULE-LISTING-CIM-BOUND).

use std::collections::HashMap;
use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, UNICODE_STRING};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// What one process handle tells of it.
#[derive(Debug)]
pub struct Details {
    /// The creation time, FILETIME bits.
    pub created: u64,
    /// The full command line, `None` when it cannot be read.
    pub command_line: Option<String>,
}

/// pid -> (parent pid, executable file name), one snapshot; `None` when the snapshot cannot be made. The snapshot keeps
/// a parent pid after the parent has exited, and Windows reuses pids: a caller that walks parent edges checks creation
/// times ([`details`]).
pub fn snapshot() -> Option<HashMap<u32, (u32, String)>> {
    // SAFETY: plain Win32 calls; `entry` is a stack-local out-param whose `dwSize` is set before the first call, and
    // the snapshot handle is closed on every path out.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut map = HashMap::new();
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry) != 0;
        while more {
            let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..len]);
            map.insert(entry.th32ProcessID, (entry.th32ParentProcessID, exe));
            more = Process32NextW(snap, &mut entry) != 0;
        }
        CloseHandle(snap);
        Some(map)
    }
}

/// A process's creation time and command line, from one handle, or `None` when its record cannot be opened (it has
/// ended, or is not this account's) or its creation time read.
pub fn details(pid: u32) -> Option<Details> {
    // SAFETY: `OpenProcess` returns null on failure; a non-null handle is closed before returning. The command line's
    // buffer is `u64` words, so the `UNICODE_STRING` header at its start is aligned, and the query writes the string's
    // characters into the same buffer, which outlives the slice read from it.
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let created = crate::identity::challenge_win::creation_filetime_bits(handle).ok();
        let mut need: u32 = 0;
        NtQueryInformationProcess(handle, ProcessCommandLineInformation, std::ptr::null_mut(), 0, &mut need);
        let command_line = if need == 0 {
            None
        } else {
            let mut buf = vec![0u64; (need as usize).div_ceil(8)];
            let status = NtQueryInformationProcess(
                handle,
                ProcessCommandLineInformation,
                buf.as_mut_ptr().cast(),
                (buf.len() * 8) as u32,
                &mut need,
            );
            let us = &*(buf.as_ptr() as *const UNICODE_STRING);
            if status < 0 || us.Buffer.is_null() {
                None
            } else {
                let wide = std::slice::from_raw_parts(us.Buffer, (us.Length / 2) as usize);
                Some(String::from_utf16_lossy(wide))
            }
        };
        CloseHandle(handle);
        created.map(|created| Details { created, command_line })
    }
}

/// A process's executable's full path, or `None` when its record cannot be opened or the path cannot be read.
pub fn image(pid: u32) -> Option<String> {
    // SAFETY: `OpenProcess` returns null on failure; a non-null handle is closed before returning. The path buffer is
    // `size` wide characters, and the call writes at most that many and sets `size` to the count written.
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 32768];
        let mut size = buf.len() as u32;
        let path = (QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut size) != 0)
            .then(|| String::from_utf16_lossy(&buf[..size as usize]));
        CloseHandle(handle);
        path
    }
}

#[cfg(test)]
#[path = "process_table_tests.rs"]
mod tests;
