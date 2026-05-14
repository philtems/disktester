# DiskTester User Manual

**Version 2.0** \| Cross-Platform Disk & Partition Testing Tool

## Table of Contents

1.  Introduction
2.  Getting Started
3.  Understanding the Interface
4.  Test Modes
5.  Command Line Options
6.  Reading Test Results
7.  Best Practices & Recommendations
8.  Troubleshooting

## Introduction

DiskTester is a professional-grade utility that measures the read performance of storage devices and identifies potential hardware issues. Whether you\'re troubleshooting a failing hard drive, benchmarking an SSD, or validating a new storage array, DiskTester provides accurate, real-time insights into your storage health.

**Key Features:**

-   **Cross-platform** --- Works on Windows, Linux, macOS, FreeBSD, and OpenBSD
-   **Non-destructive** --- Read-only operations preserve your data
-   **Real-time monitoring** --- Live progress, speed, and error tracking
-   **Color-coded terminal output** --- Easy-to-read visual feedback
-   **Automatic device detection** --- Lists available drives for easy selection

## Getting Started

### Launching DiskTester

Open your terminal or command prompt and run:

disktester

If you don\'t specify a device, DiskTester will:

1.  Automatically detect all available disks and partitions
2.  Display them in a numbered list
3.  Prompt you to select which device to test

### Selecting a Device

When prompted, enter the number corresponding to the device you want to test:

Available disks and partitions:

\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\--

 1. /dev/sda - 238.47 GB

2. /dev/sdb - 931.51 GB

3. /dev/nvme0n1 - 476.94 GB

\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\-\--

Enter the number of the disk/partition to test: 2

> **⚠️ Important:** DiskTester performs **read-only** operations. Your data is completely safe. No writes are ever performed.

## Understanding the Interface

During a test, DiskTester displays a live-updating progress line with the following information:

\[ 45.23 % \] Sequential Read - Position: 45.23 GB - Speed: 125.67 MB/s - Elapsed: 15.23 s - Remaining: 12.45 s

  --------------- -----------------------------------------------------------------
  *\[XX.XX %\]*   Percentage of the test completed (turns red when exceeding 80%)
  *Phase*         Current test mode (Sequential or Random Read)
  *Position*      Amount of data read so far
  *Address*       *(Random mode only)* Current random read location
  *Speed*         Current read speed in MB/s
  *Elapsed*       Time elapsed since test started
  *Remaining*     Estimated time to completion
  *Errors*        *(if any)* Number of read errors encountered
  --------------- -----------------------------------------------------------------

> **Color Guide:**

-   🟢 **Green percentage** --- Test progressing normally

-   🔴 **Red percentage** --- Test exceeding 80% completion

-   🔵 **Cyan** --- Section labels

-   🟣 **Magenta** --- Phase and error information

-   🟡 **Yellow** --- Numerical values

## Test Modes

### Sequential Read Test (Default)

The sequential test reads data continuously from start to end, simulating workloads like:

-   Copying large files
-   Video streaming
-   Database table scans
-   Backup operations

**What it measures:**

-   Maximum sustained read throughput
-   Overall drive health
-   Surface defects (bad sectors)

**Example:**

disktester /dev/sda

### Random Read Test

The random test reads data from randomly selected locations across the device, simulating workloads like:

-   Operating system paging
-   Database random access
-   File system metadata operations
-   Virtual machine disk I/O

**What it measures:**

-   Access time latency
-   IOPS (I/O Operations Per Second) capability
-   Controller and cache performance
-   Performance degradation on fragmented or heavily used drives

**Example:**

disktester -r /dev/sda

> **💡 Recommendation:** Run both sequential and random tests for a complete performance profile. Sequential tests reveal raw throughput; random tests reveal responsiveness.

## Command Line Options

### Basic Syntax

disktester \[OPTIONS\] \[DEVICE\]

