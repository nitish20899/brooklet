'use strict';

// Starts the desktop app on a throwaway folder and reports whether it came up: its server answered and
// its window loaded the first page. Nobody's data is touched. Run with: npm run smoke
// Pass the path of a built app to check that instead of the debug build, e.g. on a Mac:
//   npm run smoke -- src-tauri/target/release/bundle/macos/Brooklet.app/Contents/MacOS/Brooklet

const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const exe = process.platform === 'win32' ? 'Brooklet.exe' : 'Brooklet';
const built = process.argv[2];
const bin = path.resolve(built || path.join(__dirname, '..', 'src-tauri', 'target', 'debug', exe));
if (!fs.existsSync(bin)) {
  console.error('There is no app at ' + bin + '. Build it first: cargo build --manifest-path src-tauri/Cargo.toml');
  process.exit(1);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'brooklet-smoke-'));
const env = Object.assign({}, process.env, { BROOKLET_SMOKE_DIR: dir, PLAID_CLI: 'off', AI_CLI: 'off', PLAID_CLIENT_ID: '', PLAID_SECRET: '' });

const child = spawn(bin, [], { env: env, stdio: ['ignore', 'pipe', 'pipe'] });
let out = '';
child.stdout.on('data', d => { out += d; });
child.stderr.on('data', d => { out += d; });
const timer = setTimeout(() => { out += '\nTimed out after 60 seconds.'; child.kill(); }, 60000);
child.on('error', e => { out += '\n' + e.message; });
child.on('exit', code => {
  clearTimeout(timer);
  const ok = code === 0 && /SMOKE OK/.test(out);
  // The app says which folder it keeps its data in: it must be the throwaway one, never a person's own.
  const made = out.indexOf('data in ' + path.join(dir, 'data')) >= 0;
  console.log(out.split('\n').filter(l => /SMOKE|running|Timed out|rror/.test(l)).join('\n'));
  fs.rmSync(dir, { recursive: true, force: true });
  console.log(ok && made ? 'The app starts.' : 'The app did not start properly.' + (ok && !made ? ' (It did not use the throwaway folder.)' : ''));
  if (code === 0 && !/SMOKE/.test(out)) console.log('It closed at once without a word: a Brooklet that is already open does that. Close it and try again.');
  process.exit(ok && made ? 0 : 1);
});
