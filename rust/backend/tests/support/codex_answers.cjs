// Only the daemon is a stand-in. Keep both frames, including the caller's handle, for the test.
const fs = require('node:fs');
const args = process.argv.slice(2);
if (args.join(' ') === 'comm context') {
  console.log('NAME=session'); // whose decision page the check reads
} else if (args.join(' ') === 'work-state question') {
  const page = fs.readFileSync('page folder', 'utf8') + '/page.html'; // the line codex_skills.cjs wrote on that page
  console.log(JSON.stringify({question:'Go on?', irreversible:'', options:[{key:'a', text:'yes'}, {key:'b', text:'no'}], recommend:'a', page}));
} else if (args[0] !== 'stdio-bridge') {
  fs.appendFileSync('status-calls', args.join(' ') + '\n');
  if (!['status', 'status --json', 'topology status'].includes(args.join(' '))) process.exit(2);
  console.log('{"hosts":[]}');
} else {
  // Like the daemon, split only on LF. A native jq may leave CR as JSON whitespace.
  let input = '';
  process.stdin.setEncoding('utf8').on('data', bytes => {
    input += bytes;
    while (input.includes('\n')) {
      const end = input.indexOf('\n');
      reply(JSON.parse(input.slice(0, end)));
      input = input.slice(end + 1);
    }
  });
  function reply(frame) {
    fs.appendFileSync('requests', JSON.stringify(frame) + '\n');
    const {op, id} = frame;
    if (op === 'hello') return;
    const payload = {
      'workspace.list': {workspaces:[{workspace_id:process.env.SOT_WORKSPACE_ID, slug:'test', label:'Test', project_root:process.cwd(), canonical_root:fs.realpathSync.native(process.cwd()), repl_state:'ready'}]},
      'repl.execute': {outcome:'ok', stdout:'collected'},
      'repl.run_file': {accepted:true},
      'repl.interrupt': {interrupted:true},
      'fe.command.send': {ok:true, delivered_to:1},
      'fe.shown.read': {window:'test', why:'active', report_s:1, draws_web_pages:true,
        row:{workspace_id:process.env.SOT_WORKSPACE_ID, slug:'test', covered:false, preview:{kind:'file',
          node_id:'files:page É.html', pinned:false, view:{kind:'text'}, web_page:{drawn:true}}}},
      'shared.row_read': {workspace:'joined'},
      'shared.row_change': {applied:1, sets:1, change_id:'accepted', conflicts:[]},
      'version.query': {daemon:{app_version:'test-build', protocol:4, host:'local', uptime_s:10}}
    }[op];
    if (!payload) throw Error(op);
    fs.writeSync(1, JSON.stringify({v:1, kind:'res', id, op, payload}) + '\n');
    process.exit(0);
  }
}
