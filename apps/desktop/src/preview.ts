import { invoke } from '@tauri-apps/api/core';
import type { PresentationState } from '@u2ac/character-engine';
import type { PackOutput } from './ipc';
import { watchPack, watchPrefs } from './ipc';
import './style.css';

const labels: Record<PresentationState, string> = {
  idle: 'Rảnh', greet: 'Chào', processing: 'Đang xử lý', planning: 'Đang lập kế hoạch',
  working: 'Đang làm việc', coding: 'Đang viết mã', reading: 'Đang đọc',
  searching: 'Đang tìm kiếm', terminal: 'Đang chạy lệnh', testing: 'Đang kiểm thử',
  waiting: 'Đang chờ phê duyệt', completed: 'Hoàn tất', error: 'Có lỗi',
  interrupted: 'Bị gián đoạn', sleeping: 'Đang ngủ', multi_agent: 'Nhiều phiên đang chạy',
  unknown: 'Chưa rõ', disconnected: 'Mất kết nối',
};
const grid = document.querySelector<HTMLElement>('#poses')!;
const title = document.querySelector<HTMLElement>('#pack')!;
const warnings = document.querySelector<HTMLUListElement>('#warnings')!;
const motion = document.querySelector<HTMLInputElement>('#motion')!;
const status = document.querySelector<HTMLElement>('#preview-status')!;
const dialoguePreview = document.querySelector<HTMLElement>('#dialogue-preview')!;
const dialogueKey = document.querySelector<HTMLSelectElement>('#dialogue-key')!;
const tryDialogue = document.querySelector<HTMLButtonElement>('#try-dialogue')!;
let currentPack: PackOutput | undefined;

function showStatus(message: string) {
  status.textContent = message;
  status.hidden = false;
}

function command(name: string, args?: Record<string, unknown>) {
  status.hidden = true;
  void invoke(name, args).catch(() => showStatus('Không thực hiện được thao tác'));
}

document.querySelector('#demo')!.addEventListener('click', () => command('play_demo'));
motion.addEventListener('change', () => command('set_reduced_motion', { on: motion.checked }));

tryDialogue.addEventListener('click', () => {
  const pack = currentPack;
  const key = dialogueKey.value;
  if (!pack || !('states' in pack) || !Object.hasOwn(pack.dialogue?.lines ?? {}, key) || !pack.dialogue?.lines[key]?.length) return;
  status.hidden = true;
  void invoke<boolean>('try_dialogue', { key, roll: Math.random() }).then((shown) => {
    if (!shown && currentPack === pack) showStatus('Không hiển thị được câu thoại');
  }).catch(() => {
    if (currentPack === pack) showStatus('Không thực hiện được thao tác');
  });
});

function renderPack(pack: PackOutput) {
  currentPack = pack;
  const lines = 'states' in pack ? pack.dialogue?.lines : undefined;
  const keys = Object.keys(lines ?? {}).filter((key) => lines?.[key].length).sort();
  const selected = dialogueKey.value;
  dialogueKey.replaceChildren(...keys.map((key) => {
    const option = document.createElement('option');
    option.value = option.textContent = key;
    return option;
  }));
  dialogueKey.value = keys.includes(selected) ? selected : keys[0] ?? '';
  dialoguePreview.hidden = dialogueKey.disabled = tryDialogue.disabled = keys.length === 0;
  warnings.replaceChildren();
  grid.replaceChildren();
  title.textContent = 'states' in pack ? `${pack.name} · Phiên bản ${pack.version}` : 'Không có gói nhân vật hợp lệ';
  for (const warning of pack.warnings) {
    const item = document.createElement('li');
    item.textContent = warning;
    warnings.append(item);
  }
  warnings.hidden = !pack.warnings.length;
  for (const [state, name] of Object.entries(labels)) {
    const pose = 'states' in pack ? pack.states[state as PresentationState] : undefined;
    const cell = document.createElement('button');
    cell.type = 'button';
    if (pose) {
      const thumbnail = document.createElement('img');
      thumbnail.src = pose.asset_url;
      thumbnail.alt = '';
      cell.append(thumbnail);
    }
    cell.append(name);
    if (pose && pose.from_state !== state) {
      const hint = document.createElement('small');
      hint.textContent = `dùng pose của ${labels[pose.from_state]}`;
      cell.append(hint);
    }
    cell.addEventListener('click', () => command('preview_pose', { state, ms: 5000 }));
    grid.append(cell);
  }
}

async function init() {
  await watchPack(renderPack);
  await watchPrefs((prefs) => { motion.checked = prefs.reduced_motion; });
  motion.disabled = false;
}
void init().catch(() => showStatus('Không tải được nội dung xem trước'));
