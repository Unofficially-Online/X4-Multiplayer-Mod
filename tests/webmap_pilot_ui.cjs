// Run with node --test tests/webmap_pilot_ui.cjs. No browser, HTTP server or game data.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');

const page = readFileSync(join(__dirname, '../src/lockstep/webmap/ui.html'), 'utf8');
const script = page.match(/<script>([\s\S]*?)<\/script>/)[1];

function loadPage() {
  const elements = {};
  const context = {
    __X4_WEBMAP_CONFIG_JSON__: {},
    requestAnimationFrame() {},
    window: { innerWidth: 1200, innerHeight: 800, addEventListener() {} },
    document: {
      querySelectorAll: () => [],
      getElementById: id => elements[id] ??= {
        style: {}, classList: { add() {}, remove() {}, contains(name) { return name === 'open'; } },
        getContext: () => ({ setTransform() {} }),
        addEventListener(name, fn) { this[name] = fn; },
      },
    },
  };
  // Expose the page's actual renderers and stop before polling begins.
  vm.runInNewContext(script.replace('fetchMap(true).then(fetchLive);',
    'globalThis.ui = {state, renderPlayersTab, updateTooltip, playerMarker, fetchLive, factionColor}; return;'), context);
  return { elements, context, ui: context.ui };
}

function render(pilot) {
  const { elements, ui } = loadPage();
  const a = { slot: 1, name: 'Alpha', ship_code: 'ABC-001', x: 42000, z: -9000, docked: true, ...pilot };
  ui.state.live = { players: [a, { slot: 2, name: 'Bravo', online: true, speed: 0 }] };
  ui.renderPlayersTab();
  ui.state.hoverItem = { type: 'player', data: a };
  ui.updateTooltip();
  elements.searchInput.value = 'alpha';
  elements.searchInput.input();
  const [, card, peer] = elements['tab-players'].innerHTML.split('<div class="player-card');
  assert.match(peer, /Speed: 0 m\/s/);
  assert.doesNotMatch(peer, /On foot|Ship sector/);
  return { card, tip: elements.tooltip.innerHTML, search: elements.searchResults.innerHTML,
    galaxy: ui.playerMarker(a, false), sector: ui.playerMarker(a, true) };
}

test('walking keeps the marker and all coordinates explicitly attached to the ship', () => {
  const { card, tip, search, galaxy, sector } = render({ pilot_location: 'station', speed: 87 });
  assert.match(card, /On foot · On station/);
  assert.match(card, /Locate ship/);
  assert.match(tip, /Ship coords.*42km, -9km/);
  assert.doesNotMatch(card + tip, /Speed|87 m\/s/);
  for (const label of [search, galaxy, sector]) assert.match(label, /Alpha · Ship ABC-001/);
});

test('aboard, pending and unknown are distinct from a docked pilot with no speed sample', () => {
  assert.match(render({ pilot_location: 'ship_interior' }).tip, /On foot · Aboard ship/);
  assert.match(render({ pilot_location: 'unseated' }).card, /Out of seat · Location pending/);
  assert.match(render({ pilot_location: 'unknown' }).card, /Pilot location unknown/);
  assert.match(render({ pilot_location: 'occupied', speed: null }).card, /Status: Docked .*Speed: —/);
});

test('legacy walking and speed reports remain readable', () => {
  assert.match(render({ on_foot: true }).card, /On foot/);
  const { card, galaxy } = render({ speed: 28, docked: false });
  assert.match(card, /Flying .*Speed: 28 m\/s/);
  assert.equal(galaxy, 'Alpha');
});

test('a company of its own has its player\'s colour, the one company of a co-op game its own', async () => {
  const { context, ui } = loadPage();
  ui.state.palette = { player: { color: '#22c55e' }, x4lan_player2: { color: '#06b6d4' } };
  const live = mode => ({ server: { mode }, player_ships: [], players: [
    { slot: 1, faction: 'player', color: '#bef500' }, { slot: 2, faction: 'x4lan_player2', color: '#be6e28' }] });
  context.fetch = async () => ({ ok: true, json: async () => live('factions') });
  await ui.fetchLive();
  assert.deepEqual([ui.factionColor('player'), ui.factionColor('x4lan_player2')], ['#bef500', '#be6e28']);
  context.fetch = async () => ({ ok: true, json: async () => live('coop') });
  await ui.fetchLive();
  assert.deepEqual([ui.factionColor('player'), ui.factionColor('x4lan_player2')], ['#22c55e', '#06b6d4']);
});

test('a removed pilot leaves search, fleet and follow even if an older poll arrives late', async () => {
  const { elements, context, ui } = loadPage();
  const pilot = { slot: 2, name: 'Bravo', sector_name: 'Argon Prime' };
  const old = { players: [pilot], player_ships: [{ slot: 2, sector_id: 'A' }] };
  ui.state.live = old;
  ui.state.map = old;
  ui.state.followSlot = 2;
  elements.searchInput.value = 'bravo';
  elements.searchInput.input();
  assert.match(elements.searchResults.innerHTML, /Bravo/);

  let finish;
  context.fetch = () => new Promise(resolve => { finish = resolve; });
  const slow = ui.fetchLive();
  context.fetch = async () => ({ ok: true, json: async () => ({ players: [], player_ships: [] }) });
  await ui.fetchLive();
  finish({ ok: true, json: async () => old });
  await slow;
  assert.equal(ui.state.followSlot, null);
  assert.equal(ui.state.playerShipsBySector.size, 0);
  assert.equal(elements.searchResults._hits.length, 0);
  assert.doesNotMatch(elements.searchResults.innerHTML + elements['tab-players'].innerHTML, /Bravo|Argon Prime/);
});
