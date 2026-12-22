'use strict';

// Signs one file for Windows. While it packages the app, Tauri runs this for every part that Windows looks
// at: the app, the installer's helper files, the uninstaller, and last the installer itself.
// The release workflow sets it up; docs/signing.md explains the whole of it.
//   SIGNTOOL               Microsoft's signing program
//   SIGN_DLIB, SIGN_METADATA   Azure Artifact Signing: its plug-in, and the file that names the account
//   SIGN_TEST_THUMBPRINT   instead of those two: a throwaway certificate, for a trial build

const { spawnSync } = require('node:child_process');

const file = process.argv[2];
const env = process.env;
const fail = message => { console.error('Not signed: ' + message); process.exit(1); };

if (!file) fail('no file was given.');
if (!env.SIGNTOOL) fail('SIGNTOOL is not set.');

let certificate;
if (env.SIGN_DLIB && env.SIGN_METADATA) {
  // The certificates Azure signs with last three days. The time stamp is what keeps a signature good after that.
  certificate = ['/tr', 'http://timestamp.acs.microsoft.com', '/td', 'SHA256', '/dlib', env.SIGN_DLIB, '/dmdf', env.SIGN_METADATA];
} else if (env.SIGN_TEST_THUMBPRINT) {
  certificate = ['/sha1', env.SIGN_TEST_THUMBPRINT];
} else {
  fail('there is no certificate to sign with.');
}

const { homepage } = require('../src-tauri/tauri.conf.json').bundle;
const args = ['sign', '/v', '/fd', 'SHA256'].concat(certificate, ['/d', 'Brooklet', '/du', homepage, file]);

// The signing and time stamp services are on the network, so a hiccup gets two more tries.
for (let attempt = 1; attempt <= 3; attempt++) {
  const run = spawnSync(env.SIGNTOOL, args, { stdio: 'inherit' });
  if (run.error) fail(run.error.message);
  if (run.status === 0) process.exit(0);
  console.error('Signing ' + file + ' failed (try ' + attempt + ' of 3).');
  if (attempt < 3) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, Number(env.SIGN_RETRY_MS || 5000) * attempt);
}
fail('signtool did not accept ' + file + '.');
