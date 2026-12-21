'use strict';

// Stand-ins for three kinds of AI provider, used only by the tests: a server that speaks the OpenAI
// chat format, an Ollama server, and Anthropic's API (which streams its answer). All three answer from
// test/brain.js. Nothing here is a real model, and the key they expect is made up.

const http = require('node:http');
const { answer } = require('./brain');

const KEY = 'test-ai-key';
const seen = [];
const json = (res, status, body) => { res.writeHead(status, { 'Content-Type': 'application/json' }); res.end(JSON.stringify(body)); };

function openai(req, res, body) {
  if (req.headers.authorization !== 'Bearer ' + KEY) return json(res, 401, { error: { message: 'Incorrect API key provided.' } });
  if (req.method === 'GET' && req.url === '/v1/models') {
    return json(res, 200, { object: 'list', data: [
      { id: 'big-model', created: 3 }, { id: 'small-mini', created: 2 }, { id: 'plain-model', created: 1 }, { id: 'text-embedding-9', created: 9 }
    ] });
  }
  if (req.url !== '/v1/chat/completions') return json(res, 404, { error: { message: 'unknown endpoint' } });
  if (body.model === 'gone-model') return json(res, 404, { error: { message: 'The model `gone-model` does not exist' } });
  if (body.model === 'plain-model' && body.reasoning_effort) return json(res, 400, { error: { message: 'Unrecognized request argument supplied: reasoning_effort' } });
  const turns = (body.messages || []).filter(m => m.role !== 'system').map(m => ({ role: m.role, text: m.content }));
  const system = ((body.messages || []).find(m => m.role === 'system') || {}).content;
  const a = answer({ system: system, messages: turns });
  if (a.error) return json(res, 500, { error: { message: a.error } });
  if (a.refuse) return json(res, 200, { choices: [{ message: { role: 'assistant', content: '' }, finish_reason: 'content_filter' }] });
  const info = 'model=' + body.model + ' effort=' + (body.reasoning_effort || '-') + ' stream=' + body.stream + ' tools=' + Boolean(body.tools);
  setTimeout(() => {
    if (res.destroyed) return;
    json(res, 200, { model: body.model, choices: [{ message: { role: 'assistant', content: a.text.replace('{INFO}', info) }, finish_reason: 'stop' }], usage: { prompt_tokens: 1200, completion_tokens: 80, completion_tokens_details: { reasoning_tokens: 40 } } });
  }, a.wait || 0);
}

function ollama(req, res, body) {
  if (req.method === 'GET' && req.url === '/api/tags') {
    return json(res, 200, { models: [{ name: 'tiny:1b', details: { parameter_size: '1B' } }, { name: 'large:27b', details: { parameter_size: '27B' } }, { name: 'nomic-embed-text:latest' }] });
  }
  if (req.url !== '/api/chat') return json(res, 404, { error: 'unknown endpoint' });
  if (body.model === 'gone:1b') return json(res, 404, { error: 'model "gone:1b" not found, try pulling it first' });
  const turns = (body.messages || []).filter(m => m.role !== 'system').map(m => ({ role: m.role, text: m.content }));
  const system = ((body.messages || []).find(m => m.role === 'system') || {}).content;
  const a = answer({ system: system, messages: turns });
  if (a.error) return json(res, 500, { error: a.error });
  const info = 'model=' + body.model + ' ctx=' + (body.options && body.options.num_ctx) + ' stream=' + body.stream + ' key=' + Boolean(req.headers.authorization);
  setTimeout(() => {
    if (res.destroyed) return;
    json(res, 200, { model: body.model, message: { role: 'assistant', content: (a.text || '').replace('{INFO}', info) }, done: true, prompt_eval_count: 900, eval_count: 60 });
  }, a.wait || 0);
}

