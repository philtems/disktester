use std::fs::OpenOptions;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use rand::Rng;

const BUFFER_SIZE: usize = 10 * 1024 * 1024; // 10 MB

static RUNNING: AtomicBool = AtomicBool::new(true);

// Terminal capabilities detection
struct TerminalCapabilities {
    supports_color: bool,
    supports_cursor_movement: bool,
}

impl TerminalCapabilities {
    fn detect() -> Self {
        #[cfg(target_os = "windows")]
        {
            use winapi::um::consoleapi::GetConsoleMode;
            use winapi::um::processenv::GetStdHandle;
            use winapi::um::winbase::STD_OUTPUT_HANDLE;
            
            unsafe {
                let handle = GetStdHandle(STD_OUTPUT_HANDLE);
                let mut mode: u32 = 0;
                
                if GetConsoleMode(handle, &mut mode) != 0 {
                    // Enable virtual terminal processing if available
                    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
                    if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
                        return TerminalCapabilities {
                            supports_color: true,
                            supports_cursor_movement: true,
                        };
                    }
                }
            }
            
            // Fallback to no ANSI support
            TerminalCapabilities {
                supports_color: false,
                supports_cursor_movement: false,
            }
        }
        
        #[cfg(not(target_os = "windows"))]
        {
            // On Unix-like systems, check if stdout is a terminal
            if atty::is(atty::Stream::Stdout) {
                TerminalCapabilities {
                    supports_color: true,
                    supports_cursor_movement: true,
                }
            } else {
                TerminalCapabilities {
                    supports_color: false,
                    supports_cursor_movement: false,
                }
            }
        }
    }
}

lazy_static::lazy_static! {
    static ref TERM_CAPS: TerminalCapabilities = TerminalCapabilities::detect();
}

// Color and formatting helper
struct Formatter;

impl Formatter {
    fn color_reset() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[0m" } else { "" }
    }
    
    fn color_green() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[32m" } else { "" }
    }
    
    fn color_red() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[31m" } else { "" }
    }
    
    fn color_cyan() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[36m" } else { "" }
    }
    
    fn color_magenta() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[35m" } else { "" }
    }
    
    fn color_yellow() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[33m" } else { "" }
    }
    
