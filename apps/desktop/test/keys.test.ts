import { expect, it } from 'vitest';
import { keyAction } from '../src/keys';

it.each(['Enter', ' '])('%s pats Rose', (key) => {
  expect(keyAction({ key, shiftKey: false })).toEqual({ type: 'pat' });
});

it.each([
  ['ArrowLeft', -1, 0],
  ['ArrowRight', 1, 0],
  ['ArrowUp', 0, -1],
  ['ArrowDown', 0, 1],
] as const)('%s nudges Rose, farther with Shift', (key, x, y) => {
  expect(keyAction({ key, shiftKey: false })).toEqual({ type: 'nudge', dx: x * 8, dy: y * 8 });
  expect(keyAction({ key, shiftKey: true })).toEqual({ type: 'nudge', dx: x * 40, dy: y * 40 });
});

it('opens the menu with ContextMenu or Shift+F10', () => {
  expect(keyAction({ key: 'ContextMenu', shiftKey: false })).toEqual({ type: 'menu' });
  expect(keyAction({ key: 'F10', shiftKey: true })).toEqual({ type: 'menu' });
  expect(keyAction({ key: 'F10', shiftKey: false })).toBeNull();
});

it('releases focus with Escape', () => {
  expect(keyAction({ key: 'Escape', shiftKey: false })).toEqual({ type: 'release' });
});

it('unrelated_key_returns_null', () => {
  expect(keyAction({ key: 'a', shiftKey: false })).toBeNull();
});