function anthropic(req, res, body) {
  // Anthropic's SDK has sent a key in either of these headers, depending on its version.
  const given = req.headers['x-api-key'] || String(req.headers.authorization || '').replace(/^Bearer /, '');
  if (given !== KEY) return json(res, 401, { type: 'error', error: { type: 'authentication_error', message: 'invalid x-api-key' } });
  const url = req.url.split('?')[0];
  if (req.method === 'GET' && url === '/v1/models') {
    const every = { supported: true }, effort = { supported: true, low: every, medium: every, high: every, xhigh: every, max: every };
    return json(res, 200, { data: [
      { type: 'model', id: 'claude-opus-5-5', display_name: 'Claude Opus 5.5', created_at: '2026-09-01T00:00:00Z', capabilities: { effort: effort } },
      { type: 'model', id: 'claude-haiku-5-5', display_name: 'Claude Haiku 5.5', created_at: '2026-08-01T00:00:00Z', capabilities: { effort: effort } },
      { type: 'model', id: 'claude-plain-1', display_name: 'Claude Plain', created_at: '2025-01-01T00:00:00Z', capabilities: { effort: { supported: false } } }
    ], has_more: false, first_id: 'claude-opus-5-5', last_id: 'claude-plain-1' });
  }
  if (url !== '/v1/messages') return json(res, 404, { type: 'error', error: { type: 'not_found_error', message: 'unknown endpoint' } });
  const system = Array.isArray(body.system) ? body.system.map(b => b.text).join('') : body.system;
  const turns = (body.messages || []).map(m => ({ role: m.role, text: typeof m.content === 'string' ? m.content : m.content.map(b => b.text).join('') }));
  const a = answer({ system: system, messages: turns });
  if (a.error) return json(res, 529, { type: 'error', error: { type: 'overloaded_error', message: a.error } });
  const info = 'model=' + body.model + ' effort=' + ((body.output_config && body.output_config.effort) || '-') + ' stream=' + body.stream +
    ' cache=' + (Array.isArray(body.system) && body.system[0].cache_control ? body.system[0].cache_control.type : '-') +
    ' thinking=' + (body.thinking ? body.thinking.type : '-') + ' fallbacks=' + (body.fallbacks || '-') + ' beta=' + (req.headers['anthropic-beta'] || '-');
  const text = a.refuse ? '' : (a.text || '').replace('{INFO}', info);
  const event = (name, data) => res.write('event: ' + name + '\ndata: ' + JSON.stringify(Object.assign({ type: name }, data)) + '\n\n');
  setTimeout(() => {
    if (res.destroyed) return;
    res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache' });
    event('message_start', { message: { id: 'msg_test', type: 'message', role: 'assistant', model: body.model, content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: 200, cache_read_input_tokens: 1000, cache_creation_input_tokens: 0, output_tokens: 1 } } });
    if (text) {
      event('content_block_start', { index: 0, content_block: { type: 'text', text: '' } });
      // In two pieces, as a real stream arrives, so the app is seen putting them back together.
      const half = Math.ceil(text.length / 2);
      event('content_block_delta', { index: 0, delta: { type: 'text_delta', text: text.slice(0, half) } });
      event('content_block_delta', { index: 0, delta: { type: 'text_delta', text: text.slice(half) } });
      event('content_block_stop', { index: 0 });
    }
    event('message_delta', { delta: { stop_reason: a.refuse ? 'refusal' : 'end_turn', stop_sequence: null }, usage: { output_tokens: 80 } });
    event('message_stop', {});
    res.end();
  }, a.wait || 0);
}

// One server per kind, each on its own port, so each is reached the way the real one would be.
function serve(port, handler, name) {
  return new Promise(resolve => {
    http.createServer((req, res) => {
      if (req.method === 'GET' && req.url === '/_seen') return json(res, 200, seen.filter(s => s.kind === name));
      let raw = '';
      req.on('data', c => { raw += c; });
      req.on('end', () => {
        let body = {};
        try { body = JSON.parse(raw || '{}'); } catch (e) { return json(res, 400, { error: 'body is not JSON' }); }
        seen.push({ kind: name, path: req.url, headers: Object.keys(req.headers), body: body });
        handler(req, res, body);
      });
    }).listen(port, '127.0.0.1', resolve);
  });
}

const base = Number(process.env.FAKE_LLM_PORT) || 4395;
Promise.all([serve(base, openai, 'openai'), serve(base + 1, ollama, 'ollama'), serve(base + 2, anthropic, 'anthropic')]).then(() => console.log('fake llm ready'));