    fn color_white() -> &'static str {
        if TERM_CAPS.supports_color { "\x1b[37m" } else { "" }
    }
    
    fn clear_line() -> &'static str {
        if TERM_CAPS.supports_cursor_movement { "\r\x1b[K" } else { "\r" }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    const BLKGETSIZE64: u64 = 0x80081272;
    const BLKSSZGET: u64 = 0x1268;

    pub fn get_disk_size(file: &File) -> io::Result<u64> {
        let fd = file.as_raw_fd();
        let mut size: u64 = 0;

        unsafe {
            let result = libc::ioctl(fd, BLKGETSIZE64 as _, &mut size as *mut _ as *mut _);
            if result < 0 {
                return Ok(file.metadata()?.len());
            }
        }

        Ok(size)
    }

    pub fn get_sector_size(file: &File) -> io::Result<u32> {
        let fd = file.as_raw_fd();
        let mut sector_size: u32 = 512;

        unsafe {
            let _ = libc::ioctl(fd, BLKSSZGET as _, &mut sector_size as *mut _ as *mut _);
        }

        Ok(sector_size)
    }

    pub fn list_disks() -> io::Result<Vec<(String, u64)>> {
        let content = std::fs::read_to_string("/proc/partitions")?;
        let mut disks = Vec::new();

        for line in content.lines().skip(2) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && !parts[3].contains("loop") && !parts[3].contains("ram") {
                let device_name = parts[3];
                let blocks: u64 = parts[2].parse().unwrap_or(0);
                let size = blocks * 1024;

                disks.push((format!("/dev/{}", device_name), size));
            }
        }

        Ok(disks)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    const DKIOCGETBLOCKSIZE: u64 = 0x40046404;
    const DKIOCGETBLOCKCOUNT: u64 = 0x40086403;

    pub fn get_disk_size(file: &File) -> io::Result<u64> {
        let fd = file.as_raw_fd();
        let mut block_count: u64 = 0;

        unsafe {
            let result = libc::ioctl(fd, DKIOCGETBLOCKCOUNT as _, &mut block_count as *mut _ as *mut _);
            if result < 0 {
                return Ok(file.metadata()?.len());
            }
        }

        let mut block_size: u64 = 512;
        unsafe {
            let _ = libc::ioctl(fd, DKIOCGETBLOCKSIZE as _, &mut block_size as *mut _ as *mut _);
        }

        Ok(block_count * block_size)
    }

    pub fn get_sector_size(file: &File) -> io::Result<u32> {
        let fd = file.as_raw_fd();
        let mut block_size: u32 = 512;

        unsafe {
            let _ = libc::ioctl(fd, DKIOCGETBLOCKSIZE as _, &mut block_size as *mut _ as *mut _);
        }

        Ok(block_size)
    }

    pub fn list_disks() -> io::Result<Vec<(String, u64)>> {
        let mut disks = Vec::new();

        if let Ok(entries) = std::fs::read_dir("/dev") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();

                if name_str.starts_with("disk") && name_str.len() > 4 {
                    if let Ok(metadata) = entry.metadata() {
                        if metadata.file_type().is_char_device() || metadata.file_type().is_block_device() {
                            if let Ok(file) = File::open(entry.path()) {
                                if let Ok(size) = get_disk_size(&file) {
                                    disks.push((format!("/dev/{}", name_str), size));
                                }
                            }
                        }
                    }
                }
            }
        }

        disks.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(disks)
    }
}

#[cfg(target_os = "freebsd")]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    const DIOCGMEDIASIZE: u64 = 0x40086481;
    const DIOCGSECTORSIZE: u64 = 0x40046480;

    pub fn get_disk_size(file: &File) -> io::Result<u64> {
        let fd = file.as_raw_fd();
        let mut size: u64 = 0;

        unsafe {
            let result = libc::ioctl(fd, DIOCGMEDIASIZE as _, &mut size as *mut _ as *mut _);
            if result < 0 {
                return Ok(file.metadata()?.len());
            }
        }

        Ok(size)
    }

    pub fn get_sector_size(file: &File) -> io::Result<u32> {
        let fd = file.as_raw_fd();
        let mut sector_size: u32 = 512;

        unsafe {
            let _ = libc::ioctl(fd, DIOCGSECTORSIZE as _, &mut sector_size as *mut _ as *mut _);
        }

        Ok(sector_size)
    }

    pub fn list_disks() -> io::Result<Vec<(String, u64)>> {
        let mut disks = Vec::new();

        if let Ok(entries) = std::fs::read_dir("/dev") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();

                if name_str.starts_with("ada") || name_str.starts_with("da") {
                    if let Ok(file) = File::open(entry.path()) {
                        if let Ok(size) = get_disk_size(&file) {
                            disks.push((format!("/dev/{}", name_str), size));
                        }
                    }
                }
            }
        }

        disks.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(disks)
    }
}

#[cfg(target_os = "openbsd")]
mod platform {
    use std::fs::File;
    use std::io;
    use std::os::fd::AsRawFd;

    const DIOCGMEDIASIZE: u64 = 0x40086481;
    const DIOCGSECTORSIZE: u64 = 0x40046480;

    pub fn get_disk_size(file: &File) -> io::Result<u64> {
        let fd = file.as_raw_fd();
        let mut size: u64 = 0;

        unsafe {
            let result = libc::ioctl(fd, DIOCGMEDIASIZE as _, &mut size as *mut _ as *mut _);
            if result < 0 {
                return Ok(file.metadata()?.len());
            }
        }

        Ok(size)
    }

