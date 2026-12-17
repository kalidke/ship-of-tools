use super::*;

/// The snapshot lists this process under its own parent and file name, and one handle gives its own executable path
/// and command line: what a listing of "which process runs this program over this folder" is built from.
#[test]
fn the_table_reads_this_process_whole() {
    let own = std::process::id();
    let table = snapshot().expect("the Toolhelp snapshot");
    let (_, name) = table.get(&own).expect("the snapshot lists this process");
    let exe = std::env::current_exe().expect("this process's executable");
    assert!(
        exe.file_name().is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name)),
        "the snapshot names {name:?}, the executable is {exe:?}"
    );
    let image = image(own).expect("this process's executable path reads");
    let read = details(own).expect("this process's own handle opens");
    assert!(
        std::fs::canonicalize(&image).ok() == std::fs::canonicalize(&exe).ok(),
        "the path read is {image:?}, the executable is {exe:?}"
    );
    let line = read.command_line.expect("this process's command line reads");
    let arg0 = std::env::args().next().expect("argv[0]");
    assert!(line.contains(arg0.trim_matches('"')), "the command line {line:?} holds argv[0] {arg0:?}");
}
