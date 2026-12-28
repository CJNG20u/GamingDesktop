// Runs the workspace's compiled test programs side by side, each in its package's folder as cargo does. A program that
// fails is run once more alone: only a failure that repeats counts, and both are reported.
//   node scripts/test-parallel.mjs [package...]
import { execFileSync, spawn } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const pick = process.argv.slice(2);
const sel = pick.length ? pick.flatMap(p => ['-p', p]) : ['--workspace', '--exclude', 'plugin-launcher'];
const out = execFileSync('cargo', ['test', '--no-run', '--locked', '-j', '14', '--message-format=json', ...sel], { cwd: root, maxBuffer: 1 << 30, stdio: ['ignore', 'pipe', 'ignore'] });
const jobs = out.toString().split('\n').filter(l => l.startsWith('{')).map(l => JSON.parse(l))
    .filter(m => m.reason === 'compiler-artifact' && m.profile.test && m.executable)
    .map(m => ({ name: `${dirname(m.manifest_path).split(/[\\/]/).pop()}/${m.target.name}`, exe: m.executable, cwd: dirname(m.manifest_path) }));

const run = j => new Promise(done => {
    const t = Date.now(); let text = '';
    const p = spawn(j.exe, [], { cwd: j.cwd, env: { ...process.env, CARGO_MANIFEST_DIR: j.cwd }, windowsHide: true });
    p.stdout.on('data', d => text += d); p.stderr.on('data', d => text += d);
    const late = setTimeout(() => { text += '\nTIMEOUT after 300 s'; p.kill(); }, 300_000);
    p.on('close', code => { clearTimeout(late); done({ ...j, code, text, ms: Date.now() - t }); });
});
const results = [], queue = [...jobs];
await Promise.all(Array.from({ length: 8 }, async () => { for (let j; (j = queue.shift());) results.push(await run(j)); }));
let passed = 0, ignored = 0, bad = 0;
for (let r of results) {
    if (r.code !== 0) {
        const again = await run(r);
        console.log(`${again.code === 0 ? 'FLAKY (passed alone)' : 'FAILED'} ${r.name}\n${r.text.split('\n').filter(l => /panicked|FAILED|left:|right:|TIMEOUT|^error/.test(l)).slice(0, 30).join('\n')}`);
        r = again;
    }
    bad += r.code !== 0;
    for (const m of r.text.matchAll(/(\d+) passed; \d+ failed; (\d+) ignored/g)) { passed += +m[1]; ignored += +m[2]; }
}
console.log(`${jobs.length} programs, ${passed} tests passed, ${ignored} ignored, ${bad} programs failed`);
process.exit(bad ? 1 : 0);
