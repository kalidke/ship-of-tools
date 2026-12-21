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
  if (flags[0].endsWith('=false') && ['wake', 'selection'].includes(process.argv[2])) continue;
  const folder = join(cache, name);
  const version = fs.readdirSync(folder);
  assert.equal(version.length, 1);
  const root = join(folder, version[0]);
  const {hooks} = json(join(root, json(join(root, '.codex-plugin/plugin.json')).hooks));
  if (flags[0].endsWith('=false')) continue;
  for (const [event, groups] of Object.entries(hooks)) {
    assert.equal(commands[event], undefined, 'duplicate ' + event);
    commands[event] = groups.flatMap(group => group.hooks.map(h => h.commandWindows));
  }
}
assert.deepEqual(Object.keys(commands).sort(), [...Object.keys(scripts), 'SessionStart'].sort());
for (const [event, list] of Object.entries(commands)) {
  assert.equal(list.length, event === 'UserPromptSubmit' ? 3 : event === 'SessionStart' ? 2 : 1);
}
assert.equal(commands.SessionStart[0], commands.UserPromptSubmit[1]);
const early = '01990000-0001-7000-8000-000000000001', late = '01990000-0002-7000-8000-000000000001';
const session = '01990000-0003-7000-8000-000000000001';
function wait(file) {
  const deadline = Date.now() + 30000;
  while (!fs.existsSync(file)) {
    assert.ok(Date.now() < deadline, 'waiting for ' + file);
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
  }
}
function observed(file) {
  fs.writeFileSync(file, '');
  wait(file + '.seen');
}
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
  const argv = ['-NoProfile', '-Command', commands[event][0]];
  if (!probe && event === 'UserPromptSubmit') {
    assert.equal(run(shell, ['-NoProfile', '-Command', commands[event][1]], {input}), '');
    assert.equal(read(process.env.SOT_CODEX_THREAD_FILE), session + '\n');
  }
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
if (process.argv[2] === 'selection') {
  const file = process.env.SOT_SELECTION_FILE;
  assert.equal(file, process.env.SOT_CODEX_THREAD_FILE.replace(/codex-thread$/, 'selection.json'));
  assert.ok(file.includes("one's & %PATH% É/") && !file.includes('\\'), file);
  assert.match(commands.UserPromptSubmit[2], /'sot-selection-hook\.sh'/);
  for (const cmd of Object.values(commands).flat()) assert.ok(!cmd.includes(file));
  const hook = (cmd, input) => run(shell, ['-NoProfile', '-Command', cmd], {input});
  const start = source => {
    const input = JSON.stringify({hook_event_name:'SessionStart', session_id:session, source});
    const output = commands.SessionStart.map(cmd => hook(cmd, input)).join('');
    if (source === 'startup') return assert.equal(output, '');
    const context = JSON.parse(output).hookSpecificOutput.additionalContext;
    assert.match(context, /^BOOTSTRAP-ARM handle=selection identity=ok/);
    assert.doesNotMatch(context, /rosemary|saffron|The user drew/);
  };
  const prompt = word => {
    const input = JSON.stringify({hook_event_name:'UserPromptSubmit', session_id:session,
      turn_id: require('node:crypto').randomUUID(), prompt:'é'.repeat(70000)});
    const expected = word ? read(file) : '';
    const outputs = commands.UserPromptSubmit.map(cmd => hook(cmd, input));
    assert.deepEqual(outputs, ['', '', expected]);
    if (!word) return;
    const {hookEventName, additionalContext: text} = JSON.parse(expected).hookSpecificOutput;
    assert.equal(hookEventName, 'UserPromptSubmit');
    assert.ok(text.includes("one's & %PATH% É"), text);
    if (word === 'drawing') {
      const [, png] = text.match(/The sketch is the image (.+) \(drawing [0-9a-f]{16}\)/);
      assert.equal(fs.realpathSync(png), fs.realpathSync(join('.sot', 'captures', 'ink-' + process.env.SOT_WORKSPACE_ID + '.png')));
      assert.equal(fs.readFileSync(png).subarray(0,8).toString('hex'), '89504e470d0a1a0a');
      assert.doesNotMatch(text, /rosemary/);
    } else {
      assert.equal(text.split('\n')[1], word);
      assert.equal(text.split(word).length, 2);
      assert.doesNotMatch(text, word === 'rosemary' ? /saffron/ : /rosemary/);
    }
  };
  if (!fs.existsSync('unbound')) {
    observed('unbound');
    start('startup');
    prompt('rosemary');
    prompt('rosemary');
    observed('selected');
    prompt('drawing');
    console.log('drawing checked');
  } else {
    observed('reset');
    start('resume');
    prompt('saffron É');
    observed('resumed');
    start('resume');
    prompt('saffron É');
    observed('replaced');
    start('resume');
    prompt(null);
    console.log('withdrawal checked');
  }
} else if (process.argv[2] === 'wake') {
  const file = process.env.SOT_CODEX_THREAD_FILE;
  const pin = read(process.env.SOT_COMM_SELF_FILE);
  const cursor = join(home, 'read/wake.cursor');
  const offset = () => fs.existsSync(cursor) ? read(cursor) : null;
  const before = offset();
  const hook = (cmd, input) => run(shell, ['-NoProfile', '-Command', cmd], {input});
  const bind = commands.SessionStart[0];
  const start = (source, id) => {
    const input = JSON.stringify({hook_event_name:'SessionStart', session_id:id, source});
    assert.equal(hook(bind, input), '');
    assert.equal(read(file), id + '\n');
    const reply = hook(commands.SessionStart[1], input);
    if (source === 'startup') return assert.equal(reply, '');
    const context = JSON.parse(reply).hookSpecificOutput.additionalContext;
    assert.match(context, /^BOOTSTRAP-ARM handle=wake identity=ok WAKE: daemon/);
    assert.match(context, /HANDOFF: read .*handoff-wake\.md/);
    assert.match(context, /OPEN QUESTION .*Which draft/);
    assert.equal(read(process.env.SOT_COMM_SELF_FILE), pin);
  };
  observed('joined');
  start('startup', session);
  for (const input of ['{', '{}', JSON.stringify({hook_event_name:'SessionStart', session_id:early, agent_id:'child'}),
                       JSON.stringify({hook_event_name:'UserPromptSubmit', session_id:early, agent_type:'worker'})]) {
    assert.equal(hook(bind, input), '');
    assert.equal(read(file), session + '\n');
  }
  observed('bound');
  wait('asked-' + session);
  const prompt = JSON.stringify({hook_event_name:'UserPromptSubmit', session_id:early, prompt:'switched'});
  assert.equal(hook(commands.UserPromptSubmit[1], prompt), '');
  wait('asked-' + early);
  start('clear', late);
  wait('asked-' + late);
  start('compact', late);
  const resumed = '01990000-0004-7000-8000-000000000001';
  start('resume', resumed);
  wait('asked-' + resumed);
  assert.equal(offset(), before);
  assert.match(tool('comm-poll.sh'), /wake me/);
  console.log('wake checked');
} else if (process.argv[2] === 'before') {
  for (const event of Object.keys(scripts)) fire(event, early, {}, true);
  // The same installed command must refuse a foreign row even under a real capsule.
  const env = {...process.env, SOT_WORKSPACE_ID:'other', SOT_COMM_SELF_FILE:join(home, 'self/testhost__other.txt')};
  const input = JSON.stringify({hook_event_name:'UserPromptSubmit', prompt:'outside', session_id:session, turn_id:early});
  const warning = JSON.parse(run(shell, ['-NoProfile', '-Command', commands.UserPromptSubmit[0]], {input, env}));
  assert.deepEqual(Object.keys(warning), ['systemMessage']);
  assert.match(warning.systemMessage, /identity/);
  // The binding command is refused too. The status command already warned for this row and conversation.
  assert.equal(run(shell, ['-NoProfile', '-Command', commands.UserPromptSubmit[1]], {input, env}), '');
  assert.ok(!fs.existsSync(join(home, 'state')) || !fs.readdirSync(join(home, 'state')).some(f => f.startsWith('turn-')));
  assert.equal(fire('UserPromptSubmit', early, {prompt: args.at(-1)}), '');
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
  observed('interrupted');
  fire('UserPromptSubmit', early);
  observed('prompted');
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
