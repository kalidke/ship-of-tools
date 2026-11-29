use super::*;

#[cfg(target_os = "linux")]
#[test]
fn a_temp_folder_in_memory_gives_way_to_var_tmp_and_a_disk_one_stays() {
    let shm = Path::new("/dev/shm");
    if is_volatile(shm) {
        assert_eq!(durable_base(shm.to_path_buf()), Path::new("/var/tmp"));
    }
    let disk = Path::new("/var/tmp");
    assert!(!is_volatile(disk), "the fallback itself is on a memory filesystem");
    assert_eq!(durable_base(disk.to_path_buf()), disk);
    assert!(!is_volatile(&durable_temp_dir()), "the answer is on a memory filesystem");
}
