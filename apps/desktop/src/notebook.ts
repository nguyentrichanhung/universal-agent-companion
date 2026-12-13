import { followTheme } from './theme';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { CitySearch, Feature, Prefs } from './ipc';
import { listenGrowth, type GrowthSummary } from './growth-ipc';
import type { Game, GameResult, Grade } from './games/rules';
import { mountGamePanel } from './games/panel';
import './notebook.css';

void followTheme();

export interface NotebookView {
  growth: GrowthSummary; display_name: string; title: string | null; portrait_url: string | null; companion_ms: number;
  week: { week: string; days: string[]; rewarded1: boolean; rewarded3: boolean; rewarded7: boolean };
  quests: { day: string; slots: { id: string; label: string; target: number; progress: number; claimed: boolean }[] };
  achievements: { id: string; title: string; description: string; unlocked_at_ms: number | null }[];
  journal: { at_ms: number; text: string }[]; recovered: boolean; rewarded_rounds_left: number;
  memory_faces: { id: string; url: string }[]; reduced_motion: boolean;
}
export const notebookApi = {
  get: () => invoke<NotebookView>('get_growth_notebook'),
  takeTab: () => invoke<string | null>('take_notebook_tab'),
  signin: () => invoke<void>('signin'),
  claimQuest: (args: { day: string; id: string }) => invoke<void>('claim_quest', args),
  setNickname: (nickname: string) => invoke<void>('set_growth_nickname', { nickname }),
  gameStart: (game: Game) => invoke<string>('game_start', { game }),
  gameResult: (roundId: string, result: GameResult) => invoke<{ grade: Grade; rewarded: boolean }>('game_result', { roundId, result }),
  exportCode: () => invoke<string>('export'),
  previewImport: (code: string) => invoke<{ token: string; level: number; achievement_count: number; first_seen: number }>('preview_growth_import', { code }),
  importCode: (args: { token: string }) => invoke<void>('import', args),
  prefs: () => invoke<Prefs>('get_prefs'),
  setFeature: (feature: Feature, enabled: boolean) => invoke<Prefs>('set_extended_feature', { feature, enabled }),
  searchCity: (name: string) => invoke<CitySearch>('search_weather_city', { name }),
  selectCity: (searchId: number, index: number) => invoke<Prefs>('select_weather_city', { searchId, index }),
  setVolume: (volume: number) => invoke<Prefs>('set_voice_volume', { volume }),
  reset: () => invoke<void>('reset'),
};

