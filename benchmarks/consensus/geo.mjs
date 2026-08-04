// Emulated-geo benchmark driver for the ARC κ-addressing test. Run as root inside WSL2.
// Cells: [{tag, n, blockBytes, targetTime, netem, rate, warmupMs, measureMs, workers}]
// Arm A: blockBytes = payload bytes (200 B/tx). Arm B: blockBytes = 32 B/tx labels for the
// same logical tx count. Metrics: windowed Prometheus deltas (sum/count AND buckets -> p50/p99).
import { spawn, execFileSync, execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';

const BIN = process.env.MALACHITE_BIN
  || `${os.homedir()}/arc/malachite/code/target/release/malachitebft-test-app`;
const ROOT = process.env.BENCH_ROOT || `${os.homedir()}/arc/runs`;
const RAW = path.join(ROOT, 'raw');
const HARNESS = process.env.GEO_HARNESS || new URL('./geo-harness.sh', import.meta.url).pathname;
const P = 'malachitebft_core_consensus_';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function sh(cmd) { return execSync(cmd, { stdio: ['ignore', 'pipe', 'pipe'] }).toString(); }

// ---- prometheus parsing: full histogram snapshot {sum, count, buckets: Map<le,cum>} ----
function snapHist(text, name, step) {
  const out = { sum: null, count: null, buckets: new Map() };
  const re = new RegExp(`^${P}${name}(_sum|_count|_bucket)\\{([^}]*)\\}\\s+([0-9.e+-]+|\\+Inf|NaN)$`, 'gm');
  let m;
  while ((m = re.exec(text))) {
    const [, kind, labels, val] = m;
    if (step && !labels.includes(`step="${step}"`)) continue;
    if (!step && labels.includes('step=')) continue;
    if (kind === '_sum') out.sum = +val;
    else if (kind === '_count') out.count = +val;
    else {
      const le = /le="([^"]+)"/.exec(labels);
      if (le) out.buckets.set(le[1], +val);
    }
  }
  return out.count == null ? null : out;
}

function windowed(h0, h1) {
  if (!h0 || !h1 || h1.count <= h0.count) return null;
  const n = h1.count - h0.count;
  const meanMs = (1000 * (h1.sum - h0.sum)) / n;
  // quantiles from bucket deltas (linear interp within bucket, le values in seconds)
  const les = [...h1.buckets.keys()]
    .filter((k) => k !== '+Inf')
    .map(Number)
    .sort((a, b) => a - b);
  const q = (p) => {
    const target = n * p;
    let cum = 0, prevLe = 0;
    for (const le of les) {
      const d = (h1.buckets.get(String(le)) ?? 0) - (h0.buckets.get(String(le)) ?? 0);
      if (cum + d >= target && d > 0) {
        return 1000 * (prevLe + ((target - cum) / d) * (le - prevLe));
      }
      cum += d;
      prevLe = le;
    }
    return null; // beyond last finite bucket
  };
  return { meanMs, n, p50Ms: q(0.5), p99Ms: q(0.99) };
}

function gauge(text, name) {
  const m = new RegExp(`^${P}${name}\\{[^}]*\\}\\s+([0-9.e+-]+)$`, 'm').exec(text);
  return m ? +m[1] : null;
}

async function scrape(ip, port) {
  try {
    const r = await fetch(`http://${ip}:${port}/metrics`, { signal: AbortSignal.timeout(5000) });
    return await r.text();
  } catch { return null; }
}

// ---- config patching ----
function patchConfig(file, j, { netem, targetTime, workers }) {
  let t = fs.readFileSync(file, 'utf8');
  if (netem) {
    // node j listens on 10.77.1.(j+1); peers 127.0.0.1:270XX -> 10.77.1.(XX+1):270XX
    t = t.replace(/\/ip4\/127\.0\.0\.1\/tcp\/270(\d\d)/g, (_, dd) => `/ip4/10.77.1.${parseInt(dd, 10) + 1}/tcp/270${dd}`);
    t = t.replace(/^listen_addr = "127\.0\.0\.1:(290\d\d)"$/m, 'listen_addr = "0.0.0.0:$1"');
  }
  t = t.replace(/^stream_payload = .*$/m, 'stream_payload = true');
  if (workers) t = t.replace(/^worker_threads = .*$/m, `worker_threads = ${workers}`);
  if (targetTime) t = t.replace(/^stable_block_times = .*$/m, `stable_block_times = false\ntarget_time = "${targetTime}"`);
  fs.writeFileSync(file, t);
}

function cpuSample() {
  const load = fs.readFileSync('/proc/loadavg', 'utf8').split(' ').slice(0, 3).join(' ');
  return load;
}

