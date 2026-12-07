import type { PresentationState, UiSnapshot } from '@u2ac/character-engine';

export const stateLabels: Record<PresentationState, string> = {
  idle: 'Rảnh', greet: 'Chào', processing: 'Đang xử lý', planning: 'Đang lập kế hoạch',
  working: 'Đang làm việc', coding: 'Đang viết mã', reading: 'Đang đọc',
  searching: 'Đang tìm kiếm', terminal: 'Đang chạy lệnh', testing: 'Đang kiểm thử',
  waiting: 'Đang chờ phê duyệt', completed: 'Hoàn tất', error: 'Có lỗi',
  interrupted: 'Bị gián đoạn', sleeping: 'Đang ngủ', multi_agent: 'Nhiều phiên đang chạy',
  unknown: 'Chưa rõ', disconnected: 'Mất kết nối',
};

const busyStates: ReadonlySet<PresentationState> = new Set([
  'processing', 'planning', 'working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'multi_agent',
]);

export function showBusyGlow(source: UiSnapshot['source'], state: PresentationState): boolean {
  return source === 'live' && busyStates.has(state);
}

export function modeLabel(source: UiSnapshot['source'], state: PresentationState, scale: number): string {
  if (source === 'preview') return 'Xem trước';
  if (source === 'demo') return 'Kịch bản mẫu';
  return scale > 0.5 && showBusyGlow(source, state) ? 'Đang làm' : '';
}
