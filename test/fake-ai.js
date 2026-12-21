#!/usr/bin/env node
'use strict';

// A stand-in for the Antigravity command-line tool, used only by the tests. It answers `models` and a
// one-shot `-p` prompt with the same JSON envelope the real tool prints, can play "not signed in", and
// takes its answers from test/brain.js like the other stand-in providers.

const fs = require('node:fs');
const path = require('node:path');
const { answer } = require('./brain');

const argv = process.argv.slice(2);
const flag = name => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : undefined; };
const signedOut = fs.existsSync(path.join(__dirname, '.fake-ai-signed-out'));
const usage = { input_tokens: 1200, output_tokens: 80, thinking_tokens: 40, cache_read_tokens: 0, total_tokens: 1320 };
const print = o => process.stdout.write(JSON.stringify(o) + '\n');

// The tool is handed one piece of text: the instructions, then either the one question or the
// conversation so far. This takes it apart again for the brain.
function parse(prompt) {
  const at = prompt.indexOf('\n\nCONVERSATION SO FAR\n');
  if (at < 0) { const cut = prompt.lastIndexOf('\n\n'); return { system: prompt.slice(0, cut), messages: [{ role: 'user', text: prompt.slice(cut + 2) }] }; }
  const body = prompt.slice(at + 22).replace(/\n\nWrite the assistant's next reply\.$/, '');
  const messages = [];
  body.split('\n').forEach(line => {
    const m = line.match(/^(User|Assistant): (.*)$/);
    if (m) messages.push({ role: m[1] === 'User' ? 'user' : 'assistant', text: m[2] });
    else if (messages.length) messages[messages.length - 1].text += '\n' + line;
  });
  return { system: prompt.slice(0, at), messages: messages };
}

if (argv[0] === 'models') {
  if (signedOut) { process.stderr.write('Error: Please sign in to view available models. Launch the CLI without arguments to sign in.\n'); process.exit(1); }
  process.stderr.write('Fetching available models...\n');
  process.stdout.write('test-model-a-high\tTest Model A (High)\ntest-model-a-low\tTest Model A (Low)\ntest-model-b-medium\tTest Model B (Medium)\ntest-solo\tSolo (Plain)\n');
} else if (argv.indexOf('-p') >= 0) {
  const req = parse(flag('-p'));
  const last = req.messages[req.messages.length - 1].text;
  if (signedOut && /(^|\n)hang$/.test(last)) {
    // What the real tool can do when signed out: print a login link and wait for it.
    process.stderr.write('Authentication required. Please visit the URL to log in:\n  https://accounts.example.test/o/oauth2/auth?client_id=fake\n');
    setTimeout(() => {}, 60000);
  } else if (signedOut) {
    print({ conversation_id: '', status: 'ERROR', response: '', error: 'authentication failed or timed out', duration_seconds: 0, num_turns: 0, usage: {}, finished_reason: 'error' });
    process.stderr.write("Error: authentication required. Run 'antigravity' to log in, then retry.\n");
    process.exit(1);
  } else {
    const a = answer(req);
    if (a.error) {
      print({ conversation_id: 'c', status: 'ERROR', response: '', error: a.error, usage: usage, finished_reason: 'error' });
      process.exit(1);
    }
    const deny = ((() => { try { return JSON.parse(flag('--settings')).permissions.deny; } catch (e) { return []; } })()).slice().sort().join(',');
    const locked = deny === 'command(*),execute_url(*),read_file(*),read_url(*),write_file(*)' && argv.indexOf('--disable-slash-commands') >= 0 && argv.indexOf('--mode') < 0 && argv.indexOf('--dangerously-skip-permissions') < 0;
    const info = 'model=' + (flag('--model') || '-') + ' effort=' + (flag('--effort') || '-') + ' locked=' + locked + ' format=' + flag('--output-format') + ' cwd=' + path.basename(process.cwd());
    setTimeout(() => print({ conversation_id: 'conv-1', status: 'SUCCESS', response: (a.text || '').replace('{INFO}', info), error: '', duration_seconds: 2.5, num_turns: 1, usage: usage, finished_reason: 'stop' }), a.wait || 0);
  }
} else {
  process.stderr.write('unexpected arguments\n');
  process.exit(2);
}
