#!/usr/bin/env node
// Writes a synthetic file of many HL7 v2 messages, laid out the way
// interface engines write them, for trying the message list on large files
// (no real engine log is needed, and none goes into the repository).
//
//   node scripts/make-message-log.mjs --mode mirth --count 50000 --out /tmp/mirth.log
//   node scripts/make-message-log.mjs --mode cr --size 64M --out /tmp/big.hl7
//
// Modes (what each rests on is noted in MODES below):
//   cr, lf, crlf       one message after another, segments ended by CR / LF / CR LF
//   mllp               a raw MLLP capture, ACK frames in between, some frames glued
//   batch              an FHS/BHS batch file, 100 messages per batch
//   mixed-delimiters   messages declaring `|` and `*` as field separator, alternately
//   mirth, log         Mirth Connect server log, the message after the log prefix
//   rhapsody           time-stamped "received" line, the message, a blank line
//   cloverleaf         Cloverleaf "nl" files: one message per line
//   iguana             bracketed time stamp line, the message, a dashed line
//
// --count N stops after N messages (default 1000); --size 64M (or 500K)
// stops once the file reaches that size; --seed S changes the content
// (default 1); without --out the file goes to standard output.
// No dependencies: Node 18 or later.

import { writeFileSync } from 'node:fs';

const MODES = {
  cr: 'segments ended by CR, as most engines write files',
  lf: 'segments ended by LF',
  crlf: 'segments ended by CR LF (a Windows editor)',
  mllp: '<VT>message<CR><FS><CR>, as "Follow TCP stream, save as raw" gives it; an ACK frame after every fifth message, every fourth frame glued to the next (<FS><VT>)',
  batch: 'FHS, then BHS ... BTS|n for each 100 messages, then FTS (HL7 v2 batch protocol)',
  'mixed-delimiters': 'odd messages declare |, even ones *, LF segment ends',
  mirth: "Mirth Connect's log4j pattern `%-5p %d [%t] %c: %m%n`, a transformer logging each message it receives; the response on a line of its own",
  rhapsody: 'assumed layout: "<time> INFO  [Route ...] Message N received ...:", the message with CR LF, a blank line',
  cloverleaf: 'Cloverleaf "nl" file protocol: segments ended by CR, each message by LF',
  iguana: 'assumed layout: "[<time>] [Channel] Message 0-N (inbound):", the message with LF, a dashed separator line',
};
MODES.log = MODES.mirth;

function usage(message) {
  if (message) console.error(`error: ${message}`);
  console.error('usage: node scripts/make-message-log.mjs --mode <mode> [--count N | --size 64M] [--seed S] [--out FILE]');
  console.error('modes:');
  for (const [mode, what] of Object.entries(MODES)) console.error(`  ${mode.padEnd(17)}${what}`);
  process.exit(message ? 2 : 0);
}

const args = { mode: 'cr', count: 1000, size: 0, seed: 1, out: '' };
const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i++) {
  const key = argv[i];
  const value = argv[i + 1];
  if (key === '--help' || key === '-h') usage();
  if (!['--mode', '--count', '--size', '--seed', '--out'].includes(key) || value === undefined) usage(`unknown or incomplete option ${key}`);
  i++;
  if (key === '--mode') args.mode = value;
  if (key === '--count') args.count = Number.parseInt(value, 10);
  if (key === '--seed') args.seed = Number.parseInt(value, 10);
  if (key === '--out') args.out = value;
  if (key === '--size') {
    const m = /^(\d+(?:\.\d+)?)([KMG]?)B?$/i.exec(value);
    if (!m) usage(`--size ${value}: write e.g. 64M or 500K`);
    args.size = Math.round(Number(m[1]) * { '': 1, K: 1024, M: 1024 ** 2, G: 1024 ** 3 }[m[2].toUpperCase()]);
    args.count = Number.MAX_SAFE_INTEGER;
  }
}
if (!(args.mode in MODES)) usage(`unknown mode ${args.mode}`);
if (!Number.isFinite(args.count) || args.count < 1) usage('--count must be a positive number');
const mode = args.mode === 'log' ? 'mirth' : args.mode;

// mulberry32: the same seed gives the same file everywhere.
let state = args.seed >>> 0;
function random() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const below = (n) => Math.floor(random() * n);
const pick = (items) => items[below(items.length)];
const pad = (n, width) => String(n).padStart(width, '0');