### Available Options

  ------------- ------------------- -------------------------------------------------
  *-s*          *\--sequential*     Perform sequential read test (default behavior)
  *-r*          *\--random*         Perform random read test
  *-d \<ms\>*   *\--delay \<ms\>*   Add delay between reads (milliseconds)
  *-l*          *\--list*           List available devices without testing
  *-h*          *\--help*           Display help information
  ------------- ------------------- -------------------------------------------------

### Device Paths by Platform

  ------------- -----------------------------------------
  **Linux**     */dev/sda*, */dev/nvme0n1*, */dev/sdb1*
  **macOS**     */dev/disk0*, */dev/disk1s1*
  **Windows**   *\\\\.\\C:*, *\\\\.\\D:*
  **FreeBSD**   */dev/ada0*, */dev/da0*
  **OpenBSD**   */dev/sd0*, */dev/wd0*
  ------------- -----------------------------------------

### Practical Examples

#### List all available devices

disktester -l

#### Quick sequential test on a specific device

disktester /dev/nvme0n1

#### Random test with 100ms pause between reads

disktester -r -d 100 /dev/sda

#### Random test with 50ms delay on Windows

disktester -r -d 50 \\\\.\\C:

#### Full diagnostic (sequential + random) on macOS

disktester /dev/disk0

disktester -r /dev/disk0

## Reading Test Results

### Successful Test Completion

When a test completes successfully, you\'ll see a summary like:

Sequential read test completed in 45.23 s

Summary:

 - Total data read: 238.47 GB

 - Read errors: 0

 - Erroneous data: 0.00 KB

### Understanding Error Reports

If errors occur, they indicate potential hardware problems:

Summary:

 - Total data read: 120.15 GB

 - Read errors: 5

 - Erroneous data: 512.00 KB

  ---------------------------------------- ------------------------------------------------------ ---------------------------------------------------------------------------
  **Read errors during sequential test**   Bad sectors, surface damage                            Run *chkdsk* (Windows) or *fsck* (Linux/macOS). Consider replacing drive.
  **Read errors during random test**       Controller issues, failing cache, interface problems   Check cable connections, update drivers, test on another system
  **High but consistent error count**      Physical damage across the platter                     **Immediately back up data** and replace the drive
  **Zero errors but low speed**            Normal for HDDs; may indicate fragmentation on SSDs    Defragment HDDs (not SSDs!), check for background processes
  ---------------------------------------- ------------------------------------------------------ ---------------------------------------------------------------------------

### Performance Expectations

  ------------------- ---------------- -------------
  **NVMe SSD**        2000-7000 MB/s   50-300 MB/s
  **SATA SSD**        400-550 MB/s     20-40 MB/s
  **7200 RPM HDD**    120-200 MB/s     0.5-2 MB/s
  **5400 RPM HDD**    80-120 MB/s      0.3-1 MB/s
  **USB 3.0 Flash**   50-150 MB/s      5-20 MB/s
  **USB 2.0 Flash**   20-35 MB/s       2-10 MB/s
  ------------------- ---------------- -------------

> **Note:** Random read performance varies significantly based on queue depth, block size, and drive cache. DiskTester uses 10 MB blocks for all tests.

## Best Practices & Recommendations

### ⚡ For Performance Testing

1.  **Close other applications** --- Background processes interfere with accurate measurements
2.  **Run multiple passes** --- Single-pass results can be misleading due to caching
3.  **Warm up the drive** --- First test may show lower speeds; run twice for consistent results
4.  **Monitor system temperature** --- High temperatures cause thermal throttling on SSDs
5.  **Test when drive is idle** --- Avoid simultaneous read/write operations

### 🩺 For Diagnostic Testing

1.  **Always run both test modes** --- Some failures only appear under random access
2.  **Test the full device, not just partitions** --- Bad sectors can exist in unpartitioned space
3.  **Use delay on older drives** --- *-d 10* to *-d 50* prevents overheating during long tests
4.  **Document error locations** --- Note the positions where errors occur; repeated errors at same location confirm bad sectors
5.  **Test after physical shocks** --- Dropped drives should be tested immediately

