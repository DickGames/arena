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
