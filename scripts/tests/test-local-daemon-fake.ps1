# test-local-daemon-fake.ps1 -- compiles the fake sotd.exe and defines Clear-FakeEnv, New-FakePrefix, Stop-FakeOn. Dot-sourced inside the outer try.

    # ---- 7-8: a fake daemon (C#, compiled once) that can bind late and exit by itself ----
    # Add-Type -OutputAssembly is Windows PowerShell 5.1 only, which is what
    # this file runs under (CI step `shell: powershell`). C# 5 syntax only.
    Write-Host "`n=== 7-8 setup. compile the fake daemon ===" -ForegroundColor Cyan
    if ($null -eq $envSaved) { $envSaved = @{} }
    foreach ($k in @('LOCALAPPDATA', 'FAKE_SOTD_EXIT_ARM_FILE', 'FAKE_SOTD_BIND_DELAY_MS', 'FAKE_SOTD_ACCEPT_DELAY_MS', 'FAKE_SOTD_LEASE_OUTCOME', 'FAKE_SOTD_HELLO_REFUSAL', 'FAKE_SOTD_LOG', 'FAKE_SOTD_BRIDGE_EARLY_EXIT', 'FAKE_SOTD_STDIN_LOG', 'FAKE_SOTD_HOLD_DIR', 'FAKE_SOTD_SAME', 'FAKE_SOTD_LOG_PATH', 'FAKE_SOTD_REPLS', 'FAKE_SOTD_REPLS_EXIT')) {
        if (-not $envSaved.ContainsKey($k)) { $envSaved[$k] = [Environment]::GetEnvironmentVariable($k) }
    }
    $fakeLocalAppData = Join-Path $root 'fakelocal'
    New-Item -ItemType Directory -Force -Path (Join-Path $fakeLocalAppData 'sot') | Out-Null
    $env:LOCALAPPDATA = $fakeLocalAppData
    $fakeSrc = @'
using System;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading;

public static class FakeSotd
{
    static string logPath;
    static object logLock = new object();
    static string outcome = "granted";
    static string helloRefusal = "";
    static string holdDir = "";

    static void Log(string s)
    {
        if (string.IsNullOrEmpty(logPath)) { return; }
        lock (logLock) { File.AppendAllText(logPath, s + "\n"); }
    }

    static int EnvInt(string name, int dflt)
    {
        string v = Environment.GetEnvironmentVariable(name);
        int n;
        if (!string.IsNullOrEmpty(v) && int.TryParse(v, out n)) { return n; }
        return dflt;
    }

    // FAKE_SOTD_HOLD_DIR: a daemon slow to answer. Its reply to a hello or a lease waits until the test creates the
    // file named for that op in this folder (hello, fe.lease), and nothing after the request is read until then (11g).
    static void Hold(string op)
    {
        while (holdDir.Length > 0 && !File.Exists(Path.Combine(holdDir, op))) { Thread.Sleep(20); }
    }

    static void Serve(object o)
    {
        NamedPipeServerStream srv = (NamedPipeServerStream)o;
        bool sent = false;
        try
        {
            StreamReader r = new StreamReader(srv, new UTF8Encoding(false));
            string line;
            while ((line = r.ReadLine()) != null)
            {
                sent = true;
                Log(line);
                if (line.Contains("\"op\":\"hello\""))
                {
                    // The daemon's admission (ADR 0049): a hello is answered accepted, or refused with FAKE_SOTD_HELLO_REFUSAL as its code.
                    Hold("hello");
                    string reply = helloRefusal.Length == 0
                        ? "{\"session_id\":\"s\",\"revision\":0,\"snapshot_pending\":false}"
                        : "{\"error\":\"refused\",\"code\":\"" + helloRefusal + "\"}";
                    byte[] h = new UTF8Encoding(false).GetBytes("{\"v\":4,\"id\":0,\"kind\":\"res\",\"op\":\"hello\",\"payload\":" + reply + "}\n");
                    srv.Write(h, 0, h.Length);
                    srv.Flush();
                }
                if (line.Contains("\"op\":\"fe.lease\""))
                {
                    Hold("fe.lease");
                    byte[] b = new UTF8Encoding(false).GetBytes(
                        "{\"v\":4,\"id\":1,\"kind\":\"res\",\"op\":\"fe.lease\",\"payload\":{\"outcome\":\"" + outcome + "\"}}\n");
                    srv.Write(b, 0, b.Length);
                    srv.Flush();
                }
            }
        }
        catch (Exception) { }
        if (sent) { Log("eof"); }
        try { srv.Dispose(); } catch (Exception) { }
    }

