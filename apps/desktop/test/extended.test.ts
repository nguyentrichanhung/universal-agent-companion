import { readFileSync } from 'node:fs';
import { afterEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import packView from '../../../fixtures/golden/pack-view.test-pack.json';
import type { UiSnapshot } from '@u2ac/character-engine';
import { weatherEffect } from '@u2ac/character-engine';
import type { BubbleAck, CitySearch, Prefs } from '../src/ipc';
import { mountNotebook, notebookApi, type NotebookView } from '../src/notebook';
import { canPlayVoice, createVoicePlayer } from '../src/voice';
import { renderWeather } from '../src/weather-effects';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
afterEach(() => { vi.resetAllMocks(); vi.useRealTimers(); vi.unstubAllGlobals(); });

function audioStub() {
  const audio = Object.assign(new EventTarget(), {
    src: '', volume: 1, load: vi.fn(), pause: vi.fn(), play: vi.fn(async () => {}),
    removeAttribute() { this.src = ''; },
  });
  return { audio, player: (log = vi.fn()) => createVoicePlayer(audio as unknown as HTMLAudioElement, log) };
}

it('voice_stops_on_every_suppression', () => {
  const { audio, player } = audioStub();
  const voice = player();
  const live = { voice: true, silent: false, visible: true, clickThrough: false, state: 'idle', source: 'live' } as const;
  expect(canPlayVoice(live)).toBe(true);
  voice.start('first.mp3', 60);
  expect(audio.volume).toBe(0.60);
  expect(audio.play).toHaveBeenCalledTimes(1);
  voice.start('replacement.mp3', 60);
  expect(audio.pause).toHaveBeenCalled();
  expect(audio.src).toBe('replacement.mp3');
  voice.setVolume(35);
  expect(audio.volume).toBe(.35);
  for (const overrides of [{ silent: true }, { voice: false }, { visible: false }, { clickThrough: true },
    { state: 'waiting' }, { state: 'error' }, { state: 'disconnected' }, { source: 'demo' }, { source: 'preview' }] as const) {
    expect(canPlayVoice({ ...live, ...overrides })).toBe(false);
  }
  voice.stop();
  expect(audio.src).toBe('');
});

it('stale_play_settlement_never_resumes_or_logs_twice', async () => {
  const old = Promise.withResolvers<void>();
  const { audio, player } = audioStub();
  const log = vi.fn();
  const voice = player(log);
  audio.play.mockReturnValueOnce(old.promise);
  voice.start('old.mp3', 60);
  voice.stop();
  const newUrl = 'new.mp3';
  voice.start(newUrl, 60);
  old.reject(new Error());
  await Promise.resolve();
  expect(audio.src).toBe(newUrl);
  expect(log).not.toHaveBeenCalled();
  audio.play.mockRejectedValueOnce(new Error());
  voice.start('failed.mp3', 60);
  await Promise.resolve();
  expect(log).toHaveBeenCalledTimes(1);
  expect(audio.src).toBe('');
  voice.start('ignored.mp3', 60);
  expect(audio.play).toHaveBeenCalledTimes(3);
});

class NodeStub {
  children: NodeStub[] = [];
  style = { opacity: '', setProperty: vi.fn() };
  textContent = ''; value = ''; className = ''; checked = false; disabled = false; type = '';
  attributes = new Map<string, string>();
  handlers = new Map<string, (event: { preventDefault(): void }) => void>();
  constructor(public tag: string, public ownerDocument: DocumentStub) {}
  append(...nodes: NodeStub[]) { this.children.push(...nodes); }
  replaceChildren(...nodes: NodeStub[]) { this.children = nodes; }
  setAttribute(key: string, value: string) { this.attributes.set(key, value); }
  getAttribute(key: string) { return this.attributes.get(key) ?? null; }
  addEventListener(name: string, callback: (event: { preventDefault(): void }) => void) { this.handlers.set(name, callback); }
  fire(name: string) { this.handlers.get(name)?.({ preventDefault() {} }); }
  get childElementCount() { return this.children.length; }
  all(): NodeStub[] { return [this, ...this.children.flatMap(node => node.all())]; }
  contains(node: NodeStub | null) { return node !== null && this.all().includes(node); }
}
class DocumentStub extends EventTarget {
  activeElement = null;
  createElement(tag: string) { return new NodeStub(tag, this); }
}

it('notebook_uses_shared_consent_and_rejects_stale_candidates', async () => {
  const flags = { weather: false, voice: false, prompt_topics: false, shell_kinds: false };
  let prefs: Prefs = { features: flags, feature_consents: flags, voice_volume: 60, weather_city: null,
    click_through: false, reduced_motion: false, docked: null, scale: 1, keyboard_mode: false, speech_mode: 'chatty', speech_address: null };
  const view = { growth: { nickname: '', level: 1 }, display_name: 'Rose', week: { week: '', days: [] } } as unknown as NotebookView;
  let emitPrefs: (payload: Prefs) => void = () => {};
  vi.mocked(listen).mockImplementation(async (event, callback) => {
    if (event === 'u2ac://prefs') emitPrefs = payload => callback({ payload } as never);
    return () => {};
  });
  const searches = Array.from({ length: 3 }, () => Promise.withResolvers<CitySearch>());
  let searchCount = 0;
  vi.mocked(invoke).mockImplementation(async cmd => {
    if (cmd === 'get_prefs' || cmd === 'set_extended_feature' || cmd === 'select_weather_city') return prefs;
    if (cmd === 'get_growth_notebook') return view;
    if (cmd === 'search_weather_city') return searches[searchCount++].promise;
  });
  const root = new DocumentStub().createElement('main');
  const findText = (text: string) => root.all().find(n => n.textContent.trim() === text);
  const dispose = mountNotebook(root as unknown as HTMLElement, notebookApi);
  const setWeather = (on: boolean) => {
    prefs = { ...prefs, features: { ...flags, weather: on }, feature_consents: { ...flags, weather: true } };
    emitPrefs(prefs);
  };
  const candidate = (search_id: number, name: string) => ({ search_id, candidates: [{ city: { name, latitude: 0, longitude: 0 }, admin1: 'Vùng', country: 'VN' }] });
  try {
    await vi.waitFor(() => expect(findText('Rose')).toBeDefined());
    findText('Cài đặt')!.fire('click');
    const weatherCheckbox = findText('Thời tiết')!.children[0];
    weatherCheckbox.checked = true;
    weatherCheckbox.fire('change');
    expect(invoke).toHaveBeenCalledWith('set_extended_feature', { feature: 'weather', enabled: true });
    await vi.waitFor(() => expect(weatherCheckbox.checked).toBe(false));
    await vi.waitFor(() => expect(weatherCheckbox.disabled).toBe(false));
    setWeather(true);
    const city = findText('Thành phố')!.children[0];
    const form = root.all().find(n => n.tag === 'form' && n.contains(city))!;
    city.value = 'Hà Nội'; city.fire('input');
    expect(searchCount).toBe(0);
    form.fire('submit'); expect(searchCount).toBe(1);
    form.fire('submit'); expect(searchCount).toBe(2);
    searches[1].resolve(candidate(2, 'Hà Nội'));
    searches[0].resolve(candidate(1, 'Cũ'));
    await vi.waitFor(() => expect(findText('Hà Nội · Vùng · VN')).toBeDefined());
    expect(findText('Cũ · Vùng · VN')).toBeUndefined();
    findText('Hà Nội · Vùng · VN')!.fire('click');
    expect(invoke).toHaveBeenCalledWith('select_weather_city', { searchId: 2, index: 0 });
    await vi.waitFor(() => expect(city.disabled).toBe(false));
    city.value = 'Mới'; form.fire('submit');
    setWeather(false);
    searches[2].resolve(candidate(3, 'Mới'));
    await Promise.resolve(); await Promise.resolve();
    expect(findText('Mới · Vùng · VN')).toBeUndefined();
    expect(city.disabled).toBe(true);
  } finally { dispose(); }
});

it('weather_layer_is_clipped_and_cleared', () => {
  const doc = new DocumentStub();
  const layer = doc.createElement('div');
  const badge = doc.createElement('span');
  const render = (kind: 'rain' | 'cold', state: 'idle' | 'terminal' | 'waiting', reduced = false, visible = true) =>
    renderWeather(layer as unknown as HTMLElement, kind, weatherEffect(kind, state, reduced, visible));
  render('rain', 'idle'); expect(layer.childElementCount).toBe(40);
  render('rain', 'terminal'); expect(layer.childElementCount).toBe(20);
  for (const [state, reduced, visible] of [['waiting', false, true], ['idle', true, true], ['idle', false, false]] as const) {
    render('rain', 'idle'); render('rain', state, reduced, visible);
    expect(layer.childElementCount).toBe(0);
  }
  for (const [state, opacity] of [['idle', '0.18'], ['terminal', '0.09']] as const) {
    render('cold', state);
    expect(layer.childElementCount).toBe(1);
    expect(layer.children[0]).toMatchObject({ className: 'weather-frost', style: { opacity } });
  }
  render('cold', 'waiting'); expect(layer.childElementCount).toBe(0);
  expect(layer.contains(badge)).toBe(false);
  const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
  expect(read('../overlay.html')).toMatch(/id="weather-effects"[^>]*><\/div>[\s\S]*id="badge"/);
  expect(read('../src/style.css')).toMatch(/#weather-effects\s*\{[^}]*overflow: hidden;[^}]*pointer-events: none;/);
  expect(read('../src/style.css').match(/\.weather-frost\s*\{([^}]*)\}/)?.[1]).not.toMatch(/animation:/);
  const csp: string = JSON.parse(read('../src-tauri/tauri.conf.json')).app.security.csp;
  expect(csp.split('; ')).toEqual(["default-src 'self'", "img-src 'self' asset: http://asset.localhost", "media-src 'self' asset: http://asset.localhost"]);
});

async function voiceOverlay(show: (voiced: boolean) => BubbleAck | Promise<BubbleAck> =
  voiced => ({ displayed: true, voiceAuthorized: voiced })) {
  vi.resetModules();
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 11, 7, 12));
  const { audio } = audioStub();
  vi.stubGlobal('Audio', function () { return audio; });
  class ImageStub {
    hidden = true; src = ''; className = '';
    style = { setProperty() {} };
    async decode() {}
    getAttribute() { return this.src; }
  }
  const images = [new ImageStub(), new ImageStub()];
  const handlers = new Map<string, () => void>();
  const doc = new DocumentStub();
  const weatherLayer = doc.createElement('div');
  const other = { hidden: true, dataset: {}, setAttribute() {}, replaceChildren() {} };
  const document = Object.assign(doc, {
    hidden: false, querySelector: (selector: string) => selector === '#weather-effects' ? weatherLayer : other,
    querySelectorAll: () => images, addEventListener: (name: string, handler: () => void) => handlers.set(name, handler),
    documentElement: { classList: { toggle() {} }, dataset: {}, style: { setProperty() {} } },
  });
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('document', document);
  const flags = { voice: true, weather: false, prompt_topics: false, shell_kinds: false };
  let prefs: Prefs = { features: flags, feature_consents: { ...flags, weather: true, prompt_topics: true },
    voice_volume: 60, weather_city: null, reduced_motion: true, scale: 1, docked: null, keyboard_mode: false,
    speech_mode: 'chatty', speech_address: 'anh', click_through: false };
  let snapshot: UiSnapshot = {
    schema_version: '1.0', seq: 1, state: 'idle', active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  const pack = { ...packView, poses: { speech: { asset_url: 'speech.png', animation: 'none' } }, dialogue: { schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] }, lines: {
    'menu.feed': [{ text: 'Cảm ơn!', pose: 'speech', audio: { anh: 'asset://voice-a.mp3', chị: 'asset://voice-b.mp3' } }],
    'keyword.thanks': [{ text: 'Em vui lắm!' }],
    'weather.rain': [{ text: 'Trời đang mưa!' }],
  } } };
  const events = new Map<string, (payload: unknown) => void>();
  vi.mocked(listen).mockImplementation(async (event, handler) => {
    events.set(event, payload => handler({ payload } as never));
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd, args) => {
    if (cmd === 'get_prefs') return prefs;
    if (cmd === 'get_pack_view') return pack;
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_weather') return { kind: null, visible: true };
    if (cmd === 'get_user_idle_ms') return 'unknown';
    if (cmd === 'show_bubble') return show(typeof args?.voiceId === 'number');
  });
  const { PoseDirector } = await import('@u2ac/character-engine');
  const react = vi.spyOn(PoseDirector.prototype, 'reactToSpeech');
  await import('../src/overlay');
  await vi.advanceTimersByTimeAsync(0);
  const emit = (event: string, payload: unknown) => events.get(event)?.(payload);
  return {
    audio, emit, pack, react, weatherLayer,
    show: () => emit('u2ac://pose-menu', 'feed'),
    lastShow: () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'show_bubble').at(-1)?.[1],
    prefs(next: Partial<Prefs>) { prefs = { ...prefs, ...next }; emit('u2ac://prefs', prefs); },
    features(next: Partial<Prefs['features']>) { this.prefs({ features: { ...prefs.features, ...next } }); },
    update(next: Partial<UiSnapshot>) { snapshot = { ...snapshot, ...next, seq: snapshot.seq + 1 }; emit('u2ac://snapshot', snapshot); },
    hidePage() { document.hidden = true; handlers.get('visibilitychange')?.(); },
  };
}