    pub fn get_sector_size(file: &File) -> io::Result<u32> {
        let fd = file.as_raw_fd();
        let mut sector_size: u32 = 512;

        unsafe {
            let _ = libc::ioctl(fd, DIOCGSECTORSIZE as _, &mut sector_size as *mut _ as *mut _);
        }

        Ok(sector_size)
    }

    pub fn list_disks() -> io::Result<Vec<(String, u64)>> {
        let mut disks = Vec::new();

        if let Ok(entries) = std::fs::read_dir("/dev") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();

                if name_str.starts_with("sd") || name_str.starts_with("wd") {
                    if let Ok(file) = File::open(entry.path()) {
                        if let Ok(size) = get_disk_size(&file) {
                            disks.push((format!("/dev/{}", name_str), size));
                        }
                    }
                }
            }
        }

        disks.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(disks)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::fs::File;
    use std::io;
    use std::ptr::null_mut;
    use std::mem::size_of;
    use std::os::windows::io::FromRawHandle;
    
    // Windows API constants
    const GENERIC_READ: u32 = 0x80000000;
    const FILE_SHARE_READ: u32 = 0x00000001;
    const FILE_SHARE_WRITE: u32 = 0x00000002;
    const OPEN_EXISTING: u32 = 0x00000003;
    const DRIVE_FIXED: u32 = 3;
    
    // IOCTL codes
    const IOCTL_DISK_GET_LENGTH_INFO: u32 = 0x0007405C;
    const IOCTL_DISK_GET_DRIVE_GEOMETRY_EX: u32 = 0x000700A0;
    
    #[repr(C)]
    struct GET_LENGTH_INFORMATION {
        Length: i64,
    }
    
    #[repr(C)]
    struct DISK_GEOMETRY {
        Cylinders: i64,
        MediaType: u32,
        TracksPerCylinder: u32,
        SectorsPerTrack: u32,
        BytesPerSector: u32,
    }
    
    #[repr(C)]
    struct DISK_GEOMETRY_EX {
        Geometry: DISK_GEOMETRY,
        DiskSize: i64,
        Data: [u8; 1],
    }
    
    // Direct Windows API declarations
    extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(lpRootPathName: *const u16) -> u32;
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *mut std::ffi::c_void,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: *mut std::ffi::c_void,
        ) -> *mut std::ffi::c_void;
        fn DeviceIoControl(
            hDevice: *mut std::ffi::c_void,
            dwIoControlCode: u32,
            lpInBuffer: *mut std::ffi::c_void,
            nInBufferSize: u32,
            lpOutBuffer: *mut std::ffi::c_void,
            nOutBufferSize: u32,
            lpBytesReturned: *mut u32,
            lpOverlapped: *mut std::ffi::c_void,
        ) -> i32;
    }

    pub fn get_disk_size(file: &File) -> io::Result<u64> {
        use std::os::windows::io::AsRawHandle;
        let handle = file.as_raw_handle();
        
        unsafe {
            let mut size_info: GET_LENGTH_INFORMATION = std::mem::zeroed();
            let mut bytes_returned: u32 = 0;
            
            let result = DeviceIoControl(
                handle as *mut _,
                IOCTL_DISK_GET_LENGTH_INFO,
                null_mut(),
                0,
                &mut size_info as *mut _ as _,
                size_of::<GET_LENGTH_INFORMATION>() as u32,
                &mut bytes_returned,
                null_mut(),
            );
            
            if result != 0 {
                return Ok(size_info.Length as u64);
            }
        }
        
        Ok(file.metadata()?.len())
    }

    pub fn get_sector_size(file: &File) -> io::Result<u32> {
        use std::os::windows::io::AsRawHandle;
        let handle = file.as_raw_handle();
        
        unsafe {
            let mut geometry: DISK_GEOMETRY_EX = std::mem::zeroed();
            let mut bytes_returned: u32 = 0;
            
            let result = DeviceIoControl(
                handle as *mut _,
                IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
                null_mut(),
                0,
                &mut geometry as *mut _ as _,
                size_of::<DISK_GEOMETRY_EX>() as u32,
                &mut bytes_returned,
                null_mut(),
            );
            
            if result != 0 {
                return Ok(geometry.Geometry.BytesPerSector);
            }
        }
        
        Ok(512)
    }

    pub fn list_disks() -> io::Result<Vec<(String, u64)>> {
        let mut disks = Vec::new();
        
        unsafe {
            let drives = GetLogicalDrives();
            for i in 0..26 {
                if drives & (1 << i) != 0 {
                    let drive_letter = (b'A' + i as u8) as char;
                    let drive_path = format!("{}:\\", drive_letter);
                    let drive_path_wide: Vec<u16> = drive_path.encode_utf16().chain(Some(0)).collect();
                    
                    let drive_type = GetDriveTypeW(drive_path_wide.as_ptr());
                    
                    if drive_type == DRIVE_FIXED {
                        let device_path = format!("\\\\.\\{}:", drive_letter);
                        let device_path_wide: Vec<u16> = device_path.encode_utf16().chain(Some(0)).collect();
                        
                        let handle = CreateFileW(
                            device_path_wide.as_ptr(),
                            GENERIC_READ,
                            FILE_SHARE_READ | FILE_SHARE_WRITE,
                            null_mut(),
                            OPEN_EXISTING,
                            0,
                            null_mut(),
                        );
                        
                        if handle as isize != -1isize {
                            let file = File::from_raw_handle(handle);
                            if let Ok(size) = get_disk_size(&file) {
                                disks.push((device_path, size));
                            }
                            std::mem::forget(file);
                        }
                    }
                }
            }
        }
        
        Ok(disks)
    }
}