const FAMILY = ['ROSSI', 'BIANCHI', 'MÜLLER', 'O\\T\\BRIEN', 'DUPONT', 'GARCÍA', 'SMITH', 'KOWALSKI', 'NGUYEN', 'JANSEN', 'FERRARI', 'LEBLANC'];
const GIVEN = ['MARIO', 'ANNA', 'JÜRGEN', 'MARIE', 'JOSÉ', 'JOHN', 'ZOFIA', 'LINH', 'PIETER', 'GIULIA'];
const TESTS = [
  ['718-7', 'Hemoglobin', 'g/dL'],
  ['2345-7', 'Glucose', 'mg/dL'],
  ['2160-0', 'Creatinine', 'mg/dL'],
  ['6690-2', 'Leukocytes', '10*3/uL'],
  ['777-3', 'Platelets', '10*3/uL'],
  ['2951-2', 'Sodium', 'mmol/L'],
  ['2823-3', 'Potassium', 'mmol/L'],
  ['1742-6', 'ALT', 'U/L'],
];

/** Message `n` (from 1): ADT^A01 for every third, ORU^R01 otherwise, in v2.5. */
function message(n, f) {
  const id = `MSG${pad(n, 6)}`;
  const seconds = n * 7;
  const ts = `20260302${pad((8 + Math.floor(seconds / 3600)) % 24, 2)}${pad(Math.floor(seconds / 60) % 60, 2)}${pad(seconds % 60, 2)}`;
  const j = (...fields) => fields.join(f);
  const pid = j('PID', '1', '', `${100000 + below(900000)}^^^OSP^MR~${10000000 + below(90000000)}^^^NAT^SS`, '', `${pick(FAMILY)}^${pick(GIVEN)}^^^^^L`, '',
    `19${pad(30 + below(70), 2)}${pad(1 + below(12), 2)}${pad(1 + below(28), 2)}`, pick(['F', 'M']), '', '2106-3^White^HL70005',
    `VIA ROMA ${1 + below(200)}^^MILANO^MI^20100^ITA^H`, '', `^PRN^PH^^39^02^${1000000 + below(9000000)}`, '', 'ITA^Italian^HL70296', 'M', '',
    `${500000 + below(500000)}^^^OSP^AN`);
  const pv1 = j('PV1', '1', pick(['I', 'O', 'E']), `MED^${100 + below(300)}^${1 + below(4)}^OSP^^^^MEDICINA`, '', '', '',
    `${1000 + below(9000)}^VERDI^LUCA^^^DR^^^OSP^L^^^DN`, '', '', 'MED', ...Array(9).fill(''), `V${700000 + below(300000)}^^^OSP^VN`, ...Array(24).fill(''), ts);
  const msh = (kind) => `MSH${f}^~\\&${f}${j('PAS', 'OSPEDALE^1.2.3.4^ISO', 'LIS', 'LAB', ts, '', kind, id, 'P', '2.5', '', '', 'AL', 'NE', 'ITA', 'UNICODE UTF-8')}`;
  const out = [];
  if (n % 3 === 0) {
    out.push(msh('ADT^A01^ADT_A01'), j('EVN', 'A01', ts, '', '', 'OPER^ROSSI^ANNA'), pid,
      j('NK1', '1', `${pick(FAMILY)}^${pick(GIVEN)}`, 'SPO^Spouse^HL70063', 'VIA ROMA 1^^MILANO^MI^20100^ITA', '^PRN^PH^^39^02^5550101'), pv1);
    const allergies = 1 + below(3);
    for (let k = 1; k <= allergies; k++) out.push(j('AL1', k, 'DA', `${70000 + below(1000)}^${pick(['Penicillin', 'Aspirin', 'Latex', 'Iodine'])}^L`, 'MO', 'Rash'));
    out.push(j('DG1', '1', 'I10', 'I10^Essential hypertension^I10', '', ts, 'A'));
  } else {
    const order = 300000 + below(700000);
    out.push(msh('ORU^R01^ORU_R01'), pid, pv1, j('ORC', 'RE', `${order}^PAS`, `${order}^LIS`, '', 'CM', '', '', '', ts),
      j('OBR', '1', `${order}^PAS`, `${order}^LIS`, '24323-8^Comprehensive metabolic panel^LN', '', '', ts, ...Array(7).fill(''), ts, 'BLD^Blood', ...Array(6).fill(''), ts, '', 'LAB', 'F'));
    const results = 7 + below(9);
    for (let k = 1; k <= results; k++) {
      const [code, name, unit] = pick(TESTS);
      const r = below(10);
      const [type, value] = r === 0 ? ['SN', `<^${1 + below(50)}`] : r === 1 ? ['ST', 'See note'] : ['NM', `${below(300)}.${below(10)}`];
      out.push(j('OBX', k, type, `${code}^${name}^LN`, '', value, f === '*' ? unit.replaceAll('*', 'E') : unit, '3.5-5.0', pick(['', '', '', 'H', 'L']), '', '', 'F', '', '', ts, 'LAB^Laboratorio^L'));
    }
    if (below(4) === 0) out.push(j('NTE', '1', 'L', 'Specimen slightly hemolyzed \\T\\ recollected'));
  }
  return out;
}