async function runCell(cell) {
  const {
    tag, n, blockBytes, targetTime = '500ms', netem = true, rate = '1gbit',
    warmupMs = 60000, measureMs = 120000, workers = 0, partBytes = 65536,
  } = cell;
  const home = path.join(ROOT, tag);
  fs.rmSync(home, { recursive: true, force: true });

  if (netem) {
    try { sh(`${HARNESS} teardown 2>/dev/null`); } catch {}
    sh(`${HARNESS} setup ${n} ${rate} 2>/dev/null`);
  }

  execFileSync(BIN, ['testnet', '--nodes', String(n), '--deterministic', '--home', home], { stdio: 'pipe' });
  for (let j = 0; j < n; j++) {
    patchConfig(path.join(home, String(j), 'config', 'config.toml'), j, { netem, targetTime, workers });
  }

  const env = { ...process.env, ARC_PAYLOAD_BLOCK_BYTES: String(blockBytes), ARC_PAYLOAD_PART_BYTES: String(partBytes) };
  const procs = [];
  for (let j = 0; j < n; j++) {
    const args = ['start', '--home', path.join(home, String(j)), '--validator'];
    const p = netem
      ? spawn('ip', ['netns', 'exec', `arc${j}`, BIN, ...args], { stdio: 'ignore', env })
      : spawn(BIN, args, { stdio: 'ignore', env });
    procs.push(p);
    await sleep(80);
  }

  const ipOf = (j) => (netem ? `10.77.1.${j + 1}` : '127.0.0.1');
  const S = Math.min(n, 5);

  await sleep(warmupMs);
  const t0 = [], loadMid = cpuSample();
  for (let j = 0; j < S; j++) t0.push(await scrape(ipOf(j), 29000 + j));
  await sleep(measureMs);
  const t1 = [];
  for (let j = 0; j < S; j++) t1.push(await scrape(ipOf(j), 29000 + j));

  try { sh(`pkill -f 'malachitebft-test-app start' || true`); } catch {}
  procs.forEach((p) => { try { p.kill('SIGKILL'); } catch {} });
  await sleep(1000);
  if (netem) { try { sh(`${HARNESS} teardown 2>/dev/null`); } catch {} }

  // persist raw scrapes (evidence)
  fs.mkdirSync(RAW, { recursive: true });
  for (let j = 0; j < S; j++) {
    if (t0[j]) fs.writeFileSync(path.join(RAW, `${tag}_n${j}_t0.txt`), t0[j]);
    if (t1[j]) fs.writeFileSync(path.join(RAW, `${tag}_n${j}_t1.txt`), t1[j]);
  }

  const valid = [];
  for (let j = 0; j < S; j++) if (t0[j] && t1[j]) valid.push(j);
  if (!valid.length) return { tag, n, blockBytes, error: 'no metrics' };

  const med = (xs) => { const s = xs.filter((x) => x != null).sort((a, b) => a - b); return s.length ? s[s.length >> 1] : null; };
  const agg = (name, step) => {
    const ws = valid.map((j) => windowed(snapHist(t0[j], name, step), snapHist(t1[j], name, step))).filter(Boolean);
    if (!ws.length) return null;
    return {
      meanMs: med(ws.map((w) => w.meanMs)),
      p50Ms: med(ws.map((w) => w.p50Ms)),
      p99Ms: med(ws.map((w) => w.p99Ms)),
      blocks: med(ws.map((w) => w.n)),
    };
  };

  const heights = valid.map((j) => gauge(t1[j], 'height'));
  return {
    tag, n, blockBytes, targetTime, netem, rate, workers,
    warmupMs, measureMs, loadavgMid: loadMid,
    heights,
    peers: med(valid.map((j) => gauge(t1[j], 'connected_peers'))),
    consensus: agg('consensus_time'),
    block: agg('time_per_block'),
    propose: agg('time_per_step', 'Propose'),
    prevote: agg('time_per_step', 'Prevote'),
    precommit: agg('time_per_step', 'Precommit'),
  };
}

fs.mkdirSync(ROOT, { recursive: true });
const cells = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const outFile = process.argv[3] || path.join(ROOT, 'results.json');
const out = fs.existsSync(outFile) ? JSON.parse(fs.readFileSync(outFile, 'utf8')) : [];
for (const c of cells) {
  process.stderr.write(`\n=== ${c.tag} (n=${c.n}, ${c.blockBytes} B/block) ===\n`);
  let r;
  try { r = await runCell(c); } catch (e) { r = { tag: c.tag, error: String(e).slice(0, 500) }; }
  process.stderr.write(JSON.stringify(r) + '\n');
  out.push(r);
  fs.writeFileSync(outFile, JSON.stringify(out, null, 2));
}
console.log('done');