it('accepts text-only acknowledgement for a stale voiced request without starting audio', async () => {
  const overlay = await voiceOverlay(() => ({ displayed: true, voiceAuthorized: false }));
  overlay.show();
  await vi.advanceTimersByTimeAsync(0);
  expect(overlay.lastShow()).toMatchObject({ text: 'Cảm ơn!', voiceId: expect.any(Number), audioUrl: 'asset://voice-a.mp3' });
  expect(overlay.react).toHaveBeenCalledExactlyOnceWith('speech', expect.any(Number));
  expect(overlay.audio.play).not.toHaveBeenCalled();
});

it('starts only on acknowledgement; the native lifetime stops the matching audio, not its replacement', async () => {
  const first = Promise.withResolvers<BubbleAck>();
  let calls = 0;
  const shown = { displayed: true, voiceAuthorized: true };
  const overlay = await voiceOverlay(() => ++calls === 1 ? first.promise : shown);
  overlay.show();
  expect(overlay.audio.play).not.toHaveBeenCalled();
  const firstId = overlay.lastShow()?.voiceId;
  expect(overlay.lastShow()).toMatchObject({
    text: 'Cảm ơn!', durationMs: expect.any(Number), voiceId: expect.any(Number), audioUrl: 'asset://voice-a.mp3',
  });
  // A native timeout/hide can get to main before the original command acknowledgement.
  overlay.emit('u2ac://bubble-hidden', firstId);
  first.resolve(shown);
  await vi.advanceTimersByTimeAsync(0);
  expect(overlay.audio.play).not.toHaveBeenCalled();
  overlay.show();
  await vi.advanceTimersByTimeAsync(0);
  expect(overlay.audio.src).toBe('asset://voice-a.mp3');
  expect(overlay.audio.volume).toBe(.60);
  overlay.prefs({ voice_volume: 40 });
  expect(overlay.audio.volume).toBe(.40);
  overlay.emit('u2ac://bubble-hidden', firstId);
  expect(overlay.audio.src).toBe('asset://voice-a.mp3');
  overlay.emit('u2ac://bubble-hidden', overlay.lastShow()?.voiceId);
  expect(overlay.audio.src).toBe('');
});

