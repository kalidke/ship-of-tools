// Run the commands from the installed text. Only the daemon answers are simulated.
// The real comm handle alphabet excludes spaces and accented letters. Exercise both
// as opaque caller data in the hello and label, without registering an invalid row.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const read = file => fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n');
const write = (file, data) => fs.writeFileSync(file, data, {mode:0o700});
const native = file => path.resolve(file).replaceAll('\\', '/');
const handle = 'session É';
const text = '/one & two "quoted" $(no command) ` café';
const row = process.env.SOT_WORKSPACE_ID;
const result = process.argv[3] === 'result';
const address = 'https://example.invalid/view?first=1&second=%24';
const skills = path.join(process.env.CODEX_HOME, 'plugins/cache/sot-local/sot-row/0.1.0/skills');
const skill = name => read(path.join(skills, name, 'SKILL.md'));
const blocks = (name, lang) => [...skill(name).matchAll(/^ *```(\w+)\n([\s\S]*?)^ *```/gm)]
  .filter(m => m[1] === lang).map(m => m[2]);

if (process.argv[2] === 'prepare') {
  execFileSync('git', ['init', '-q']);
  execFileSync('git', ['remote', 'add', 'origin', 'https://example.invalid/sample']);
  write('answers', '#!/usr/bin/bash\nexec node answers.cjs "$@"\n');
  write('line É', text);
  write('name', handle);
  write('sets', JSON.stringify({sets:[{value:text}]}));
  write('figure É.txt', 'figure');
  write('run É.jl', 'println("fresh Julia")\n');
  write('fresh.sh', 'exec julia --project="$PROJECT" "$FILE"\n');
  write('title', 'First entry');
  write('site', 'Test É');
  // The verb snippets share variables in a single shell. The result checks below
  // require the journal row and experiment to survive update-assets.
  const log = blocks('project-log', 'bash').join('\n')
    .replace("'<directory of the loaded project-log SKILL.md>'", '"$SKILL_DIR"')
    .replace('"<the value given after --name>"', '"$(cat site)"')
    .replace('"<campaign>"', '"demo"').replace('"<page-slug>"', '"one-test"')
    .replace('"<title>"', '"$(cat title)"');
  write('record.sh', 'set -eo pipefail\nexport PATH="/usr/bin:$PATH"\n' + log);
  const names = result ? ['show-result'] : ['decision-page','julia-repl','project-log','sitrep','sot-shared','sot-status'];
  const calls = names
    .flatMap(name => blocks(name, 'powershell')).join('\n').split('\n').filter(Boolean);
  assert.equal(calls.length, result ? 10 : 23);
  if (result) {
    write('page É.html', '<p>test</p>');
    write('address', address);
    // An HTML page goes to the preview through the wrapper as any file does.
    calls.push(calls[0].replace('$file', '$relativePage'));
  }
  for (const line of calls) assert.ok(line.startsWith('& $env:SOT_GIT_BASH '), line);
  if (!result) {
    // A question line's Page: holds no space, so this one page lies in a project folder of its own.
    const folder = native(fs.mkdtempSync(path.join(os.tmpdir(), 'sot-page-')));
    const line = `SITREP-QUESTION: Go on? Options: (a) yes; (b) no. Recommend (a). Page: ${folder}/page.html`;
    fs.cpSync(path.join(skills, 'decision-page/fonts'), path.join(folder, 'fonts'), { recursive: true });
    write(path.join(folder, 'page.html'), read(path.join(skills, 'decision-page/template.html'))
      .replace(/^SITREP-QUESTION: .*/m, () => line).replace(/^<p id="irreversible".*\n/m, '')
      .replace('data-handle="REPLACE"', 'data-handle="session"')
      .replace('data-recommended>REPLACE', 'data-recommended>yes').replace('data-answer="b">REPLACE', 'data-answer="b">no')
      .replace(/REPLACE|^PUBLIC-HISTORY$/gm, 'words'));
    write('page folder', folder);
    const at = calls.findIndex(call => call.includes('$check $page'));
    calls[at] = '$row = $env:SOT_WORKSPACE_ROOT; $env:SOT_WORKSPACE_ROOT = $pageFolder; ' + calls[at] + '; $env:SOT_WORKSPACE_ROOT = $row';
  }
  write('calls.ps1', '\ufeff' + String.raw`
$env:SOTD_BIN = (Join-Path $PWD 'answers').Replace('\','/')
$env:NAME = 'session É'
$env:SKILL_DIR = (Join-Path $env:CODEX_HOME 'plugins/cache/sot-local/sot-row/0.1.0/skills/project-log').Replace('\','/')
$env:PROJECT = $PWD.Path
$file = $env:FILE = Join-Path $PWD 'run É.jl'
$projectName = $origin = Join-Path $PWD 'name'
$code = Join-Path $PWD 'line É'
$sets = Join-Path $PWD 'sets'
$figure = 'figure É.txt'
$fresh = Join-Path $PWD 'fresh.sh'
$script = Join-Path $PWD 'record.sh'
$check = (Join-Path $env:CODEX_HOME 'plugins/cache/sot-local/sot-row/0.1.0/skills/decision-page/check.sh').Replace('\','/')
$pageFolder = if (Test-Path 'page folder') { Get-Content -Raw 'page folder' }
$page = "$pageFolder/page.html"
` + (result ? String.raw`
$file = $figure
$relativePage = 'page É.html'
$page = Join-Path $PWD $relativePage
$frontend = 'chosen'
$caption = $notice = $code
$address = Join-Path $PWD 'address'
` : '') + calls.map((line,i) => line + '\nif ($LASTEXITCODE) { throw "skill command ' + i + ' failed ($LASTEXITCODE)" }').join('\n'));
} else {
  const frames = read('requests').trim().split('\n').map(s => JSON.parse(s));
  const payloads = op => frames.filter(f => f.op === op).map(f => f.payload);
  assert.ok(payloads('hello').length > 0);
  for (const hello of payloads('hello')) assert.equal(hello.name, handle);
  if (result) {
    const commands = payloads('fe.command.send');
    assert.deepEqual(commands.map(c => c.cmd),
      ['preview','preview','preview','preview','docs','docs','open_url','reveal','notify','preview']);
    for (const i of [0,1,2,7]) assert.equal(commands[i].args.path, 'figure É.txt');
    // `docs` alone is the preview's, which the stand-in window says it has drawn; --browser and --fe are the browser's
    for (const i of [3,9]) assert.equal(commands[i].args.path, 'page É.html');
    assert.equal(commands[1].args.caption, text);
    assert.equal(commands[2].args.workspace, row);
    for (const i of [4,5]) assert.equal(commands[i].args.path, native('page É.html'));
    assert.equal(commands[5].target, 'fe@chosen');
    assert.equal(commands[6].args.url, address);
    assert.equal(commands[8].args.text, text);
    assert.ok(payloads('fe.shown.read').length >= 1);
    console.log('verified result commands');
    return;
  }
  const runs = payloads('repl.execute');
  assert.equal(runs.length, 3);
  for (const run of runs) assert.equal(run.workspace_id, row);
  assert.deepEqual(runs[0].input, {kind:'eval', code:text});
  for (const run of runs.slice(1)) assert.deepEqual(run.input, {kind:'run_file', path:native('run É.jl')});
  assert.equal(runs[2].origin, handle);
  assert.equal(payloads('repl.run_file')[0].path, native('run É.jl'));
  assert.equal(payloads('repl.run_file')[0].fresh, true);
  assert.deepEqual(payloads('repl.interrupt'), [{workspace_id:row}, {workspace_id:row, force:true}]);
  assert.equal(payloads('workspace.list').length, 5);
  const [preview] = payloads('fe.command.send');
  assert.equal(preview.cmd, 'preview');
  assert.equal(preview.args.path, 'figure É.txt');
  const reads = payloads('shared.row_read');
  assert.deepEqual(reads[0], {by:{row}});
  assert.equal(reads[1].here.folder.toLowerCase(), native('.').toLowerCase());
  assert.equal(reads[2].project, handle);
  assert.deepEqual(payloads('shared.row_change'), [{by:{row}, sets:[{value:text}]}]);
  assert.deepEqual(read('status-calls').trim().split('\n'), ['status', 'status --json', 'topology status']);
  const site = read('project-log/assets/site.js');
  assert.ok(site.includes('const SITE_NAME = "Test É";') && site.includes('experiments/demo/one-test.html'));
  assert.match(read('project-log/experiments/demo/one-test.html'), /<h1>One Test<\/h1>/);
  const entry = read('project-log/journal/index.html').match(/href="([^"]+-first-entry.html)"/);
  assert.match(read('project-log/journal/' + entry[1]), /<h1>First entry<\/h1>/);
  console.log('verified skill commands');
}