### 💾 For Data Safety

1.  **DiskTester is read-only** --- But always maintain backups before testing potentially failing drives
2.  **Don\'t interrupt tests on failing drives** --- Abrupt stops may cause further issues; let tests complete
3.  **Listen for unusual sounds** --- Clicking, grinding, or buzzing during sequential tests indicates mechanical failure

### 🔧 For Specific Use Cases

  ------------------------- ----------------------------------------------------
  **New drive benchmark**   *disktester -s /dev/sda && disktester -r /dev/sda*
  **Quick health check**    *disktester -d 0 /dev/sda*
  **Thorough diagnostic**   *disktester -d 100 -r /dev/sda*
  **Nightly monitoring**    *disktester -s -d 0 /dev/sda \> test.log*
  **Compare partitions**    Test each partition individually
  ------------------------- ----------------------------------------------------

## Troubleshooting

### Common Issues and Solutions

#### \"Permission denied\" when opening device

**Linux/macOS/BSD:**

sudo disktester /dev/sda

**Windows:** Run Command Prompt or PowerShell as Administrator

#### \"No disks found\" message

-   **Linux:** Ensure you have read access to */proc/partitions*
-   **Windows:** Run as Administrator; some devices require elevated privileges
-   **macOS:** System Integrity Protection may restrict raw disk access
-   **All platforms:** Some virtual drives or removable media may not be detected

#### Unexpectedly slow speeds

1.  **Check for USB 2.0 connection** --- Use USB 3.0 ports/cables
2.  **Verify SATA/PCIe link speed** --- *smartctl -x /dev/sda* (Linux)
3.  **Disable antivirus real-time scanning** during tests
4.  **Test with ***-d 0***** --- Removing delays maximizes speed
5.  **Check for drive encryption** --- Encrypted drives (BitLocker, LUKS, FileVault) show reduced speeds

#### Test stops prematurely with errors

Read error at position 125.00 GB: Input/output error

**This indicates a bad sector.** The test will continue past it. Take action:

1.  Immediately back up any accessible data
2.  Note the error position --- multiple errors indicate progressive failure
3.  Replace the drive if errors persist after reformatting

#### Terminal output is garbled or lacks colors

DiskTester automatically detects terminal capabilities. If colors don\'t appear:

-   **Windows:** Enable VT sequences in terminal settings
-   **Linux/macOS:** Ensure *\$TERM* is set appropriately (xterm-256color)
-   **Any platform:** Output to a file (*\> log.txt*) removes control characters automatically

#### Ctrl+C doesn\'t stop the test immediately

DiskTester respects clean shutdown:

1.  Press *Ctrl+C* once --- test stops after current read operation
2.  Wait up to 5 seconds for clean exit
3.  Force quit if necessary (not recommended)

## Additional Notes

### Buffer Size

DiskTester uses a **10 MB** internal buffer. This size is optimal for most modern drives, balancing between throughput and system memory usage. The buffer automatically aligns with the device\'s sector size for maximum efficiency.

### Delay Feature

The *-d* (delay) option adds a pause between read operations. This is useful for:

-   **Heat management** --- Preventing overheating during extended tests
-   **Background testing** --- Reducing system impact while testing
-   **Error replication** --- Slowing down to reproduce intermittent failures

### Performance Statistics

DiskTester calculates:

-   **Instantaneous speed** --- Based on data read since last update (0.5s intervals)
-   **Average speed** --- Based on total read since test start
-   **Remaining time** --- Using average speed, updated continuously

## Support & Resources

-   **Author:** Philippe TEMESI
-   **Repository:** https://www.tems.be

## 

## Version History

**Version 2.0** (Current)

-   Cross-platform support (Windows, Linux, macOS, FreeBSD, OpenBSD)
-   Real-time color-coded progress display
-   Sequential and random read tests
-   Device auto-detection with interactive selection
-   Ctrl-C graceful shutdown
-   Terminal capability detection

*DiskTester --- Because your data deserves reliable storage*
