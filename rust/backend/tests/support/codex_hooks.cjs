// Scratch Codex producer. Feed each installed command through pipes, never PowerShell's text pipeline.
// A recorder ahead of each real script in this row's bin counts dispatches and work-state verbs.
const fs = require('node:fs'), {join} = require('node:path'), assert = require('node:assert/strict');
const {CODEX_HOME, CODEX_POWERSHELL_PATH: shell, SOT_COMM_HOME: home, SOT_GIT_BASH: bash} = process.env;
const read = file => fs.readFileSync(file, 'utf8');
const json = file => JSON.parse(read(file));
// The prompt runs before registration, in a separate invocation from the assertions after the join.
const optional = file => fs.existsSync(file) ? read(file) : '(absent)';
process.on('uncaughtExceptionMonitor', () => {
  const state = join(home, 'state');
  const registry = join(home, 'registry.json');
  const marks = fs.existsSync(state) ? fs.readdirSync(state).filter(f => f.startsWith('turn-')) : [];
  console.error('Hook commands and results:', optional('hook-runs'));
  console.error('Script calls:', optional('calls'), 'status verbs:', optional('writes'));
  console.error('Status script:', optional('status-trace'));
  console.error('Turn marks:', marks.map(f => [f, optional(join(state, f))]));
  console.error('Scratch registry:', registry, optional(registry));
});
const cache = join(CODEX_HOME, 'plugins/cache/sot-local');
const args = read('received').split('\n').slice(2);
const scripts = {
  UserPromptSubmit: 'comm-status-working.sh', PermissionRequest: 'codex-status-blocked.sh',
  PostToolUse: 'comm-status-heartbeat.sh', Stop: 'comm-status-idle.sh', Interrupt: 'codex-status-interrupted.sh'
};
const commands = {};
assert.match(shell, /[\\/]WindowsPowerShell[\\/]v1\.0[\\/]powershell\.exe$/i);
for (const name of ['sot-comm', 'sot-row']) {
  const flags = args.filter(s => s.startsWith('plugins.' + name + '@sot-local.enabled='));
  assert.equal(flags.length, 1);
  const folder = join(cache, name);
  const version = fs.readdirSync(folder);
  assert.equal(version.length, 1);
  const root = join(folder, version[0]);
  const {hooks} = json(join(root, json(join(root, '.codex-plugin/plugin.json')).hooks));
  if (flags[0].endsWith('=false')) continue;
  for (const [event, groups] of Object.entries(hooks)) {
    for (const command of groups.flatMap(group => group.hooks)) {
      assert.equal(commands[event], undefined, 'duplicate ' + event);
      commands[event] = command.commandWindows;
    }
  }
}
assert.deepEqual(Object.keys(commands).sort(), Object.keys(scripts).sort());
const early = '01990000-0001-7000-8000-000000000001', late = '01990000-0002-7000-8000-000000000001';
const session = 'café 王';
function run(exe, argv, opts = {}, expected = 0) {
  const result = require('node:child_process').spawnSync(exe, argv, {timeout: 20000, encoding: 'utf8', ...opts});
  fs.appendFileSync('hook-runs', JSON.stringify({exe, argv, status:result.status, stdout:result.stdout, stderr:result.stderr}) + '\n');
  if (result.error) throw result.error;
  assert.equal(result.status, expected, JSON.stringify(result));
  return result.stdout;
}
function fire(event, turn_id, extra = {}, probe = false) {
  const input = JSON.stringify({hook_event_name: event, session_id: session, turn_id,
    prompt: 'café $(exit 7) & 王', tool_name: 'Bash', last_assistant_message: 'réponse', ...extra});
  const argv = ['-NoProfile', '-Command', commands[event]];
  fs.writeFileSync('calls', '');
  fs.writeFileSync('writes', '');
  const env = {...process.env, BYTE_PROBE: probe ? 'yes' : ''};
  if (probe) {
    assert.equal(run(shell, argv, {input, env: {...env, SOT_WORKSPACE_ID: ''}}), '');
    assert.equal(read('calls'), '');
  }
  fs.appendFileSync('shells', shell + '\n');
  const output = run(shell, argv, {input, env}, probe ? 23 : 0);
  assert.equal(read('calls'), scripts[event] + '\n');
  assert.equal(read('input'), input);
  if (probe) assert.equal(output, 'café 王\n');
  return output;
}
const facts = () => json(join(home, 'registry.json')).agents.hooks;
const writes = verb => assert.equal(read('writes'), verb ? verb + '\n' : '');
const tool = (...args) => run(bash, ['--noprofile', '--norc', home + '/bin/comm-windows.sh', ...args]);
if (process.argv[2] === 'before') {
  for (const event of Object.keys(scripts)) fire(event, early, {}, true);
  fire('UserPromptSubmit', early, {prompt: args.at(-1)});
  writes('prompt');
  const state = join(home, 'state');
  assert.ok(fs.existsSync(state) && fs.readdirSync(state).some(f =>
    f.startsWith('turn-') && read(join(state, f)).trimEnd().endsWith(' codex:' + JSON.stringify([session, early]))),
    'the prompt did not save its owner before the join');
} else {
  assert.equal(read('writes'), 'prompt\njoin\n', 'the join did not invoke the status script');
  assert.equal(facts().floor, 'machine');
  assert.deepEqual(facts().codex_turn, [session, early]);
  fire('Interrupt', early);
  writes('interrupt');
  assert.equal(facts().state, 'idle');
  fire('UserPromptSubmit', early);
  writes('prompt');
  assert.equal(facts().floor, 'user');
  fire('UserPromptSubmit', late);
  writes('prompt');
  fire('PermissionRequest', late);
  writes('dialog');
  assert.equal(facts().state, 'blocked');
  assert.equal(facts().summary, 'codex permission request: Bash');
  const blocked = facts();
  fire('Interrupt', late, {agent_id: 'child'});
  writes('');
  assert.deepEqual(facts(), blocked);
  fire('PostToolUse', early);
  assert.deepEqual(facts(), blocked);
  assert.equal(fire('Stop', early), '');
  writes('');
  assert.deepEqual(facts(), blocked);
  fire('PostToolUse', late);
  writes('resumed');
  assert.equal(facts().state, 'working');
  const letter = {ts: new Date().toISOString(), from: 'peer', to: 'hooks', repo: 'repo', msg: 'café'};
  fs.appendFileSync(join(home, 'inbox/hooks.jsonl'), JSON.stringify(letter) + '\n');
  const hold = JSON.parse(fire('Stop', late));
  writes('');
  assert.equal(hold.decision, 'block');
  assert.match(hold.reason, /comm-poll/);
  assert.ok(facts().stop_at);
  assert.equal(facts().floor, 'user');
  assert.deepEqual(facts().codex_turn, [session, late]);
  assert.match(tool('comm-poll.sh'), /café/);
  const cursor = join(home, 'read/hooks.cursor');
  const polled = read(cursor);
  assert.equal(fire('Stop', late, {stop_hook_active: true}), '');
  writes('stop');
  assert.equal(read(cursor), polled);
  assert.equal(facts().state, 'done');
  assert.ok(!facts().floor && !facts().codex_turn && !facts().stop_at);
  fire('UserPromptSubmit', late, {prompt: '[sot-comm] you have mail: run comm-poll.sh'});
  writes('prompt');
  assert.equal(facts().floor, 'machine');
  tool('comm-status.sh', 'waiting', 'build');
  fire('PermissionRequest', late);
  fire('Interrupt', late);
  writes('interrupt');
  assert.equal(facts().state, 'waiting');
  assert.ok(!facts().dialog && !facts().codex_turn && !facts().floor);
  console.log('checks finished');
}
