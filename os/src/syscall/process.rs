//! Process management syscalls
use crate::config::PAGE_SIZE;
use crate::mm::{
    translated_byte_buffer, MapPermission, PageTable, PTEFlags, VirtAddr,
};
use crate::task::{
    change_program_brk,
    current_user_token,
    exit_current_and_run_next,
    mmap_current,
    munmap_current,
    suspend_current_and_run_next,
};
use crate::timer::get_time_us;

#[repr(C)]
#[derive(Debug)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

/// task exits and submit an exit code
pub fn sys_exit(_exit_code: i32) -> ! {
    trace!("kernel: sys_exit");
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

/// current task gives up resources for other tasks
pub fn sys_yield() -> isize {
    trace!("kernel: sys_yield");
    suspend_current_and_run_next();
    0
}

/// YOUR JOB: get time with second and microsecond
/// HINT: You might reimplement it with virtual memory management.
/// HINT: What if [`TimeVal`] is splitted by two pages ?
pub fn sys_get_time(ts: *mut TimeVal, _tz: usize) -> isize {
    trace!("kernel: sys_get_time");

    let us = get_time_us();
    let time = TimeVal {
        sec: us / 1_000_000,
        usec: us % 1_000_000,
    };

    let src = unsafe {
        core::slice::from_raw_parts(
            &time as *const TimeVal as *const u8,
            core::mem::size_of::<TimeVal>(),
        )
    };

    let buffers = translated_byte_buffer(
        current_user_token(),
        ts as *const u8,
        src.len(),
    );

    let mut offset = 0;
    for buffer in buffers {
        let len = buffer.len();
        buffer.copy_from_slice(&src[offset..offset + len]);
        offset += len;
    }

    0
}

/// TODO: Finish sys_trace to pass testcases
/// HINT: You might reimplement it with virtual memory management.
pub fn sys_trace(trace_request: usize,id: usize,data: usize,) -> isize {
    trace!("kernel: sys_trace");
    if trace_request == 2 {
        return crate::task::current_syscall_count(id);
    }

    if trace_request > 2 {
        return -1;
    }

    let va = VirtAddr::from(id);
    let page_table = PageTable::from_token(current_user_token());

    let pte = match page_table.translate(va.floor()) {
        Some(pte) if pte.is_valid() => pte,
        _ => return -1,
    };

    let flags = pte.flags();

    if (flags & PTEFlags::U) == PTEFlags::empty() {
        return -1;
    }

    let offset = va.page_offset();
    let bytes = pte.ppn().get_bytes_array();

    match trace_request {
        0 => {
            if (flags & PTEFlags::R) == PTEFlags::empty() {
                -1
            } else {
                bytes[offset] as isize
            }
        }
        1 => {
            if (flags & PTEFlags::W) == PTEFlags::empty() {
                -1
            } else {
                bytes[offset] = data as u8;
                0
            }
        }
        _ => -1,
    }
}

// YOUR JOB: Implement mmap.
pub fn sys_mmap(
    start: usize,
    len: usize,
    prot: usize,
) -> isize {
    trace!("kernel: sys_mmap");

    if start % PAGE_SIZE != 0 {
        return -1;
    }

    if prot & !0x7 != 0 || prot & 0x7 == 0 {
        return -1;
    }

    let mut permission = MapPermission::U;

    if prot & 0x1 != 0 {
        permission |= MapPermission::R;
    }
    if prot & 0x2 != 0 {
        permission |= MapPermission::W;
    }
    if prot & 0x4 != 0 {
        permission |= MapPermission::X;
    }

    if mmap_current(start, len, permission) {
        0
    } else {
        -1
    }
}

// YOUR JOB: Implement munmap.
pub fn sys_munmap(start: usize, len: usize) -> isize {
    trace!("kernel: sys_munmap");

    if start % PAGE_SIZE != 0 {
        return -1;
    }

    if munmap_current(start, len) {
        0
    } else {
        -1
    }
}
/// change data segment size
pub fn sys_sbrk(size: i32) -> isize {
    trace!("kernel: sys_sbrk");
    if let Some(old_brk) = change_program_brk(size) {
        old_brk as isize
    } else {
        -1
    }
}
