// A made-up lab for the worked cases of the view: the Larkspur lab, a workspace of ten nodes a microscopy lab could have,
// six people with different rights, and goals and tasks in every project in states that vary. Every name in it is
// invented. A case, or a file of cases, with "world": "lab" is asked in it.
// It holds data and one function, and nothing of a page: it runs in a page (window.MadeUpLab) and under node alike.
//   MadeUpLab.make(now)   now in seconds: { workspace, people, records, settable, map }; dates are days from now
//   MadeUpLab.first       the person a case asks as when it names none
//
// The nodes, and how they are linked (the node a link starts at, its kind, the node it ends at; a link record holds them as
// node, type and to):
//   Membrane clusters (project, main)     with its subprojects Labeling efficiency, Cluster statistics, Cluster sizes paper
//   Live tracking (project, main)         with its subproject Pair detector
//   Dye survey (project, main)
//   Kestrel microscope (instrument, main), Larkfit (package, main), Bead images 2026 (data set, part of nothing)
//   Labeling efficiency, Live tracking and Dye survey depend on the Kestrel microscope; Pair detector and Cluster
//   statistics depend on Larkfit; Dye survey depends on the bead images; the microscope is calibrated by them and Larkfit
//   is tested on them; Cluster statistics feeds the paper; Labeling efficiency and Cluster statistics depend on each
//   other (the cycle); an ended link (Live tracking depended on Dye survey) is not shown.
// The people: Director manages the workspace and every project; Fellow (postdoc) manages Membrane clusters and its parts
// and sees most of the rest, but not Pair detector; Scholar (student) works on Live tracking, Pair detector and Larkfit;
// Trainee (student) on Dye survey, Labeling efficiency and the bead images; Engineer (staff) keeps the microscope and the
// bead images; Visitor, a collaborator at another university, holds Pair detector alone and no right on the workspace.
(function (root) {
'use strict';
const PEOPLE = {
  director: { member: 'm-director', name: 'Director', right: 'leads the lab' },
  fellow: { member: 'm-fellow', name: 'Fellow', right: 'postdoc' },
  scholar: { member: 'm-scholar', name: 'Scholar', right: 'student' },
  trainee: { member: 'm-trainee', name: 'Trainee', right: 'student' },
  engineer: { member: 'm-engineer', name: 'Engineer', right: 'staff, keeps the microscope' },
  visitor: { member: 'm-visitor', name: 'Visitor', right: 'collaborator, one project' },
};
const SETTABLE = { node: ['type', 'name', 'state'], pointer: ['node', 'type', 'address', 'path', 'role', 'state'], right: ['node', 'holder', 'level'], member: ['name'],
  goal: ['node', 'title', 'met_when', 'order', 'state'], task: ['node', 'title', 'done_when', 'goal', 'state', 'assignee', 'by_person', 'result', 'date'], note: ['node', 'on', 'text'],
  link: ['node', 'to', 'type', 'state'] };
const WS = 'ws-larkspur';
// each node: its name, type, and each person's right on it
const NODES = {
  membrane: ['Membrane clusters', 'project', { director: 'manage', fellow: 'manage', trainee: 'see' }],
  labeling: ['Labeling efficiency', 'project', { director: 'manage', fellow: 'manage', trainee: 'change', engineer: 'see' }],
  clusters: ['Cluster statistics', 'project', { director: 'manage', fellow: 'manage' }],
  paper: ['Cluster sizes paper', 'paper', { director: 'manage', fellow: 'manage', trainee: 'see' }],
  tracking: ['Live tracking', 'project', { director: 'manage', scholar: 'change', fellow: 'see', engineer: 'see' }],
  pairs: ['Pair detector', 'project', { director: 'manage', scholar: 'change', visitor: 'change' }],
  dyes: ['Dye survey', 'project', { director: 'manage', trainee: 'change', fellow: 'see', engineer: 'see' }],
  kestrel: ['Kestrel microscope', 'instrument', { director: 'manage', engineer: 'manage', fellow: 'change', scholar: 'see', trainee: 'see' }],
  larkfit: ['Larkfit', 'package', { director: 'manage', scholar: 'change', fellow: 'change', engineer: 'change' }],
  beads: ['Bead images, 2026', 'data set', { director: 'manage', engineer: 'manage', trainee: 'change', fellow: 'see', scholar: 'see' }],
};
const WS_RIGHTS = { director: 'manage', fellow: 'change', engineer: 'change', scholar: 'see', trainee: 'see' };
// [id, node, type, to, state]
const LINKS = [
  ['l-membrane', 'membrane', 'part_of', WS], ['l-tracking', 'tracking', 'part_of', WS], ['l-dyes', 'dyes', 'part_of', WS],
  ['l-kestrel', 'kestrel', 'part_of', WS], ['l-larkfit', 'larkfit', 'part_of', WS],
  ['l-labeling', 'labeling', 'part_of', 'membrane'], ['l-clusters', 'clusters', 'part_of', 'membrane'], ['l-paper', 'paper', 'part_of', 'membrane'],
  ['l-pairs', 'pairs', 'part_of', 'tracking'],
  ['l-labeling-kestrel', 'labeling', 'depends_on', 'kestrel'], ['l-tracking-kestrel', 'tracking', 'depends_on', 'kestrel'], ['l-dyes-kestrel', 'dyes', 'depends_on', 'kestrel'],
  ['l-pairs-larkfit', 'pairs', 'depends_on', 'larkfit'], ['l-clusters-larkfit', 'clusters', 'depends_on', 'larkfit'],
  ['l-labeling-clusters', 'labeling', 'depends_on', 'clusters'], ['l-clusters-labeling', 'clusters', 'depends_on', 'labeling'],
  ['l-clusters-paper', 'clusters', 'feeds', 'paper'], ['l-kestrel-beads', 'kestrel', 'calibrated_by', 'beads'], ['l-larkfit-beads', 'larkfit', 'tested_on', 'beads'],
  ['l-dyes-beads', 'dyes', 'depends_on', 'beads'], ['l-tracking-dyes', 'tracking', 'depends_on', 'dyes', 'ended'],
];
function make(now) {
  const DAY = 86400, day = (d) => new Date((now + d * DAY) * 1000).toISOString().slice(0, 10), P = (w) => PEOPLE[w].member;
  const r = (kind, id, fields, extra = {}) => ({ kind, id, fields, ...extra });
  const right = (node, who, level) => r('right', `r-${node}-${who}`, { node, holder: P(who), level });
  const by = (who, extra = {}) => ({ made: { for: P(who) }, ...extra });
  const doneAgo = (who, d) => by(who, { changed: { at: now - d * DAY } });
  const goal = (id, node, order, title, met_when, state = 'open') => r('goal', id, { node, title, met_when, order, state });
  const task = (id, node, title, fields, extra) => r('task', id, { node, title, state: 'open', ...fields }, extra);
  const note = (id, node, on, text, who, d) => r('note', id, { node, on, text }, { made: { for: P(who), at: now - d * DAY } });
  const records = [r('node', WS, { type: 'workspace', name: 'Larkspur lab' }), ...Object.entries(WS_RIGHTS).map(([w, l]) => right(WS, w, l))];
  for (const w of Object.keys(PEOPLE)) records.push(r('node', 'own-' + w, { type: 'person', name: PEOPLE[w].name, member: P(w) }), right('own-' + w, w, 'manage'));
  for (const [id, [name, type, rights]] of Object.entries(NODES)) records.push(r('node', id, { type, name }), ...Object.entries(rights).map(([w, l]) => right(id, w, l)));
  for (const [id, node, type, to, state] of LINKS) records.push(r('link', id, { node, to, type, ...(state ? { state } : {}) }, by('director')));
  records.push(
    // private lists
    task('tp-director', 'own-director', 'Read the two draft chapters', { assignee: P('director') }, by('director')),
    task('tp-fellow', 'own-fellow', 'Renew the cell culture training', { assignee: P('fellow'), date: day(10) }, by('fellow')),
    task('tp-scholar', 'own-scholar', 'Book the GPU computer for Friday', { assignee: P('scholar') }, by('scholar')),
    task('tp-trainee', 'own-trainee', 'Read the blinking review', { assignee: P('trainee') }, by('trainee')),
    // Membrane clusters
    r('pointer', 'pt-membrane', { node: 'membrane', type: 'folder', address: '/lab/shared/membrane', role: 'data' }),
    goal('g-m1', 'membrane', 1, 'Know how large receptor clusters are in resting cells', 'cluster sizes with 95% intervals from 30 cells'),
    goal('g-m2', 'membrane', 2, 'Submit the cluster-size paper', 'submitted to a journal'),
    task('t-m1', 'membrane', 'Image 30 resting cells', { assignee: P('fellow'), goal: 'g-m1', date: day(5), done_when: '30 cells imaged on the Kestrel microscope' }, by('fellow')),
    task('t-m2', 'membrane', 'Agree on the cell line', { state: 'done', assignee: P('fellow'), goal: 'g-m1' }, doneAgo('fellow', 6)),
    task('t-m3', 'membrane', 'Choose the journal', { assignee: P('director'), goal: 'g-m2' }, by('director')),
    note('n-m1', 'membrane', 't-m2', 'Thank you, this settles it.', 'director', 5),
    // Labeling efficiency
    r('pointer', 'pt-labeling', { node: 'labeling', type: 'folder', address: '/lab/shared/labeling', role: 'data' }),
    goal('g-l1', 'labeling', 1, 'Choose the probes', 'two probes ordered', 'met'),
    goal('g-l2', 'labeling', 2, "Know each probe's labeling efficiency", 'within 5% for both probes, on known dimers'),
    task('t-l1', 'labeling', 'Order the second probe', { state: 'done', assignee: P('trainee'), goal: 'g-l1' }, doneAgo('trainee', 20)),
    task('t-l2', 'labeling', 'Make the dimer control sample', { state: 'ready', assignee: P('trainee'), goal: 'g-l2', result: '/lab/shared/labeling/dimer-control' }, by('fellow')),
    task('t-l3', 'labeling', 'Fit the efficiency on the control', { goal: 'g-l2', done_when: 'the efficiency and its interval for each probe' }, by('fellow')),
    task('t-l4', 'labeling', 'Count blinks per probe', { assignee: P('fellow'), goal: 'g-l2', date: day(-3) }, by('fellow')),
    note('n-l1', 'labeling', 'g-l2', 'The control slides are in the cold room, second shelf.', 'trainee', 2),
    // Cluster statistics
    goal('g-c1', 'clusters', 1, 'Count molecules per cluster without bias', 'simulated clusters of known size recovered within 10%'),
    task('t-c1', 'clusters', 'Simulate clusters of known size', { state: 'done', assignee: P('fellow'), goal: 'g-c1', result: '/lab/shared/membrane/simulated-clusters' }, doneAgo('fellow', 4)),
    task('t-c2', 'clusters', 'Compare the two counting methods', { goal: 'g-c1' }, by('fellow')),
    task('t-c3', 'clusters', 'Correct the counts for labeling efficiency', { assignee: P('fellow'), goal: 'g-c1' }, by('director')),
    // Cluster sizes paper
    goal('g-p1', 'paper', 1, 'A draft every author has read', 'comments back from every author'),
    task('t-p1', 'paper', 'Draft the figures', { assignee: P('fellow'), goal: 'g-p1' }, by('fellow')),
    task('t-p2', 'paper', 'Write the methods', { goal: 'g-p1', by_person: true }, by('director')),
    // Live tracking
    r('pointer', 'pt-tracking', { node: 'tracking', type: 'repository', address: 'github.com/example-lab/live-tracking', role: 'development' }),
    goal('g-t1', 'tracking', 1, 'Follow single receptors for 10 s', 'half of the tracks last 10 s at 100 frames per second'),
    goal('g-t2', 'tracking', 2, 'Track in two colors', 'both colors tracked in one cell'),
    task('t-t1', 'tracking', 'Measure the frame rate limit', { state: 'done', assignee: P('scholar'), goal: 'g-t1', result: '/lab/shared/tracking/frame-rate.pdf' }, doneAgo('scholar', 3)),
    task('t-t2', 'tracking', "Tune the tracker's gap closing", { assignee: P('scholar'), goal: 'g-t1', date: day(7) }, by('scholar')),
    task('t-t3', 'tracking', 'Set up the second camera', { goal: 'g-t2' }, by('director')),
    note('n-t1', 'tracking', 't-t1', 'Thanks, these numbers are clear.', 'director', 2),
    // Pair detector
    goal('g-d1', 'pairs', 1, 'Detect receptor pairs as they form', '90% of simulated pairs found within 50 ms'),
    task('t-d1', 'pairs', 'Train on simulated pairs', { state: 'ready', assignee: P('visitor'), goal: 'g-d1', result: 'https://example.org/pair-run-12' }, by('visitor')),
    task('t-d2', 'pairs', 'Label 200 real pair events', { assignee: P('scholar'), goal: 'g-d1', by_person: true }, by('director')),
    task('t-d3', 'pairs', "Write the detector's interface", { state: 'done', assignee: P('visitor') }, doneAgo('visitor', 9)),
    // Dye survey
    goal('g-y1', 'dyes', 1, 'Find a dye that blinks 10 times per molecule', '10 or more blinks per molecule on beads, of 3 dyes tested'),
    task('t-y1', 'dyes', 'Image three dyes on beads', { assignee: P('trainee'), goal: 'g-y1', date: day(2) }, by('trainee')),
    task('t-y2', 'dyes', 'Write the buffer recipe down', { state: 'done', assignee: P('trainee') }, doneAgo('trainee', 1)),
    task('t-y3', 'dyes', 'Ask for a sample of the red dye', { goal: 'g-y1' }, by('director')),
    // Kestrel microscope
    goal('g-k1', 'kestrel', 1, 'Keep the drift under 5 nm per hour', 'drift measured weekly under 5 nm per hour', 'met'),
    goal('g-k2', 'kestrel', 2, 'Add a second camera', 'both cameras registered to within 10 nm'),
    task('t-k1', 'kestrel', 'Weekly drift check', { state: 'done', assignee: P('engineer'), goal: 'g-k1' }, doneAgo('engineer', 2)),
    task('t-k2', 'kestrel', 'Align the second camera', { assignee: P('engineer'), goal: 'g-k2', date: day(-1) }, by('engineer')),
    task('t-k3', 'kestrel', 'Order the camera mount', { state: 'ready', assignee: P('engineer'), goal: 'g-k2', result: '/lab/orders/camera-mount.pdf' }, by('engineer')),
    // Larkfit
    r('pointer', 'pt-larkfit', { node: 'larkfit', type: 'repository', address: 'github.com/example-lab/Larkfit', role: 'development' }),
    goal('g-s1', 'larkfit', 1, 'Fit 1 million spots a minute', "1 million spots in under 60 s on the lab's GPU computer"),
    task('t-s1', 'larkfit', 'Profile the fit on a large file', { assignee: P('scholar'), goal: 'g-s1' }, by('scholar')),
    task('t-s2', 'larkfit', 'Add a test on bead images', { state: 'done', assignee: P('fellow'), goal: 'g-s1' }, doneAgo('fellow', 8)),
    // Bead images, 2026: no goals
    r('pointer', 'pt-beads', { node: 'beads', type: 'folder', address: '/lab/shared/beads-2026', role: 'data' }),
    task('t-b1', 'beads', 'Write down how the beads were imaged', { assignee: P('engineer') }, by('engineer')),
  );
  return { workspace: WS, people: PEOPLE, records, settable: SETTABLE, map: { word: 'repo', person: { login: '' }, people: [], generated: '', entries: [] } };
}
const LAB = { make, first: 'fellow', people: PEOPLE, workspace: WS };
if (typeof module === 'object' && module.exports) module.exports = LAB;
else root.MadeUpLab = LAB;
})(typeof globalThis !== 'undefined' ? globalThis : this);
