# The variables of the caller that a test gets, by name: what a program needs to be found, to start and to read text. All
# others are unset, since a failing test shows what it compared: a shell's variables, a command with its environment. A key that a
# person's profile exports would stand in its log. A test that needs one more adds it here only where its value can be shown.
const KEPT = Set([
    "PATH", "TMPDIR", "LANG", "LC_ALL", "LC_CTYPE", "TERM", "USER", "LOGNAME", "SHELL",
    "JULIA_DEPOT_PATH", "JULIA_LOAD_PATH", "JULIA_PROJECT", "JULIA_NUM_THREADS",
    "SOTD_BIN",                                        # the daemon's program that the installed comm commands run, where none is installed
    # Windows, whose names Julia gives in capitals
    "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "COMSPEC", "PATHEXT", "TEMP", "TMP", "OS", "USERNAME", "USERDOMAIN", "COMPUTERNAME",
    "APPDATA", "LOCALAPPDATA", "PROGRAMDATA", "ALLUSERSPROFILE", "PUBLIC", "PROGRAMFILES", "PROGRAMFILES(X86)", "PROGRAMW6432",
    "COMMONPROGRAMFILES", "COMMONPROGRAMFILES(X86)", "COMMONPROGRAMW6432", "PROCESSOR_ARCHITECTURE", "NUMBER_OF_PROCESSORS",
    "PSMODULEPATH", "MSYSTEM"])

# Run `f` with `home` as the home every installer folder, and every child the installer starts, resolves from, on
# every platform: `homedir()` reads HOME on Unix and USERPROFILE on Windows (HOMEDRIVE and HOMEPATH spell it there
# too); the comm home and CODEX_HOME (where the codex CLI the installer may start keeps its state) are under it;
# CLAUDE_CONFIG_DIR is unset; and so is every variable that KEPT does not name, the SOT_ ones among them, so no comm script a
# test runs reaches the session's self file or daemon. `env` pairs apply after that clearing and lose to the home, so a test adds variables
# but never moves its home, and no key is passed twice (withenv restores a repeated key wrongly). Throws before `f`
# if `homedir()` is not `home`, so nothing is installed anywhere else.
function in_home(f, home::AbstractString, env::Pair...)
    drive, path = splitdrive(home)
    vars = Dict{String,Union{Nothing,String}}(k => nothing for k in keys(ENV) if !(k in KEPT))
    merge!(vars, Dict{String,Union{Nothing,String}}(env...))
    merge!(vars, Dict{String,Union{Nothing,String}}("HOME" => home, "USERPROFILE" => home, "HOMEDRIVE" => drive,
        "HOMEPATH" => path, "SOT_COMM_HOME" => joinpath(home, ".sot-comm"), "CODEX_HOME" => joinpath(home, ".codex"),
        "CLAUDE_CONFIG_DIR" => nothing))
    withenv(vars...) do
        homedir() == home || error("in_home: homedir() is $(homedir()), not $home")
        f()
    end
end