export function mountNotebook(root: HTMLElement, api: typeof notebookApi, mountGames?: (root: HTMLElement, view: NotebookView) => () => void): () => void {
  const doc = root.ownerDocument;
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, text?: string) => { const node = doc.createElement(tag); if (text !== undefined) node.textContent = text; return node; };
  const status = el('p'); status.setAttribute('role', 'status');
  const tabs = el('div'); tabs.setAttribute('role', 'tablist'); tabs.setAttribute('aria-label', 'Sổ tay');
  const panel = el('section'); panel.setAttribute('role', 'tabpanel'); panel.id = 'notebook-panel';
  root.replaceChildren(tabs, status, panel);
  const labels = ['Tổng quan', 'Nhiệm vụ', 'Thành tựu', 'Nhật ký', 'Trò chơi', 'Cài đặt'];
  let selected = 0, view: NotebookView | undefined, revision = 0, disposed = false;
  let disposeGames: (() => void) | undefined, gamesKey = '', packPending = false;
  const extended = extendedSettings(el, api, () => disposed);
  let achievementFocus = '';
  let rewardText: HTMLElement | undefined;
  const buttons = labels.map((label, i) => {
    const b = el('button', label); b.type = 'button'; b.id = `tab-${i}`; b.setAttribute('role', 'tab'); b.setAttribute('aria-controls', panel.id);
    b.addEventListener('click', () => select(i));
    b.addEventListener('keydown', event => { if (event.key === 'ArrowRight' || event.key === 'ArrowLeft') { event.preventDefault(); const next = (i + (event.key === 'ArrowRight' ? 1 : -1) + labels.length) % labels.length; select(next); buttons[next].focus(); } });
    tabs.append(b); return b;
  });
  function select(i: number) { if (selected === 5 && i !== 5) extended.clearSearch(); if (selected === 4 && i !== 4) { disposeGames?.(); disposeGames = undefined; } selected = i; buttons.forEach((b, n) => { b.setAttribute('aria-selected', String(n === i)); b.tabIndex = n === i ? 0 : -1; }); panel.setAttribute('aria-labelledby', `tab-${i}`); render(); }
  const action = (label: string, fn: () => Promise<unknown>, reload = true) => { const b = el('button', label); b.type = 'button'; b.addEventListener('click', () => { void fn().then(() => reload ? refresh() : undefined).catch(() => { status.textContent = 'Không thể hoàn tất thao tác.'; }); }); return b; };
  function render() {
    if (!view || disposed) return;
    const v = view;
    if (selected === 4 && disposeGames) {
      const key = JSON.stringify([v.memory_faces, v.reduced_motion]);
      if (key === gamesKey) { if (rewardText) rewardText.textContent = `Lượt có thưởng còn lại: ${v.rewarded_rounds_left}`; return; }
      disposeGames(); disposeGames = undefined;
    }
    const active = doc.activeElement;
    const focusKey = active && panel.contains(active) ? active.getAttribute('data-focus-key') : null;
    panel.replaceChildren();
    const heading = el('h1', labels[selected]); panel.append(heading);
    if (selected === 0) {
      if (v.portrait_url) { const img = el('img'); img.src = v.portrait_url; img.alt = v.display_name; img.className = 'portrait'; img.addEventListener('error', () => img.replaceWith(el('p', 'Không có ảnh nhân vật'))); panel.append(img); }
      else panel.append(el('p', 'Không có ảnh nhân vật'));
      panel.append(el('h2', v.growth.nickname || v.display_name), el('p', `Cấp ${v.growth.level}${v.title ? ` · ${v.title}` : ''}`), el('p', `Thời gian ở cùng: ${Math.floor(v.companion_ms / 3600000)} giờ`));
      for (const [label, value, max] of [['Tâm trạng', v.growth.mood, 100], ['Độ thân', v.growth.affinity, 10000], ['Độ no', v.growth.satiety, 100]] as const) {
        const rounded = Math.round(value);
        const row = el('div'); const meter = el('meter'); meter.min = 0; meter.max = max; meter.value = rounded; meter.setAttribute('aria-label', label); meter.setAttribute('aria-valuenow', String(rounded)); row.append(el('span', `${label}: ${rounded} / ${max} `), meter); panel.append(row);
      }
      panel.append(el('h2', `Điểm danh tuần ${v.week.week}`)); const week = el('div'); week.className = 'week';
      const start = new Date(`${v.week.week}T12:00:00`);
      for (let i = 0; i < 7; i++) { const date = new Date(start); date.setDate(date.getDate() + i); const key = Number.isNaN(date.getTime()) ? '' : `${date.getFullYear()}-${String(date.getMonth()+1).padStart(2,'0')}-${String(date.getDate()).padStart(2,'0')}`; week.append(el('span', `${['T2','T3','T4','T5','T6','T7','CN'][i]} ${key} · ${v.week.days.includes(key) ? 'Đã điểm danh' : 'Chưa điểm danh'}`)); }
      const signin = action('Điểm danh', () => api.signin()); signin.setAttribute('data-focus-key', 'signin');
      panel.append(week, el('p', `Mốc 1 / 3 / 7: ${[v.week.rewarded1,v.week.rewarded3,v.week.rewarded7].map(x => x ? 'Đã nhận' : 'Chưa nhận').join(' · ')}`), signin);
    } else if (selected === 1) {
      for (const q of v.quests.slots) { const row = el('div'); row.append(el('h2', q.label), el('p', `${q.progress}/${q.target}`)); const b = action(q.claimed ? 'Đã nhận' : 'Nhận thưởng', () => api.claimQuest({ day: v.quests.day, id: q.id })); b.setAttribute('data-focus-key', `quest:${q.id}`); b.disabled = q.claimed || q.progress < q.target; row.append(b); panel.append(row); }
    } else if (selected === 2) {
      const grid = el('div'); grid.className = 'grid'; grid.setAttribute('role', 'grid'); const cards: HTMLButtonElement[] = []; let gridRow = el('div');
      if (!v.achievements.some(a => a.id === achievementFocus)) achievementFocus = v.achievements[0]?.id ?? '';
      for (const a of v.achievements) { const card = el('button'); card.type = 'button'; card.className = a.unlocked_at_ms === null ? 'locked' : ''; card.setAttribute('role', 'gridcell'); card.setAttribute('data-focus-key', `achievement:${a.id}`); card.tabIndex = a.id === achievementFocus ? 0 : -1;
        card.addEventListener('focus', () => { achievementFocus = a.id; cards.forEach(c => c.tabIndex = c === card ? 0 : -1); });
        const icon = doc.createElementNS('http://www.w3.org/2000/svg', 'svg'); icon.setAttribute('viewBox', '0 0 24 24'); icon.setAttribute('aria-hidden', 'true'); const circle = doc.createElementNS('http://www.w3.org/2000/svg', 'circle'); circle.setAttribute('cx','12'); circle.setAttribute('cy','12'); circle.setAttribute('r','9'); icon.append(circle);
        card.append(icon, el('strong', a.title), el('span', a.description), el('span', a.unlocked_at_ms === null ? 'Chưa mở khóa' : 'Đã mở khóa'));
        card.addEventListener('keydown', e => { const delta = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowDown' ? 3 : e.key === 'ArrowUp' ? -3 : 0; if (delta) { e.preventDefault(); const target = Math.max(0, Math.min(cards.length - 1, cards.indexOf(card) + delta)); cards.forEach((c, i) => c.tabIndex = i === target ? 0 : -1); cards[target].focus(); } }); if (cards.length % 3 === 0) { gridRow = el('div'); gridRow.setAttribute('role', 'row'); grid.append(gridRow); } cards.push(card); gridRow.append(card); } panel.append(grid);
    } else if (selected === 3) { if (v.recovered) panel.append(el('p', 'Dữ liệu đã được khôi phục sau sự cố.')); const list = el('ol'); [...v.journal].sort((a,b) => b.at_ms-a.at_ms).slice(0,12).forEach(entry => list.append(el('li', `${new Date(entry.at_ms).toLocaleString('vi-VN')} · ${entry.text}`))); panel.append(list);
    } else if (selected === 4) { rewardText = el('p', `Lượt có thưởng còn lại: ${v.rewarded_rounds_left}`); panel.append(rewardText); const gameRoot = el('div'); panel.append(gameRoot); if (packPending) gameRoot.textContent = 'Đang tải gói nhân vật…'; else if (mountGames) { gamesKey = JSON.stringify([v.memory_faces, v.reduced_motion]); disposeGames = mountGames(gameRoot, v); } else gameRoot.textContent = 'Trò chơi chưa khả dụng.';
    } else {
      const form = el('form'); const label = el('label', 'Tên riêng '); const input = el('input'); input.maxLength = 24; input.value = v.growth.nickname; label.append(input); const save = el('button', 'Lưu tên'); form.append(label, save); form.addEventListener('submit', e => { e.preventDefault(); void api.setNickname(input.value).then(() => { status.textContent = 'Đã lưu tên.'; }).catch(() => { status.textContent = 'Không thể lưu tên.'; }); }); panel.append(form);
      const code = el('textarea'); code.setAttribute('aria-label', 'Mã lưu'); panel.append(action('Xuất mã', async () => { code.value = await api.exportCode(); code.select(); }, false), code);
      const preview = el('div'); panel.append(action('Xem trước mã nhập', async () => { const p = await api.previewImport(code.value); preview.replaceChildren(el('p', `Cấp ${p.level} · ${p.achievement_count} thành tựu · ${new Date(p.first_seen).toLocaleDateString('vi-VN')}`), action('Xác nhận nhập', async () => { await api.importCode({ token: p.token }); preview.replaceChildren(); }), action('Hủy nhập', async () => { preview.replaceChildren(); }, false)); }, false), preview);
      const resetArea = el('div'); panel.append(action('Đặt lại dữ liệu', async () => { resetArea.replaceChildren(el('p', 'Bạn có muốn tiếp tục đặt lại?'), action('Tiếp tục', async () => { resetArea.replaceChildren(el('p', 'Xác nhận xóa dữ liệu lần cuối?'), action('Xác nhận đặt lại', async () => { await api.reset(); resetArea.replaceChildren(); }), action('Hủy', async () => { resetArea.replaceChildren(); }, false)); }, false), action('Hủy', async () => { resetArea.replaceChildren(); }, false)); }, false), resetArea);
      panel.append(extended.root);
    }
    if (focusKey) {
      const replacement = Array.from(panel.querySelectorAll<HTMLElement>('[data-focus-key]')).find(node => node.getAttribute('data-focus-key') === focusKey);
      if (replacement && !('disabled' in replacement && (replacement as HTMLButtonElement).disabled)) replacement.focus();
      else buttons[selected].focus();
    }
  }
  async function refresh() { const request = ++revision; try { const next = await api.get(); if (!disposed && request === revision) { view = next; packPending = false; if (selected !== 5 || !panel.contains(doc.activeElement)) render(); } } catch { if (!disposed && request === revision) status.textContent = 'Không tải được sổ tay.'; } }
  select(new URLSearchParams(doc.defaultView?.location.search).get('tab') === 'games' ? 4 : 0);
  const unlisteners = [listenGrowth(() => { if (!disposed) void refresh(); }, doc)];
  async function applyPendingTab() {
    const tab = await api.takeTab().catch(() => null);
    if (!disposed && tab === 'games') select(4);
  }
  void (async () => {
    try {
      const unlistenTab = await listen('u2ac://notebook-tab', () => { void applyPendingTab(); });
      if (disposed) { unlistenTab(); return; }
      unlisteners.push(unlistenTab);
      // Register first so any request that arrives after the initial read still wakes us.
      await applyPendingTab();
      if (disposed) return;
      for (const event of ['u2ac://pack', 'u2ac://prefs']) {
        const unlisten = await listen<Prefs>(event, ({ payload }) => {
          if (disposed) return;
          if (event === 'u2ac://pack') {
            packPending = true;
            disposeGames?.();
            disposeGames = undefined;
          } else if (payload) extended.onPrefs(payload);
          void refresh();
        });
        if (disposed) { unlisten(); return; }
        unlisteners.push(unlisten);
      }
      void extended.readPrefs();
      await refresh();
    } catch { if (!disposed) status.textContent = 'Không tải được sổ tay.'; }
  })();
  return () => { disposed = true; ++revision; unlisteners.forEach(unlisten => unlisten()); disposeGames?.(); };
}
const featureLabels = {
  prompt_topics: 'Chủ đề prompt', shell_kinds: 'Loại lệnh shell', weather: 'Thời tiết', voice: 'Đọc thoại thành tiếng',
} satisfies Record<Feature, string>;

function extendedSettings(
  el: <K extends keyof HTMLElementTagNameMap>(tag: K, text?: string) => HTMLElementTagNameMap[K],
  api: typeof notebookApi,
  disposed: () => boolean,
) {
  const root = el('fieldset');
  const status = el('p'); status.setAttribute('role', 'status');
  const controls = new Map<Feature, HTMLInputElement>();
  const pending = new Set<Feature>();
  let prefs: Prefs | undefined;
  let prefsRevision = 0, searchRevision = 0;
  let selecting = false, savingVolume = false;
  const on = (feature: Feature) => !!(prefs?.features[feature] && prefs.feature_consents[feature]);
  root.append(el('legend', 'Tính năng mở rộng'));
  for (const feature of Object.keys(featureLabels) as Feature[]) {
    const control = el('input'); control.type = 'checkbox';
    control.setAttribute('data-focus-key', feature);
    controls.set(feature, control);
    const label = el('label', `${featureLabels[feature]} `); label.append(control);
    const row = el('div'); row.append(label); root.append(row);
    control.addEventListener('change', () => {
      if (!prefs || pending.has(feature)) return;
      const enabled = control.checked;
      pending.add(feature);
      if (feature === 'weather' && !enabled) clearSearch();
      sync(); // Until consent settles, display the authoritative value.
      void write(() => api.setFeature(feature, enabled)).finally(() => { pending.delete(feature); sync(); });
    });
  }
  const form = el('form');
  const city = el('input'); city.required = true; city.maxLength = 100;
  city.setAttribute('data-focus-key', 'weather-city');
  const cityLabel = el('label', 'Thành phố '); cityLabel.append(city);
  const submit = el('button', 'Tìm thành phố'); submit.type = 'submit';
  submit.setAttribute('data-focus-key', 'weather-search');
  const results = el('ul'); results.setAttribute('aria-label', 'Kết quả tìm thành phố');
  form.append(cityLabel, submit, results);
  const volume = el('input'); volume.type = 'range'; volume.min = '0'; volume.max = '100'; volume.step = '1';
  volume.setAttribute('data-focus-key', 'voice-volume');
  const volumeLabel = el('label', 'Âm lượng '); volumeLabel.append(volume);
  const percent = el('span');
  root.append(form, volumeLabel, percent, status);
  sync();

  function clearSearch() {
    ++searchRevision;
    results.replaceChildren();
    status.textContent = '';
  }
  function sync() {
    if (disposed()) return;
    for (const [feature, control] of controls) {
      control.checked = on(feature);
      control.disabled = !prefs || pending.has(feature);
    }
    city.disabled = submit.disabled = !on('weather') || pending.has('weather') || selecting;
    volume.disabled = !prefs || savingVolume;
    volume.value = String(prefs?.voice_volume ?? 60);
    showPercent();
  }
  function showPercent() {
    percent.textContent = ` ${volume.value}%`;
    volume.setAttribute('aria-valuetext', `${volume.value}%`);
  }
  function apply(next: Prefs) {
    if (disposed() || !next) return;
    const previous = prefs?.weather_city?.name;
    prefs = next;
    if (previous !== next.weather_city?.name) city.value = next.weather_city?.name ?? '';
    if (!on('weather')) clearSearch();
    sync();
  }
  async function readPrefs() {
    const request = prefsRevision;
    try { const next = await api.prefs(); if (request === prefsRevision) apply(next); }
    catch { if (!disposed() && request === prefsRevision) status.textContent = 'Không tải được cài đặt.'; }
  }
  async function write(change: () => Promise<Prefs>) {
    const request = prefsRevision;
    try { const next = await change(); if (request === prefsRevision) apply(next); }
    catch {
      await readPrefs();
      if (!disposed()) status.textContent = 'Không thể lưu cài đặt.';
    }
  }
  volume.addEventListener('input', showPercent);
  volume.addEventListener('change', () => {
    if (volume.disabled) return;
    const value = Number(volume.value);
    savingVolume = true;
    void write(() => api.setVolume(value)).finally(() => { savingVolume = false; sync(); });
  });
  form.addEventListener('submit', event => {
    event.preventDefault();
    const name = city.value.trim();
    if (!name || city.disabled || disposed()) return;
    clearSearch();
    const request = searchRevision;
    status.textContent = 'Đang tìm thành phố…';
    const current = () => !disposed() && request === searchRevision && on('weather');
    void api.searchCity(name).then(({ search_id, candidates }) => {
      if (!current()) return;
      status.textContent = candidates.length ? 'Chọn thành phố để lưu.' : 'Không tìm thấy thành phố.';
      candidates.forEach(({ city: result, admin1, country }, index) => {
        const row = el('li');
        const select = el('button', [result.name, admin1, country].filter(Boolean).join(' · '));
        select.type = 'button';
        select.addEventListener('click', () => {
          if (!current()) return;
          clearSearch();
          selecting = true;
          sync();
          void write(() => api.selectCity(search_id, index)).finally(() => {
            selecting = false; sync();
            if (!disposed() && city.ownerDocument.activeElement === city.ownerDocument.body && !city.disabled) city.focus();
          });
        });
        row.append(select); results.append(row);
      });
    }).catch(() => { if (current()) status.textContent = 'Không tìm được thành phố.'; });
  });
  return { root, clearSearch, readPrefs, onPrefs(next: Prefs) { ++prefsRevision; apply(next); } };
}

const root = globalThis.document?.getElementById('notebook');
if (root) {
  const dispose = mountNotebook(root, notebookApi, (gameRoot, view) => mountGamePanel(gameRoot, {
    portraitUrl: view.portrait_url,
    memoryFaces: view.memory_faces,
    reducedMotion: view.reduced_motion || (globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false),
    begin: notebookApi.gameStart,
    finish: notebookApi.gameResult,
  }));
  root.ownerDocument.defaultView?.addEventListener('pagehide', dispose, { once: true });
}