fn format_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    let mut size_formatted = size as f64 / 1024.0;
    let mut unit_index = 0;

    while size_formatted >= 1024.0 && unit_index < 4 {
        size_formatted /= 1024.0;
        unit_index += 1;
    }

    format!("{:.2} {}", size_formatted, UNITS[unit_index])
}

fn print_progress(
    progress: f32,
    elapsed: f64,
    phase: &str,
    current_pos: u64,
    speed: f64,
    error_count: u32,
    file_size: u64,
    random_pos: Option<u64>,
) -> io::Result<()> {
    let average_speed = current_pos as f64 / (1024.0 * 1024.0 * (elapsed + 0.0001));
    let remaining = if average_speed > 0.0 && progress > 0.0 {
        (file_size - current_pos) as f64 / (1024.0 * 1024.0 * average_speed)
    } else {
        0.0
    };

    print!("{}[ ", Formatter::clear_line());
    
    if progress < 80.0 {
        print!("{}", Formatter::color_green());
    } else {
        print!("{}", Formatter::color_red());
    }
    print!("{:5.2}", progress);
    print!("{}", Formatter::color_cyan());
    
    print!(" % ] {}", Formatter::color_magenta());
    print!("{}", phase);
    print!("{} - Position: {}{}", 
        Formatter::color_cyan(),
        Formatter::color_yellow(),
        format_size(current_pos)
    );

    if let Some(pos) = random_pos {
        print!("{} (Address: {}{})", 
            Formatter::color_cyan(),
            Formatter::color_yellow(),
            format_size(pos)
        );
    }

    print!("{} - Speed: {}{:.2} MB/s", 
        Formatter::color_cyan(),
        Formatter::color_yellow(),
        speed
    );
    print!("{} - Elapsed: {}{:.2} s", 
        Formatter::color_cyan(),
        Formatter::color_yellow(),
        elapsed
    );
    print!("{} - Remaining: {}", 
        Formatter::color_cyan(),
        Formatter::color_yellow()
    );

    if remaining > 3600.0 {
        print!("{:.2} h  ", remaining / 3600.0);
    } else if remaining > 60.0 {
        print!("{:.2} min", remaining / 60.0);
    } else {
        print!("{:.2} s  ", remaining);
    }

    if error_count > 0 {
        print!("{} - Errors: {}", Formatter::color_magenta(), error_count);
    }

    print!("{}", Formatter::color_reset());
    io::stdout().flush()?;
    Ok(())
}

