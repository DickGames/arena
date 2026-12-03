import test from 'node:test';
import assert from 'node:assert/strict';
import { connectMatch } from '../sdk/browser/match-v1.js';
test('standalone transport restores seat, resends unacknowledged input and finishes once', async () => {
  const sockets = [];
  globalThis.WebSocket = class {
    static OPEN = 1;
    readyState = 1;
    sent = [];
    constructor(url) {
      this.url = url;
      sockets.push(this);
    }
    send(x) {
      this.sent.push(JSON.parse(x));
    }
    close() {}
    receive(x) {
      this.onmessage({ data: JSON.stringify({ matchId: 'm', ...x }) });
    }
  };
  const context = {
    matchId: 'm',
    role: 0,
    ticket: 'one',
    wsUrl: 'wss://example.org/ws/m',
  };
  let finishes = 0;
  const client = connectMatch({
    context,
    refreshContext: async () => ({ ...context, ticket: 'two' }),
    onFinished: () => finishes++,
  });
  await Promise.resolve();
  const a = sockets[0];
  a.onopen();
  a.receive({ type: 'state', ack: 0, view: {} });
  assert.ok(client.sendInput('first'));
  assert.ok(client.sendInput('second'));
  a.onclose({ code: 4401 });
  await new Promise((r) => setTimeout(r, 500));
  const b = sockets[1];
  b.onopen();
  b.receive({ type: 'state', ack: 1, view: {} });
  assert.equal(b.sent[0].ticket, 'two');
  assert.deepEqual(b.sent.slice(1), [
    { type: 'input', seq: 2, payload: 'second' },
  ]);
  b.receive({ type: 'finished' });
  b.receive({ type: 'finished' });
  assert.equal(finishes, 1);
  client.dispose();
});
test('signals carry audience and observers cannot submit commands', async () => {
  let socket;
  globalThis.WebSocket = class {
    static OPEN = 1;
    readyState = 1;
    sent = [];
    constructor() {
      socket = this;
    }
    send(x) {
      this.sent.push(JSON.parse(x));
    }
    close() {}
  };
  for (const spectator of [false, true]) {
    const context = {
      matchId: 'm',
      role: 0,
      ticket: 'one',
      wsUrl: 'wss://example.org/ws/m',
      spectator,
    };
    const client = connectMatch({ context });
    await Promise.resolve();
    socket.onopen();
    socket.onmessage({
      data: JSON.stringify({ type: 'state', matchId: 'm', ack: 0, view: {} }),
    });
    assert.equal(client.signal('help', true), !spectator);
    assert.equal(client.react('👍'), !spectator);
    if (spectator) assert.equal(client.sendInput({}), false);
    assert.deepEqual(
      socket.sent.slice(1),
      spectator
        ? []
        : [
            { type: 'signal', signal: 'help', teamOnly: true },
            { type: 'reaction', emoji: '👍', teamOnly: false },
          ],
    );
    client.dispose();
  }
});
import { readFileSync } from 'node:fs';
import { WireCodec, PROTOBUF, JSON_PROTOCOL } from '../sdk/browser/match-v1.js';
test('typed protoc fixture preserves limits and reuses round state', () => {
  const load = (name) =>
    readFileSync(
      new URL('../sdk/wire/' + name, import.meta.url),
      'utf8',
    ).trim();
  const bytes = Buffer.from(load('state.hex'), 'hex');
  const max = 2n ** 64n - 1n;
  const value = {
    type: 'state',
    matchId: 'm',
    tick: max,
    ack: 0,
    view: {
      low: -(2n ** 63n),
      high: max,
      speed: 1.25,
      cells: [null, 0, 300],
      label: null,
      ready: false,
      scores: [0, 1],
    },
  };
  const tx = new WireCodec(),
    rx = new WireCodec();
  const hello = {
    type: 'schema',
    matchId: 'm',
    release: 'r',
    wireSchema: JSON.parse(load('fixture.json')),
  };
  assert.deepEqual(rx.decode(tx.encode(hello)), hello);
  assert.deepEqual(rx.decode(bytes), value);
  assert.deepEqual(Buffer.from(tx.encode(value)), bytes);
  const motion = tx.encode(value);
  assert.ok(motion.length < bytes.length);
  assert.deepEqual(rx.decode(motion), value);
  assert.throws(() => new WireCodec().decode(bytes));
  assert.throws(() => rx.decode(bytes.subarray(0, -1)));
  assert.throws(() =>
    tx.encode({
      type: 'input',
      payload: { choice: Number.MAX_SAFE_INTEGER + 1 },
    }),
  );
});
test('offers Protobuf first and retries a legacy endpoint without subprotocols', async () => {
  const sockets = [];
  globalThis.WebSocket = class {
    static OPEN = 1;
    readyState = 1;
    constructor(url, protocols) {
      this.protocols = protocols;
      sockets.push(this);
    }
    send(x) {
      this.sent = x;
    }
    close() {}
  };
  const context = {
    matchId: 'm',
    role: 0,
    ticket: 'one',
    wsUrl: 'wss://example.org/ws/m',
  };
  const client = connectMatch({ context });
  await Promise.resolve();
  assert.deepEqual(sockets[0].protocols, [PROTOBUF, JSON_PROTOCOL]);
  sockets[0].onclose({ code: 1006 });
  await new Promise((r) => setTimeout(r, 500));
  assert.equal(sockets[1].protocols, undefined);
  sockets[1].onopen();
  assert.equal(JSON.parse(sockets[1].sent).type, 'auth');
  client.dispose();
});
import { gameProto } from '../cli/match.mjs';
test('native schema generation preserves optional, nested and packed fields', () => {
  const schema = JSON.parse(
    readFileSync(new URL('../sdk/wire/fixture.json', import.meta.url), 'utf8'),
  );
  const source = gameProto(schema);
  assert.match(source, /optional sint64 low = 1;/);
  assert.match(source, /repeated ArenaNullable_uint32 values = 1;/);
  assert.match(source, /optional ArenaList_uint32 scores = 2;/);
  assert.throws(() =>
    gameProto({ ...schema, View: { a: [1, 'bool'], b: [1, 'bool'] } }),
  );
});
