// Renames the fork's runtime identity (data folders, registry keys, mutexes, pipes, window classes, tasks, exe names) inside
// Rust string literals, so that this build and an installed WinRust never share state. Comments, URLs, include paths and
// upstream attribution stay as they are. Safe to repeat after merging an upstream revision.
//   node scripts/isolate-identity.mjs          list what would change
//   node scripts/isolate-identity.mjs --write  change it
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const write = process.argv.includes('--write');
const EXES = ['rtaskmgr-win32', 'view-bar-spotify', 'plugin-launcher', 'rust-shortcuts', 'rust-explorer', 'rust-settings', 'oxid-settings',
    'rusty-lyrics', 'rs-wallpaper', 'rs-launcher', 'rs-overlay', 'photoview', 'rs-search', 'rtaskmgr', 'rs-shell', 'reshell', 'topbar', 'rs-du'];
const START = String.raw`(?:(?<![A-Za-z0-9])|(?<=\\[ntr0]))(?<!gd-)`;
const TOKEN = new RegExp(`${START}(${EXES.join('|')})(?![A-Za-z0-9])`, 'g');
const FILES = new RegExp(`${START}(wiztree|wintools|debloat|purge|rs|[Tt]ask manager)(?=\\.exe)`, 'g');
const DIRS = /(?<![A-Za-z0-9])(?<!gd-)(wintools|purge|debloat)(?=\\+(?:gd-|enabled-tools))/g;
const LEX = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|(b?r(#*)")([\s\S]*?)"\2|(")((?:\\[\s\S]|[^"\\])*)"|'(?:\\[^\n']+|[^'\\\n])'/g;
const SKIP = /:\/\/(?!apply)|HuhDept|\.\.\/|CARGO_MANIFEST/;

function rename(t) {
    if (SKIP.test(t)) return t;
    return t.replace(TOKEN, 'gd-$1').replace(FILES, 'gd-$1').replace(DIRS, 'gd-$1')
        .replaceAll('WinRust', 'GamingDesktop').replace(/winrust(?!_)/g, 'gamingdesktop')
        .replaceAll('RTaskMgr', 'GdTaskMgr').replace(/(?<![A-Za-z0-9])Rx(?=[A-Z][a-z])/g, 'GdRx');
}

const seen = new Map();
let files = 0;
for (const rel of execFileSync('git', ['-C', root, 'ls-files', '*.rs'], { encoding: 'utf8' }).split('\n').filter(Boolean)) {
    if (/^(vendor|tools|plugins\/gaming-desktop)\//.test(rel) || rel.endsWith('build.rs')) continue;
    const src = readFileSync(join(root, rel), 'utf8');
    const out = src.replace(LEX, (all, raw, hashes, rawBody, quote, body) => {
        const text = rawBody ?? body;
        if (text === undefined) return all;
        const next = rename(text);
        if (next === text) return all;
        const key = `${text.slice(0, 80)} -> ${next.slice(0, 90)}`;
        seen.set(key, (seen.get(key) ?? 0) + 1);
        return raw ? `${raw}${next}"${hashes}` : `"${next}"`;
    });
    if (out !== src) { files++; if (write) writeFileSync(join(root, rel), out); }
}
console.log(`${files} files, ${[...seen.values()].reduce((a, b) => a + b, 0)} literals`);
if (!write) for (const [k, n] of [...seen].sort((a, b) => b[1] - a[1])) console.log(n, JSON.stringify(k));