    public static int Main(string[] a)
    {
        if (a.Length == 1 && a[0] == "log-path")
        {
            // FAKE_SOTD_LOG_PATH: what `sotd log-path` prints, the daemon's log of record the launcher names (7e).
            Console.WriteLine(Environment.GetEnvironmentVariable("FAKE_SOTD_LOG_PATH"));
            return 0;
        }
        if (a.Length == 3 && a[0] == "same-version")
        {
            // FAKE_SOTD_SAME: the exit of `sotd same-version` (0 this version, 3 another, 4 another under a window's lease; 3 and 4 print it; section 7d).
            int same = EnvInt("FAKE_SOTD_SAME", 0);
            if (same == 3 || same == 4) { Console.WriteLine("0.0.0-older"); }
            return same;
        }
        if (a.Length == 4 && a[0] == "update" && a[1] == "repls")
        {
            // FAKE_SOTD_REPLS: the lines `sotd update repls` prints, `;` between them; FAKE_SOTD_REPLS_EXIT its exit (section 7d).
            string repls = Environment.GetEnvironmentVariable("FAKE_SOTD_REPLS");
            if (!string.IsNullOrEmpty(repls)) { foreach (string line in repls.Split(';')) { Console.WriteLine(line); } }
            return EnvInt("FAKE_SOTD_REPLS_EXIT", 0);
        }
        string stdinLog = Environment.GetEnvironmentVariable("FAKE_SOTD_STDIN_LOG");
        if (a.Length == 3 && a[0] == "stdio-bridge" && a[1] == "--endpoint" && !string.IsNullOrEmpty(stdinLog))
        {
            // Records, in hex, every byte its input carries until the input ends, connects nowhere and exits 0 (7c).
            MemoryStream got = new MemoryStream();
            using (Stream input = Console.OpenStandardInput()) { input.CopyTo(got); }
            File.WriteAllText(stdinLog, BitConverter.ToString(got.ToArray()));
            return 0;
        }
        string earlyExitGo = Environment.GetEnvironmentVariable("FAKE_SOTD_BRIDGE_EARLY_EXIT");
        if (a.Length == 3 && a[0] == "stdio-bridge" && a[1] == "--endpoint" && !string.IsNullOrEmpty(earlyExitGo))
        {
            // Read nothing until the test holds its own handle on this process and says so by writing the file this
            // knob names, so a byte already in the input cannot end this process first. A file not there within 10 s
            // by the clock is the fixture's own failure: exit 3 with its own line, without reading the input. Then
            // stay alive until the test closes input. No hello or lease byte may arrive in this mode.
            System.Diagnostics.Stopwatch waited = System.Diagnostics.Stopwatch.StartNew();
            while (!File.Exists(earlyExitGo))
            {
                if (waited.ElapsedMilliseconds >= 10000)
                {
                    Console.Error.WriteLine("fake sotd: the test never wrote its go file " + earlyExitGo);
                    Console.Error.Flush();
                    return 3;
                }
                Thread.Sleep(20);
            }
            using (Stream input = Console.OpenStandardInput())
            {
                if (input.ReadByte() != -1) { return 2; }
            }
            Console.Error.WriteLine("sotd stdio-bridge: pipe:x: not connecting: test refusal");
            Console.Error.Flush();
            return 1;
        }
        if (a.Length == 3 && a[0] == "stdio-bridge" && a[1] == "--endpoint" && a[2].StartsWith("pipe:"))
        {
            string pipe = a[2].Substring(5);
            pipe = pipe.Substring(pipe.LastIndexOf('\\') + 1);
            using (NamedPipeClientStream client = new NamedPipeClientStream(".", pipe, PipeDirection.InOut))
            {
                try { client.Connect(500); } catch (Exception) { return 1; }
                Thread output = new Thread(delegate () {
                    try { client.CopyTo(Console.OpenStandardOutput()); } catch (Exception) { }
                });
                output.IsBackground = true;
                output.Start();
                Console.OpenStandardInput().CopyTo(client);
                client.Flush();
                return 0;
            }
        }
        string name = null;
        for (int i = 0; i + 1 < a.Length; i++)
        {
            if (a[i] == "--socket") { name = a[i + 1]; }
        }
        if (name == null) { return 2; }
        const string prefix = "\\\\.\\pipe\\";
        if (name.StartsWith(prefix)) { name = name.Substring(prefix.Length); }
        logPath = Environment.GetEnvironmentVariable("FAKE_SOTD_LOG");
        string oc = Environment.GetEnvironmentVariable("FAKE_SOTD_LEASE_OUTCOME");
        if (!string.IsNullOrEmpty(oc)) { outcome = oc; }
        string hr = Environment.GetEnvironmentVariable("FAKE_SOTD_HELLO_REFUSAL");
        if (!string.IsNullOrEmpty(hr)) { helloRefusal = hr; }
        string hd = Environment.GetEnvironmentVariable("FAKE_SOTD_HOLD_DIR");
        if (!string.IsNullOrEmpty(hd)) { holdDir = hd; }
        int bindDelay = EnvInt("FAKE_SOTD_BIND_DELAY_MS", 0);
        // FAKE_SOTD_ACCEPT_DELAY_MS: a pause between making each pipe instance and waiting on it (section 8d), so a client
        // that connects and closes at once, as Wait-Pipe's probe does, is gone before the wait begins.
        int acceptDelay = EnvInt("FAKE_SOTD_ACCEPT_DELAY_MS", 0);
        // FAKE_SOTD_EXIT_ARM_FILE: once the test writes this file, when it starts measuring, the fake exits the number
        // of milliseconds the file holds later (sections 8a and 8b). The timer starts at the test's origin, not at this
        // process's start, so setup never shortens the wait the test measures.
        string armFile = Environment.GetEnvironmentVariable("FAKE_SOTD_EXIT_ARM_FILE");
        if (!string.IsNullOrEmpty(armFile))
        {
            Thread t = new Thread(delegate () {
                int ms = -1;
                while (ms < 0)
                {
                    try { ms = int.Parse(File.ReadAllText(armFile).Trim()); } catch (Exception) { Thread.Sleep(20); }
                }
                Thread.Sleep(ms);
                Environment.Exit(0);
            });
            t.IsBackground = true;
            t.Start();
        }
        if (bindDelay > 0) { Thread.Sleep(bindDelay); }
        while (true)
        {
            // 64 KB each way: with the default zero-size buffers a write completes only when the other end reads, so a
            // client that writes its hello and its request before it reads (the sot-comm pipe transport) deadlocks
            // against this fake, which answers the hello before it reads the request. It models a daemon's answers,
            // not its pipe: the real daemon's pipe is pinned against the real daemon in test-local-daemon.ps1 section
            // 5c.
            NamedPipeServerStream srv = new NamedPipeServerStream(
                name, PipeDirection.InOut, NamedPipeServerStream.MaxAllowedServerInstances, PipeTransmissionMode.Byte,
                PipeOptions.None, 65536, 65536);
            if (acceptDelay > 0) { Thread.Sleep(acceptDelay); }
            try { srv.WaitForConnection(); }
            catch (IOException e)
            {
                // The client came and went before the wait (ERROR_NO_DATA, 232): this instance is spent, and the fake goes
                // on to the next one. Uncaught, it ended the fake and left the next client no pipe to connect to. Any
                // other failure still ends the fake.
                if ((System.Runtime.InteropServices.Marshal.GetHRForException(e) & 0xFFFF) != 232) { throw; }
                srv.Dispose();
                continue;
            }
            Thread w = new Thread(Serve);
            w.IsBackground = true;
            w.Start(srv);
        }
    }
}
'@
    $fakeBinDir = Join-Path $root 'fakebin'
    New-Item -ItemType Directory -Force -Path $fakeBinDir | Out-Null
    $fakeExe = Join-Path $fakeBinDir 'sotd.exe'
    $compiled = $false
    try {
        Add-Type -TypeDefinition $fakeSrc -OutputAssembly $fakeExe -OutputType ConsoleApplication
        $compiled = Test-Path -LiteralPath $fakeExe
    } catch { $compileErr = $_.Exception.Message }
    Check 'the fake daemon compiles' $compiled "Add-Type failed: $compileErr"

    function Clear-FakeEnv {
        foreach ($k in @('FAKE_SOTD_EXIT_ARM_FILE', 'FAKE_SOTD_BIND_DELAY_MS', 'FAKE_SOTD_ACCEPT_DELAY_MS', 'FAKE_SOTD_LEASE_OUTCOME', 'FAKE_SOTD_HELLO_REFUSAL', 'FAKE_SOTD_LOG', 'FAKE_SOTD_BRIDGE_EARLY_EXIT', 'FAKE_SOTD_STDIN_LOG', 'FAKE_SOTD_HOLD_DIR', 'FAKE_SOTD_SAME', 'FAKE_SOTD_LOG_PATH', 'FAKE_SOTD_REPLS', 'FAKE_SOTD_REPLS_EXIT')) {
            Remove-Item "Env:\$k" -ErrorAction SilentlyContinue
        }
    }
    function New-FakePrefix([string]$Name) {
        $p = Join-Path $root $Name
        New-Fixture -Prefix $p -WithCapsule -SotdSource $fakeExe
        return $p
    }
    function Stop-FakeOn([string]$Pipe) {
        Get-DaemonProcs (Get-PipePath $Pipe) | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    }
