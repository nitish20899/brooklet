'use strict';

// Looks at a finished package the way macOS and Windows will, before anyone downloads it, and starts the app in it.
//   node packaging/check.js <bundle folder> [--signed | --test-signed]
// --signed: it must carry a real signature that a stranger's computer accepts. --test-signed: every part must
// be signed, but by a throwaway certificate (a trial build on Windows).

const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const bundle = path.resolve(process.argv[2] || '');
const signed = process.argv.includes('--signed'), testSigned = process.argv.includes('--test-signed');
const conf = require('../src-tauri/tauri.conf.json');
let failures = 0;

function check(what, ok, detail) {
  if (!ok) failures++;
  console.log((ok ? 'ok      ' : 'FAILED  ') + what + (ok || !detail ? '' : '\n        ' + String(detail).trim().split('\n').join('\n        ')));
  return ok;
}
function run(command, args, options) {
  const r = spawnSync(command, args, Object.assign({ encoding: 'utf8' }, options));
  return { ok: r.status === 0, status: r.status, out: (r.stdout || '') + (r.stderr || '') + (r.error ? r.error.message : '') };
}
function only(folder, ending) {
  const dir = path.join(bundle, folder), found = fs.existsSync(dir) ? fs.readdirSync(dir).filter(f => f.endsWith(ending)) : [];
  if (found.length !== 1) { console.error('Expected one ' + ending + ' in ' + dir + ', found ' + found.length + '.'); process.exit(1); }
  return path.join(dir, found[0]);
}
function starts(exe) {
  const r = run(process.execPath, [path.join(__dirname, '..', 'test', 'smoke.js'), exe]);
  check('the packaged app starts', r.ok, r.out);
}

function mac() {
  const dmg = only('dmg', '.dmg'), volume = fs.mkdtempSync(path.join(os.tmpdir(), 'brooklet-dmg-'));
  // What counts is the app inside the disk image, since that is what people get.
  const mounted = run('hdiutil', ['attach', dmg, '-nobrowse', '-readonly', '-mountpoint', volume]);
  if (!check('the disk image opens', mounted.ok, mounted.out)) return;
  try {
    const app = path.join(volume, 'Brooklet.app'), exe = path.join(app, 'Contents', 'MacOS', 'Brooklet');
    const shown = fs.readdirSync(volume).filter(f => !f.startsWith('.')).sort();
    check('it holds the app and a link to Applications, and nothing else', shown.join() === 'Applications,Brooklet.app', shown.join());
    const plist = key => run('plutil', ['-extract', key, 'raw', path.join(app, 'Contents', 'Info.plist')]).out.trim();
    check('the version and identifier are right', plist('CFBundleShortVersionString') === conf.version && plist('CFBundleIdentifier') === conf.identifier);

    const seal = run('codesign', ['--verify', '--deep', '--strict', '--verbose=2', app]);
    check('the signature covers every file', seal.ok, seal.out);
    const about = run('codesign', ['-dvvv', app]).out;
    check('the hardened runtime is on', /flags=0x[0-9a-f]+\([^)]*\bruntime\b/.test(about), about);
    const rights = run('codesign', ['-d', '--entitlements', '-', '--xml', app]).out;
    check('it asks for no special permissions', !/<key>/.test(rights), rights);

    if (signed) {
      check('it is signed with a Developer ID', /^Authority=Developer ID Application: /m.test(about), about);
      check('the signature has a secure time stamp', /^Timestamp=/m.test(about), about);
      const gate = run('spctl', ['--assess', '--type', 'execute', '-vv', app]);
      check('macOS accepts the app', gate.ok && /source=Notarized Developer ID/.test(gate.out), gate.out);
      const image = run('spctl', ['--assess', '--type', 'open', '--context', 'context:primary-signature', '-vv', dmg]);
      check('macOS accepts the disk image', image.ok && /source=Notarized Developer ID/.test(image.out), image.out);
      for (const f of [app, dmg]) {
        const ticket = run('xcrun', ['stapler', 'validate', f]);
        check('Apple\'s approval is attached to ' + path.basename(f) + ', so it opens offline too', ticket.ok, ticket.out);
      }
    }
    // An Intel app does not run on the Apple silicon machine that builds it.
    const cpu = run('lipo', ['-archs', exe]).out.trim(), here = process.arch === 'arm64' ? 'arm64' : 'x86_64';
    if (cpu === here) starts(exe); else console.log('skipped the start: this is an ' + cpu + ' app on an ' + here + ' machine');
  } finally {
    run('hdiutil', ['detach', volume, '-force']);
    fs.rmSync(volume, { recursive: true, force: true });
  }
}

