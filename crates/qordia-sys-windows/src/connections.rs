//! Which process is at the other end of a connection within this computer.

use core::ptr;
use std::net::SocketAddrV4;

use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, TCP_TABLE_OWNER_PID_CONNECTIONS,
};
use windows_sys::Win32::Networking::WinSock::AF_INET;

use crate::error::SysError;

const CALL: &str = "GetExtendedTcpTable";

/// How many times the table may outgrow the room made for it.
const TRIES: u32 = 3;

/// The numbers in a row of the table (`MIB_TCPROW_OWNER_PID`): the state, the address and port at each
/// end, and the process.
const ROW: usize = 6;

/// The id of the process that made the connection from `from` to `to`, both on this computer. `None` when
/// there is no such connection.
///
/// # Errors
///
/// [`SysError`] when Windows does not say.
pub fn process_of(from: SocketAddrV4, to: SocketAddrV4) -> Result<Option<u32>, SysError> {
    let table = connections()?;
    let count = usize::try_from(table.first().copied().unwrap_or(0)).unwrap_or(0);
    let (rows, _) = table.get(1..).unwrap_or_default().as_chunks::<ROW>();
    let mut processes = rows.iter().take(count).filter_map(|row| {
        let [_, address, port, to_address, to_port, process] = *row;
        let is = |end: SocketAddrV4, address: u32, port: u32| {
            let [high, low, ..] = port.to_ne_bytes();
            address.to_ne_bytes() == end.ip().octets()
                && u16::from_be_bytes([high, low]) == end.port()
        };
        (is(from, address, port) && is(to, to_address, to_port)).then_some(process)
    });
    Ok(processes.next())
}

/// The TCP connections of this computer over IPv4: how many there are, then a row of each.
fn connections() -> Result<Vec<u32>, SysError> {
    let mut table = Vec::new();
    for _ in 0..TRIES {
        let mut bytes = u32::try_from(table.len() * size_of::<u32>()).unwrap_or(0);
        let code = read(&mut table, &mut bytes);
        if code == NO_ERROR {
            return Ok(table);
        }
        if code != ERROR_INSUFFICIENT_BUFFER {
            return Err(SysError { call: CALL, code });
        }
        // With room for a few that open before the next try.
        let numbers = usize::try_from(bytes).unwrap_or(0) / size_of::<u32>();
        table = vec![0; numbers + 16 * ROW];
    }
    Err(SysError {
        call: CALL,
        code: ERROR_INSUFFICIENT_BUFFER,
    })
}

/// Fills `table`, which has room for `bytes`, or sets `bytes` to the room that it takes.
#[allow(unsafe_code)]
fn read(table: &mut [u32], bytes: &mut u32) -> u32 {
    let room = if table.is_empty() {
        ptr::null_mut()
    } else {
        table.as_mut_ptr().cast()
    };
    // SAFETY: `room` is null, or points to `bytes` bytes that are borrowed for the call and aligned as the
    // table's numbers are. `bytes` is ours. Windows writes no more than that, and keeps neither.
    unsafe {
        GetExtendedTcpTable(
            room,
            bytes,
            0,
            u32::from(AF_INET),
            TCP_TABLE_OWNER_PID_CONNECTIONS,
            0,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};

    use super::*;

    fn v4(address: SocketAddr) -> SocketAddrV4 {
        let SocketAddr::V4(address) = address else {
            panic!("{address}")
        };
        address
    }

    #[test]
    fn a_connection_is_of_the_process_that_made_it() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let bridge = v4(listener.local_addr().unwrap());
        let stream = TcpStream::connect(bridge).unwrap();
        let from = v4(stream.local_addr().unwrap());
        assert_eq!(process_of(from, bridge), Ok(Some(std::process::id())));
        let nobody = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1);
        assert_eq!(process_of(nobody, bridge), Ok(None));
    }
}