it.each(['silent', 'off', 'rust-hide', 'page-hide', 'click-through', 'attention', 'preview', 'pack'] as const)(
  'stops acknowledged audio on %s', async reason => {
    const overlay = await voiceOverlay();
    overlay.show();
    await vi.advanceTimersByTimeAsync(0);
    expect(overlay.audio.play).toHaveBeenCalledTimes(1);
    switch (reason) {
      case 'silent': overlay.prefs({ speech_mode: 'silent' }); break;
      case 'off': overlay.features({ voice: false }); break;
      case 'rust-hide': overlay.emit('u2ac://weather', { kind: null, visible: false }); break;
      case 'page-hide': overlay.hidePage(); break;
      case 'click-through': overlay.prefs({ click_through: true }); break;
      case 'attention': overlay.update({ state: 'waiting' }); break;
      case 'preview': overlay.update({ source: 'preview' }); break;
      case 'pack': overlay.emit('u2ac://pack', { ...overlay.pack }); break;
    }
    expect(overlay.audio.src).toBe('');
    overlay.show();
    await vi.advanceTimersByTimeAsync(0);
    if (reason !== 'pack') expect(overlay.audio.play).toHaveBeenCalledTimes(1);
  },
);

it('consumes disabled keyword cues and renders weather only while eligible', async () => {
  const overlay = await voiceOverlay();
  const context = { keyword_cue: { event_id: 'one', ids: ['thanks'] as ['thanks'] } };
  overlay.update({ context });
  overlay.features({ prompt_topics: true, weather: true });
  overlay.update({ context });
  expect(overlay.lastShow()).toBeUndefined();
  overlay.update({ context: { keyword_cue: { ...context.keyword_cue, event_id: 'two' } } });
  await vi.advanceTimersByTimeAsync(0);
  expect(overlay.lastShow()?.text).toBe('Em vui lắm!');
  overlay.prefs({ reduced_motion: false });
  overlay.emit('u2ac://weather', { kind: 'rain', visible: true });
  expect(overlay.weatherLayer.childElementCount).toBe(40);
  overlay.update({ state: 'terminal' });
  expect(overlay.weatherLayer.childElementCount).toBe(20);
  overlay.features({ weather: false });
  expect(overlay.weatherLayer.childElementCount).toBe(0);
});