const chunks = [];
let size = 0;
const write = (s) => {
  chunks.push(s);
  size += Buffer.byteLength(s);
};
if (mode === 'batch') write('FHS|^~\\&|LIS|LAB|PAS|OSP|20260302080000||results.hl7\r');
let inBatch = 0;
let n = 0;
while (n < args.count && (!args.size || size < args.size)) {
  n++;
  const segments = message(n, mode === 'mixed-delimiters' && n % 2 === 0 ? '*' : '|');
  const s = n * 7;
  const time = `2026-03-02 ${pad((8 + Math.floor(s / 3600)) % 24, 2)}:${pad(Math.floor(s / 60) % 60, 2)}:${pad(s % 60, 2)}`;
  switch (mode) {
    case 'cr':
    case 'lf':
    case 'crlf':
    case 'mixed-delimiters': {
      const eol = { cr: '\r', lf: '\n', crlf: '\r\n', 'mixed-delimiters': '\n' }[mode];
      write(segments.map((x) => x + eol).join(''));
      break;
    }
    case 'mllp':
      write(`\x0b${segments.join('\r')}${n % 4 === 0 ? '\r\x1c' : '\r\x1c\r'}`);
      if (n % 5 === 0) write(`\x0bMSH|^~\\&|LIS|LAB|PAS|OSP|20260302080000||ACK^R01^ACK|ACK${pad(n, 6)}|P|2.5\rMSA|AA|MSG${pad(n, 6)}\r\x1c\r`);
      break;
    case 'batch':
      if (inBatch === 0) write(`BHS|^~\\&|LIS|LAB|PAS|OSP|20260302080000||||B${pad(n, 6)}\r`);
      write(segments.map((x) => `${x}\r`).join(''));
      inBatch++;
      if (inBatch === 100) {
        write(`BTS|${inBatch}\r`);
        inBatch = 0;
      }
      break;
    case 'mirth':
      write(`INFO  ${time},${pad(n % 1000, 3)} [ADT_IN Source Connector] transformer: Received: ${segments.join('\r')}\n`);
      if (n % 2 === 0) write(`INFO  ${time},${pad((n + 37) % 1000, 3)} [ADT_IN Destination 1] response: AA (MSG${pad(n, 6)})\n`);
      break;
    case 'rhapsody':
      write(`${time}.${pad(n % 1000, 3)} INFO  [Route 'Lab results'] Message ${900000 + n} received from input 'TCP server':\r\n`);
      write(`${segments.join('\r\n')}\r\n\r\n`);
      break;
    case 'cloverleaf':
      write(`${segments.join('\r')}\n`);
      break;
    case 'iguana':
      write(`[${time.replaceAll('-', '/')}] [Lab In] Message 0-${n} (inbound):\n${segments.join('\n')}\n${'-'.repeat(68)}\n`);
      break;
  }
}
if (mode === 'batch') write(`${inBatch ? `BTS|${inBatch}\r` : ''}FTS|1\r`);

const text = chunks.join('');
if (args.out) {
  writeFileSync(args.out, text);
  console.error(`${args.out}: ${n} messages, ${(size / 1048576).toFixed(1)} MiB (${mode})`);
} else {
  process.stdout.write(text);
}