function windows() {
  const setup = only('nsis', '.exe'), home = path.join(process.env.LOCALAPPDATA, 'Brooklet');
  const shell = (script, extra) => run('powershell', ['-NoProfile', '-NonInteractive', '-Command', script], { env: Object.assign({}, process.env, extra) });
  const wait = ms => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
  function details(file) {
    const r = shell('$s = Get-AuthenticodeSignature -LiteralPath $env:FILE; $v = (Get-Item -LiteralPath $env:FILE).VersionInfo; ' +
      'ConvertTo-Json @{ status = "$($s.Status)"; signer = "$($s.SignerCertificate.Subject)"; stamped = [bool]$s.TimeStamperCertificate; product = $v.ProductName; version = $v.ProductVersion; company = $v.CompanyName }', { FILE: file });
    try { return JSON.parse(r.out); } catch (e) { return { problem: r.out }; }
  }
  function signature(name, d) {
    if (signed) check(name + ' is signed, and Windows trusts it', d.status === 'Valid' && d.stamped, JSON.stringify(d));
    else if (testSigned) check(name + ' is signed', /Brooklet trial build/.test(d.signer || ''), JSON.stringify(d));
  }

  const s = details(setup);
  signature('the installer', s);
  check('the installer says what it is', s.product === 'Brooklet' && String(s.version).startsWith(conf.version), JSON.stringify(s));

  const scanner = path.join(process.env.ProgramFiles, 'Windows Defender', 'MpCmdRun.exe');
  const scan = run(scanner, ['-Scan', '-ScanType', '3', '-File', setup, '-DisableRemediation']);
  if (/found no threats/i.test(scan.out)) check('Microsoft Defender finds nothing in it', true);
  else if (/threat/i.test(scan.out)) check('Microsoft Defender finds nothing in it', false, scan.out);
  else console.log('skipped Microsoft Defender: it could not scan here (' + scan.out.trim().split('\n').pop() + ')');

  const installed = run(setup, ['/S']);
  const exe = path.join(home, 'Brooklet.exe'), uninstaller = path.join(home, 'uninstall.exe');
  if (!check('it installs without asking for an administrator', installed.ok && fs.existsSync(exe) && fs.existsSync(uninstaller), installed.out || home)) return;
  const e = details(exe);
  signature('the app', e);
  signature('the uninstaller', details(uninstaller));
  check('the app says who made it', e.product === 'Brooklet' && e.company === conf.bundle.publisher, JSON.stringify(e));
  const entry = shell('Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Brooklet | Select-Object DisplayName, DisplayVersion, Publisher | ConvertTo-Json').out;
  check('it is listed under Installed apps, with its version and publisher', entry.includes(conf.version) && entry.includes(conf.bundle.publisher), entry);
  starts(exe);

  run(uninstaller, ['/S']);
  for (let i = 0; i < 60 && fs.existsSync(exe); i++) wait(500); // the uninstaller carries on after it has answered
  check('it uninstalls and leaves no program behind', !fs.existsSync(exe));
}

if (process.platform === 'darwin') mac();
else if (process.platform === 'win32') windows();
else { console.error('Run this on a Mac or on Windows.'); process.exit(1); }
console.log(failures ? '\n' + failures + ' of the checks failed.' : '\nThe package is ' + (signed ? 'signed and ' : '') + 'in order.');
process.exit(failures ? 1 : 0);