fn run_sequential_test(device: &str, delay_ms: u64) -> io::Result<()> {
    println!("Opening device: {}", device);
    
    let mut file = OpenOptions::new()
        .read(true)
        .open(device)?;

    let file_size = platform::get_disk_size(&file)?;
    let sector_size = platform::get_sector_size(&file)? as usize;
    
    if file_size == 0 {
        println!("WARNING: Device size detected as 0!");
        return Ok(());
    }

    let aligned_buffer_size = BUFFER_SIZE - (BUFFER_SIZE % sector_size);
    
    let mut buffer = vec![0u8; aligned_buffer_size];
    let mut total_read: u64 = 0;
    let mut error_count: u32 = 0;
    let mut error_bytes: u64 = 0;
    let mut position: u64 = 0;
    let mut last_print_time = Instant::now();
    let start_time = Instant::now();

    println!("Device size: {}", format_size(file_size));
    println!("Starting sequential read test...");
    if delay_ms > 0 {
        println!("Delay between reads: {} ms", delay_ms);
    }
    println!();

    while position < file_size && RUNNING.load(Ordering::Relaxed) {
        let read_size = if position + aligned_buffer_size as u64 > file_size {
            (file_size - position) as usize
        } else {
            aligned_buffer_size
        };

        let aligned_position = (position / sector_size as u64) * sector_size as u64;
        
        if let Err(e) = file.seek(SeekFrom::Start(aligned_position)) {
            if RUNNING.load(Ordering::Relaxed) {
                println!("\nSeek error at position {}: {}", aligned_position, e);
            }
            error_count += 1;
            error_bytes += read_size as u64;
            position += sector_size as u64;
            continue;
        }

        let bytes_read = match file.read(&mut buffer[..read_size]) {
            Ok(n) => n,
            Err(e) => {
                if RUNNING.load(Ordering::Relaxed) {
                    println!("\nRead error at position {}: {}", aligned_position, e);
                }
                error_count += 1;
                error_bytes += read_size as u64;
                position += sector_size as u64;
                continue;
            }
        };

        if bytes_read == 0 {
            position += sector_size as u64;
            continue;
        }

        if bytes_read < read_size {
            error_count += 1;
            error_bytes += (read_size - bytes_read) as u64;
        }

        total_read += bytes_read as u64;
        position += bytes_read as u64;
        
        let progress = (position as f32 / file_size as f32) * 100.0;
        let current_time = start_time.elapsed().as_secs_f64();
        let speed = if current_time > 0.0 {
            total_read as f64 / (1024.0 * 1024.0) / current_time
        } else {
            0.0
        };

        if last_print_time.elapsed().as_secs_f64() >= 0.5 {
            print_progress(
                progress,
                current_time,
                "Sequential Read",
                position,
                speed,
                error_count,
                file_size,
                None,
            )?;
            last_print_time = Instant::now();
        }

        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
    }

    let final_time = start_time.elapsed().as_secs_f64();
    print_progress(
        100.0,
        final_time,
        "Sequential Read",
        total_read,
        0.0,
        error_count,
        file_size,
        None,
    )?;
    println!();

    println!("\nSequential read test completed in {:.2} s", final_time);
    println!("Summary:");
    println!(" - Total data read: {}", format_size(total_read));
    println!(" - Read errors: {}", error_count);
    println!(" - Erroneous data: {}", format_size(error_bytes));
    println!();

    Ok(())
}

