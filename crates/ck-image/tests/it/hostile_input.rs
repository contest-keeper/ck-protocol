//! Hostile input: a disk image that is not what it claims (random bytes, a GPT with wild numbers,
//! a damaged FAT volume) is an error, never a panic or a huge allocation. The number of cases
//! follows `PROPTEST_CASES`.

use std::fs::{self, File};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};

use ck_image::{
    Error, Guid, SECTOR_SIZE, has_config_partition, read_config_file, read_file, read_partitions,
    write_config_file, write_file,
};
use fatfs::{FatType, FormatVolumeOptions};
use fscommon::StreamSlice;
use proptest::prelude::*;

/// A disk whose sector 1 carries the GPT signature and a correct header checksum around random
/// fields, so the reader gets past the first checks.
fn gpt_header_with_random_fields(fields: &[u8]) -> Vec<u8> {
    let mut disk = vec![0_u8; 512 * 40];
    let header = &mut disk[512..1024];
    header[..8].copy_from_slice(b"EFI PART");
    header[12..16].copy_from_slice(&92_u32.to_le_bytes());
    header[20..20 + fields.len()].copy_from_slice(fields);
    let crc = crc32fast::hash(&header[..92]);
    header[16..20].copy_from_slice(&crc.to_le_bytes());
    disk
}

proptest! {
    #[test]
    fn random_bytes_are_not_a_partition_table(bytes in prop::collection::vec(any::<u8>(), 0..4096)) {
        let _ = read_partitions(&mut Cursor::new(bytes));
    }

    #[test]
    fn a_gpt_with_wild_header_numbers_is_refused_without_panic(
        fields in prop::collection::vec(any::<u8>(), 72),
        entries in prop::collection::vec(any::<u8>(), 0..2048),
    ) {
        let mut disk = gpt_header_with_random_fields(&fields);
        let start = 1024;
        let end = (start + entries.len()).min(disk.len());
        disk[start..end].copy_from_slice(&entries[..end - start]);
        let _ = read_partitions(&mut Cursor::new(disk));
    }

    #[test]
    fn a_file_of_random_bytes_is_no_image(
        bytes in prop::collection::vec(any::<u8>(), 0..8192),
        name in any::<String>(),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hostile.img");
        fs::write(&path, &bytes).unwrap();
        let _ = has_config_partition(&path);
        let _ = read_config_file(&path, &name);
        let _ = read_file(&path, &name);
    }
}

/// Forges a 4 GiB file size and a self-looping cluster chain on an existing FAT directory entry
/// inside the partition spanning `[part_start, part_end)`.
fn forge_4gib_loop_entry(file: &mut File, part_start: u64, part_end: u64, short_name: &[u8; 11]) {
    let part_len = usize::try_from(part_end - part_start).expect("partition fits in usize");
    let mut part = vec![0_u8; part_len];
    file.seek(SeekFrom::Start(part_start)).expect("seek part");
    file.read_exact(&mut part).expect("read part");

    let reserved_sectors = u64::from(u16::from_le_bytes([part[14], part[15]]));
    let num_fats = u64::from(part[16]);
    let fat16_sectors = u64::from(u16::from_le_bytes([part[22], part[23]]));
    let (is_fat32, fat_sectors) = if fat16_sectors != 0 {
        (false, fat16_sectors)
    } else {
        (
            true,
            u64::from(u32::from_le_bytes([part[36], part[37], part[38], part[39]])),
        )
    };

    let entry_offset = part
        .windows(11)
        .position(|w| w == short_name)
        .expect("find short directory entry");
    let cluster_hi = u32::from(u16::from_le_bytes([
        part[entry_offset + 20],
        part[entry_offset + 21],
    ]));
    let cluster_lo = u32::from(u16::from_le_bytes([
        part[entry_offset + 26],
        part[entry_offset + 27],
    ]));
    let first_cluster = (cluster_hi << 16) | cluster_lo;
    assert!(first_cluster >= 2, "expected allocated data cluster");

    // Claim the file is 4 GiB - 1 bytes long.
    part[entry_offset + 28..entry_offset + 32].copy_from_slice(&u32::MAX.to_le_bytes());

    // Point the file's first cluster back to itself in every FAT copy so reads hit the cap.
    for fat_idx in 0..num_fats {
        let fat_base = (reserved_sectors + fat_idx * fat_sectors) * SECTOR_SIZE;
        if is_fat32 {
            let at = usize::try_from(fat_base + u64::from(first_cluster) * 4).expect("fat offset");
            part[at..at + 4].copy_from_slice(&first_cluster.to_le_bytes());
        } else {
            let at = usize::try_from(fat_base + u64::from(first_cluster) * 2).expect("fat offset");
            let c16 = u16::try_from(first_cluster).expect("cluster fits in FAT16");
            part[at..at + 2].copy_from_slice(&c16.to_le_bytes());
        }
    }

    file.seek(SeekFrom::Start(part_start)).expect("seek part");
    file.write_all(&part).expect("write forged part");
    file.flush().expect("flush");
}

