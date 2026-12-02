use super::*;

#[test]
fn a_temp_folder_in_memory_gives_way_to_var_tmp_and_a_disk_one_stays() {
    let shm = Path::new("/dev/shm");
    if is_volatile(shm) {
        assert_eq!(durable_base(shm.to_path_buf()), Path::new("/var/tmp"));
    }
    let disk = Path::new("/var/tmp");
    assert!(!is_volatile(disk), "the fallback itself is on a memory filesystem");
    assert_eq!(durable_base(disk.to_path_buf()), disk);
    // A folder that is not the fallback: an answer of `/var/tmp` for every input fails here.
    let other = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !is_volatile(other) {
        assert_eq!(durable_base(other.to_path_buf()), other, "a temp folder on a disk gave way");
    }
    assert!(!is_volatile(&durable_temp_dir()), "the answer is on a memory filesystem");
}