fn run_random_test(device: &str, delay_ms: u64) -> io::Result<()> {
    println!("Opening device: {}", device);
    
    let mut file = OpenOptions::new()
        .read(true)
        .open(device)?;

    let file_size = platform::get_disk_size(&file)?;
    let sector_size = platform::get_sector_size(&file)? as usize;
    
    if file_size == 0 {
        println!("WARNING: Device size detected as 0!");
        return Ok(());
    }

    let aligned_buffer_size = BUFFER_SIZE - (BUFFER_SIZE % sector_size);
    let max_blocks = file_size / aligned_buffer_size as u64;
    let blocks_to_read = max_blocks;

    println!("Device size: {}", format_size(file_size));
    println!("Starting random read test...");
    if delay_ms > 0 {
        println!("Delay between reads: {} ms", delay_ms);
    }
    println!();

    let mut buffer = vec![0u8; aligned_buffer_size];
    let mut total_read: u64 = 0;
    let mut blocks_read: u64 = 0;
    let mut error_count: u32 = 0;
    let mut error_bytes: u64 = 0;
    let mut last_print_time = Instant::now();
    let start_time = Instant::now();

    let mut rng = rand::thread_rng();

    while RUNNING.load(Ordering::Relaxed) && blocks_read < blocks_to_read {
        let max_pos = file_size.saturating_sub(aligned_buffer_size as u64);
        if max_pos == 0 {
            break;
        }
        
        let random_pos_raw = rng.gen_range(0..max_pos);
        let random_pos = (random_pos_raw / sector_size as u64) * sector_size as u64;
        
        if let Err(e) = file.seek(SeekFrom::Start(random_pos)) {
            if RUNNING.load(Ordering::Relaxed) {
                println!("\nSeek error at position {}: {}", random_pos, e);
            }
            error_count += 1;
            error_bytes += aligned_buffer_size as u64;
            continue;
        }

        let bytes_read = match file.read(&mut buffer) {
            Ok(n) => n,
            Err(e) => {
                if RUNNING.load(Ordering::Relaxed) {
                    println!("\nRead error at position {}: {}", random_pos, e);
                }
                error_count += 1;
                error_bytes += aligned_buffer_size as u64;
                continue;
            }
        };

        if bytes_read == 0 {
            error_count += 1;
            error_bytes += aligned_buffer_size as u64;
        } else if bytes_read < aligned_buffer_size {
            error_count += 1;
            error_bytes += (aligned_buffer_size - bytes_read) as u64;
        }

        total_read += bytes_read as u64;
        blocks_read += 1;

        let progress = (blocks_read as f32 / blocks_to_read as f32) * 100.0;
        let current_time = start_time.elapsed().as_secs_f64();
        let speed = if current_time > 0.0 {
            total_read as f64 / (1024.0 * 1024.0) / current_time
        } else {
            0.0
        };

        if last_print_time.elapsed().as_secs_f64() >= 0.5 {
            print_progress(
                progress,
                current_time,
                "Random Read",
                total_read,
                speed,
                error_count,
                file_size,
                Some(random_pos),
            )?;
            last_print_time = Instant::now();
        }

        if delay_ms > 0 {
            thread::sleep(Duration::from_millis(delay_ms));
        }
    }

    let final_time = start_time.elapsed().as_secs_f64();
    print_progress(
        100.0,
        final_time,
        "Random Read",
        total_read,
        0.0,
        error_count,
        file_size,
        None,
    )?;
    println!();

    println!("\nRandom read test completed in {:.2} s", final_time);
    println!("Summary:");
    println!(" - Total data read: {}", format_size(total_read));
    println!(" - Read errors: {}", error_count);
    println!(" - Erroneous data: {}", format_size(error_bytes));
    println!();

    Ok(())
}