#[test]
fn crafted_4gib_fat_entries_are_capped_and_return_error() {
    const MIB: u64 = 1024 * 1024;
    const SECTORS_PER_MIB: u64 = MIB / SECTOR_SIZE;
    const EFI_FIRST: u64 = 2048;
    const EFI_LAST: u64 = EFI_FIRST + 34 * SECTORS_PER_MIB - 1;
    const CONFIG_FIRST: u64 = EFI_LAST + 1;
    const CONFIG_LAST: u64 = CONFIG_FIRST + 8 * SECTORS_PER_MIB - 1;
    const IMAGE_SIZE: u64 = (CONFIG_LAST + 34) * SECTOR_SIZE;

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("crafted-4gib.img");
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .expect("create image");
    file.set_len(IMAGE_SIZE).expect("size image");

    let mut table = vec![0_u8; 128 * 128];
    for (index, (guid, first, last, name)) in [
        (Guid::EFI_SYSTEM, EFI_FIRST, EFI_LAST, "EFI"),
        (Guid::BASIC_DATA, CONFIG_FIRST, CONFIG_LAST, "CKCONFIG"),
    ]
    .into_iter()
    .enumerate()
    {
        let entry = &mut table[index * 128..(index + 1) * 128];
        entry[..16].copy_from_slice(&guid.to_disk_bytes());
        entry[16..32].copy_from_slice(&[u8::try_from(index + 1).expect("small"); 16]);
        entry[32..40].copy_from_slice(&first.to_le_bytes());
        entry[40..48].copy_from_slice(&last.to_le_bytes());
        for (i, unit) in name.encode_utf16().enumerate() {
            entry[56 + i * 2..58 + i * 2].copy_from_slice(&unit.to_le_bytes());
        }
    }
    let mut header = [0_u8; 92];
    header[..8].copy_from_slice(b"EFI PART");
    header[8..12].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    header[12..16].copy_from_slice(&92_u32.to_le_bytes());
    header[24..32].copy_from_slice(&1_u64.to_le_bytes());
    header[72..80].copy_from_slice(&2_u64.to_le_bytes());
    header[80..84].copy_from_slice(&128_u32.to_le_bytes());
    header[84..88].copy_from_slice(&128_u32.to_le_bytes());
    header[88..92].copy_from_slice(&crc32fast::hash(&table).to_le_bytes());
    let crc = crc32fast::hash(&header);
    header[16..20].copy_from_slice(&crc.to_le_bytes());
    file.seek(SeekFrom::Start(SECTOR_SIZE)).expect("seek");
    file.write_all(&header).expect("header");
    file.seek(SeekFrom::Start(2 * SECTOR_SIZE)).expect("seek");
    file.write_all(&table).expect("entries");

    for (first, last, label, fat) in [
        (EFI_FIRST, EFI_LAST, *b"EFI        ", FatType::Fat32),
        (CONFIG_FIRST, CONFIG_LAST, *b"CKCONFIG   ", FatType::Fat16),
    ] {
        let slice = StreamSlice::new(
            file.try_clone().expect("clone"),
            first * SECTOR_SIZE,
            (last + 1) * SECTOR_SIZE,
        )
        .expect("slice");
        let options = FormatVolumeOptions::new().fat_type(fat).volume_label(label);
        fatfs::format_volume(slice, options).expect("format");
    }

    write_file(&path, "big.bin", b"seed").expect("write efi file");
    write_config_file(&path, "big.jso", b"seed").expect("write config file");

    forge_4gib_loop_entry(
        &mut file,
        EFI_FIRST * SECTOR_SIZE,
        (EFI_LAST + 1) * SECTOR_SIZE,
        b"BIG     BIN",
    );
    forge_4gib_loop_entry(
        &mut file,
        CONFIG_FIRST * SECTOR_SIZE,
        (CONFIG_LAST + 1) * SECTOR_SIZE,
        b"BIG     JSO",
    );

    let efi_err = read_file(&path, "big.bin").expect_err("oversized EFI read must fail");
    assert!(
        matches!(efi_err, Error::FileTooLarge { ref path, .. } if path == "big.bin"),
        "unexpected EFI error: {efi_err:?}"
    );

    let cfg_err =
        read_config_file(&path, "big.jso").expect_err("oversized CKCONFIG read must fail");
    assert!(
        matches!(cfg_err, Error::FileTooLarge { ref path, .. } if path == "big.jso"),
        "unexpected CKCONFIG error: {cfg_err:?}"
    );
}