fn print_usage() {
    println!("Disk Testing Tool v2.0 - Cross-platform disk/partition performance testing");
    println!("");
    println!("Usage: disktester [OPTIONS] [DEVICE]");
    println!("");
    println!("Options:");
    println!("  -s, --sequential    Perform sequential read test (default)");
    println!("  -r, --random        Perform random read test");
    println!("  -d, --delay <ms>    Delay between reads in milliseconds (default: 0)");
    println!("  -l, --list          List available disks and partitions");
    println!("  -h, --help          Display this help message");
    println!("");
    println!("If no device is specified, the program will list available devices");
    println!("and prompt for selection.");
    println!("");
    println!("Examples:");
    println!("  disktester /dev/sda           # Sequential test on /dev/sda");
    println!("  disktester -r /dev/sda        # Random test on /dev/sda");
    println!("  disktester -r -d 100 /dev/sda # Random test with 100ms delay");
    println!("  disktester -l                 # List available devices");
    println!("");
    println!("Supported platforms: Linux, Windows, macOS, FreeBSD, OpenBSD");
}

fn main() -> io::Result<()> {
    ctrlc::set_handler(|| {
        println!("\n\nCtrl-C detected - Stopping...");
        RUNNING.store(false, Ordering::Relaxed);
        thread::spawn(|| {
            thread::sleep(Duration::from_millis(500));
            std::process::exit(0);
        });
    }).expect("Error setting Ctrl-C handler");

    let args: Vec<String> = std::env::args().collect();
    
    let mut test_mode = "sequential";
    let mut delay_ms = 0;
    let mut list_only = false;
    let mut device: Option<String> = None;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-s" | "--sequential" => test_mode = "sequential",
            "-r" | "--random" => test_mode = "random",
            "-d" | "--delay" => {
                if i + 1 < args.len() {
                    delay_ms = args[i + 1].parse().unwrap_or(0);
                    i += 1;
                } else {
                    eprintln!("Error: --delay requires a value");
                    print_usage();
                    return Ok(());
                }
            }
            "-l" | "--list" => list_only = true,
            "-h" | "--help" => {
                print_usage();
                return Ok(());
            }
            arg if !arg.starts_with('-') => {
                device = Some(arg.to_string());
            }
            _ => {
                eprintln!("Unknown option: {}", args[i]);
                print_usage();
                return Ok(());
            }
        }
        i += 1;
    }

    println!("{}{}", Formatter::color_white(), "Disk Testing Tool v2.0");
    println!("2025, Philippe TEMESI");
    println!("https://www.tems.be\n{}", Formatter::color_reset());

    if list_only {
        let disks = platform::list_disks()?;
        if disks.is_empty() {
            println!("No disks found.");
        } else {
            println!("Available disks and partitions:");
            println!("-------------------------------");
            for (i, (path, size)) in disks.iter().enumerate() {
                println!("{:3}. {} - {}", i + 1, path, format_size(*size));
            }
        }
        return Ok(());
    }

    let device_path = if let Some(path) = device {
        path
    } else {
        let disks = platform::list_disks()?;
        if disks.is_empty() {
            eprintln!("No disks found.");
            return Ok(());
        }

        println!("Available disks and partitions:");
        println!("-------------------------------");
        for (i, (path, size)) in disks.iter().enumerate() {
            println!("{:3}. {} - {}", i + 1, path, format_size(*size));
        }
        println!("-------------------------------");
        print!("Enter the number of the disk/partition to test: ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        
        let choice: usize = input.trim().parse().unwrap_or(0);
        if choice == 0 || choice > disks.len() {
            eprintln!("Error: Invalid choice.");
            return Ok(());
        }
        
        disks[choice - 1].0.clone()
    };

    println!();

    let result = if test_mode == "sequential" {
        run_sequential_test(&device_path, delay_ms)
    } else {
        run_random_test(&device_path, delay_ms)
    };

    if let Err(e) = result {
        eprintln!("Error during test: {}", e);
    }

    println!("\nProgram finished.");
    Ok(())
}

