import { describe, expect, it } from 'vitest';
import golden from '../../../fixtures/golden/pack-view.test-pack.json';
import { PoseDirector, resolvePose, zoneAt } from '../src';
import type { Interactions, PackView, PresentationState, UiSnapshot } from '../src';

const ids = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
const none: Interactions = { dock: {}, zones: [], busy_click: [], burst: [], drag: null, menu: [], idle: [], night: [], calendar: [], variants: {} };
function view(interactions: Partial<Interactions> = {}): PackView {
  const base = golden as unknown as PackView;
  return {
    ...base,
    poses: Object.fromEntries(ids.map((id) => [id, { asset_url: `${id}.png`, animation: 'react-soft' as const }])),
    interactions: { ...none, ...interactions },
  };
}
function snap(state: PresentationState, source: UiSnapshot['source'] = 'live'): UiSnapshot {
  return { schema_version: '1.0', state, seq: 1, active_sessions: 1, pending_approvals: 0, connection: 'listening', source, transient_until_ms: null };
}
// Local noon on a plain June weekday; `at(ms)` offsets from it.
const T0 = new Date(2026, 5, 10, 12, 0, 0).getTime();
const at = (ms: number) => new Date(T0 + ms);
function director(v: PackView, state: PresentationState = 'idle', rng = () => 0) {
  const d = new PoseDirector(rng);
  d.setView(v);
  d.setSnapshot(snap(state), T0);
  return d;
}

describe('PoseDirector', () => {
  it('no_interactions_matches_resolvePose', () => {
    const v = view();
    for (const state of Object.keys(v.states) as PresentationState[]) {
      const d = director(v, state);
      d.click(0.5, 0.2, T0);
      const got = d.pick(at(70_000), false)!;
      const want = resolvePose(snap(state), v, { reducedMotion: false });
      expect(got.asset).toBe(want.asset);
      expect(got.reason).toBe('state');
    }
  });

  it('attention_beats_everything', () => {
    const d = director(view({ drag: 'a', busy_click: ['b'] }), 'coding');
    d.setDragging(true);
    d.click(0.5, 0.5, T0);
    d.setSnapshot(snap('waiting'), T0 + 10);
    const got = d.pick(at(20), false)!;
    expect(got.reason).toBe('state');
    expect(got.asset).toBe(view().states.waiting.asset_url);
  });

  it('preview_source_gets_base_only', () => {
    const d = director(view({ variants: { completed: ['a'] }, zones: [{ id: 'z', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['b'] }] }));
    d.setSnapshot(snap('completed', 'preview'), T0);
    d.click(0.5, 0.5, T0);
    expect(d.pick(at(10), false)!.reason).toBe('state');
  });

  it('drag_shows_drag_pose', () => {
    const d = director(view({ drag: 'a' }));
    d.setDragging(true);
    expect(d.pick(at(0), false)!.asset).toBe('a.png');
    d.setDragging(false);
    expect(d.pick(at(0), false)!.reason).toBe('state');
  });

  it('zone_click_shows_reaction_for_2600ms', () => {
    const d = director(view({ zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 0.5, poses: ['a'] }, { id: 'belly', x0: 0, y0: 0.5, x1: 1, y1: 1, poses: ['b'] }] }));
    d.click(0.5, 0.7, T0);
    expect(d.pick(at(2599), false)!.asset).toBe('b.png');
    expect(d.pick(at(2599), false)!.reason).toBe('reaction');
    expect(d.pick(at(2600), false)!.reason).toBe('state');
  });

  it('busy_click_uses_busy_pool', () => {
    const d = director(view({ busy_click: ['c'], zones: [{ id: 'z', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['a'] }] }), 'coding');
    d.click(0.5, 0.5, T0);
    expect(d.pick(at(100), false)!.asset).toBe('c.png');
  });

  it('third_click_within_1200ms_bursts', () => {
    const v = view({ burst: ['d'], zones: [{ id: 'z', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['a'] }] });
    const d = director(v);
    d.click(0.5, 0.5, T0);
    d.click(0.5, 0.5, T0 + 500);
    d.click(0.5, 0.5, T0 + 1100);
    expect(d.pick(at(1200), false)!.asset).toBe('d.png');
    const slow = director(v);
    slow.click(0.5, 0.5, T0);
    slow.click(0.5, 0.5, T0 + 700);
    slow.click(0.5, 0.5, T0 + 1300);
    expect(slow.pick(at(1400), false)!.asset).toBe('a.png');
  });

  it('menu_item_shows_reaction', () => {
    const d = director(view({ menu: [{ id: 'feed', label: 'Cho ăn', poses: ['e'] }] }));
    d.menu('feed', T0);
    expect(d.pick(at(10), false)!.asset).toBe('e.png');
    d.menu('nope', T0 + 20);
    expect(d.pick(at(30), false)!.asset).toBe('e.png');
  });

  it('variant_stable_within_state_and_repicked_on_change', () => {
    let r = 0.99;
    const d = director(view({ variants: { completed: ['a', 'b'] } }), 'idle', () => r);
    d.setSnapshot(snap('completed'), T0);
    expect(d.pick(at(0), false)!.asset).toBe('b.png');
    r = 0;
    d.setSnapshot({ ...snap('completed'), seq: 2 }, T0 + 5);
    expect(d.pick(at(10), false)!.asset).toBe('b.png');
    d.setSnapshot(snap('working'), T0 + 20);
    d.setSnapshot(snap('completed'), T0 + 30);
    expect(d.pick(at(40), false)!.reason).toBe('state');
  });

  it('idle_show_after_60s_for_8s_then_gap', () => {
    const d = director(view({ idle: [{ pose: 'f', months: [] }] }));
    expect(d.pick(at(59_999), false)!.reason).toBe('state');
    expect(d.pick(at(60_000), false)).toMatchObject({ asset: 'f.png', idleShow: { pose: 'f', until: T0 + 68_000 } });
    expect(d.pick(at(67_999), false)!.reason).toBe('idle');
    expect(d.pick(at(68_000), false)!.reason).toBe('state');
    expect(d.pick(at(68_000 + 44_999), false)!.reason).toBe('state');
    expect(d.pick(at(68_000 + 45_000), false)!.reason).toBe('idle');
  });

  it('idle_clock_restarts_after_click_and_busy_state', () => {
    const d = director(view({ idle: [{ pose: 'f', months: [] }] }));
    d.click(0.5, 0.5, T0 + 50_000);
    expect(d.pick(at(60_000), false)!.reason).toBe('state');
    d.setSnapshot(snap('working'), T0 + 70_000);
    d.setSnapshot(snap('idle'), T0 + 80_000);
    expect(d.pick(at(130_000), false)!.reason).toBe('state');
    expect(d.pick(at(140_000), false)!.reason).toBe('idle');
  });

  it('idle_months_filter', () => {
    const d = director(view({ idle: [{ pose: 'f', months: [12] }] }));
    expect(d.pick(at(60_000), false)!.reason).toBe('state');
  });

  it('night_and_calendar', () => {
    const night = director(view({ night: ['g'] }));
    expect(night.pick(new Date(2026, 5, 10, 23, 30), false)!.asset).toBe('g.png');
    expect(night.pick(new Date(2026, 5, 11, 5, 59), false)!.asset).toBe('g.png');
    expect(night.pick(new Date(2026, 5, 11, 6, 0), false)!.reason).toBe('state');
    const cal = director(view({ night: ['g'], calendar: [{ date: '12-25', poses: ['h'] }, { date: '2027-02-06', poses: ['a'] }] }));
    expect(cal.pick(new Date(2026, 11, 25, 23, 30), false)!.asset).toBe('h.png');
    expect(cal.pick(new Date(2027, 1, 6, 10), false)!.asset).toBe('a.png');
    expect(cal.pick(new Date(2028, 1, 6, 10), false)!.reason).toBe('state');
    const busy = director(view({ night: ['g'] }), 'coding');
    expect(busy.pick(new Date(2026, 5, 10, 23, 30), false)!.reason).toBe('state');
  });

  it('reduced_motion_uses_none', () => {
    const d = director(view({ drag: 'a' }));
    d.setDragging(true);
    expect(d.pick(at(0), true)!.animation).toBe('none');
  });

  it('reset_on_new_view', () => {
    const d = director(view({ zones: [{ id: 'z', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['a'] }] }));
    d.click(0.5, 0.5, T0);
    d.setView(view());
    expect(d.pick(at(10), false)!.reason).toBe('state');
  });

  it('zoneAt_first_match', () => {
    const zones = [{ id: 'a', x0: 0, y0: 0, x1: 1, y1: 1, poses: [] }, { id: 'b', x0: 0, y0: 0, x1: 0.5, y1: 0.5, poses: [] }];
    expect(zoneAt(zones, 0.2, 0.2)?.id).toBe('a');
    expect(zoneAt(zones, 1.2, 0.2)).toBeUndefined();
  });
});

describe('PoseDirector restful variants', () => {
  it('restful_state_falls_back_to_variant', () => {
    const d = director(view({ variants: { greet: ['a'] } }), 'idle', () => 0.99);
    d.setSnapshot(snap('greet'), T0);
    expect(d.pick(at(10), false)!.asset).toBe('a.png');
  });
});

describe('dock and reaction results', () => {
  const dock = { left: { pose: 'a', inset: 132 / 512 } };
  const zones = [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['b'] }];

  it('dock_pose_when_restful and clears on undock', () => {
    const d = director(view({ dock }));
    d.setDock('left');
    expect(d.pick(at(0), false)).toMatchObject({ reason: 'dock', asset: 'a.png', inset: 132 / 512, dock: 'left' });
    d.setDock(null);
    expect(d.pick(at(0), false)).toMatchObject({ reason: 'state', inset: 0, dock: null });
  });

  it('attention_beats_dock', () => {
    for (const state of ['waiting', 'error', 'disconnected'] as const) {
      const pack = view({ dock });
      pack.states[state] = { ...pack.states[state], from_state: state };
      const d = director(pack, state);
      d.setDock('left');
      expect(d.pick(at(0), false)).toMatchObject({ reason: 'state', inset: 0, dock: null, badge: state });
    }
  });

  it('busy_state_ignores_dock', () => {
    const d = director(view({ dock }), 'working');
    d.setDock('left');
    expect(d.pick(at(0), false)).toMatchObject({ reason: 'state', inset: 0, dock: null });
  });

  it('reaction_beats_dock and drag beats reaction', () => {
    const d = director(view({ dock, zones, drag: 'c' }));
    d.setDock('left');
    d.click(0.5, 0.5, T0);
    expect(d.pick(at(0), false)).toMatchObject({ reason: 'reaction', inset: 0, dock: null });
    d.setDragging(true);
    expect(d.pick(at(0), false)!.reason).toBe('drag');
  });

  it('dock_beats_calendar_and_night', () => {
    const d = director(view({ dock, night: ['b'], calendar: [{ date: '12-25', poses: ['c'] }] }));
    d.setDock('left');
    expect(d.pick(new Date(2026, 11, 25, 23, 30), false)!.reason).toBe('dock');
  });

  it('undeclared_side_falls_back', () => {
    const d = director(view({ dock }));
    d.setDock('right');
    expect(d.pick(at(0), false)).toMatchObject({ reason: 'state', inset: 0, dock: null });
  });

  it('click_reports_reaction_kind', () => {
    const d = director(view({ zones, busy_click: ['c'], burst: ['d'] }));
    expect(d.click(0.5, 0.5, T0)).toEqual({ kind: 'zone', effect: null });
    expect(d.click(0.5, 0.5, T0 + 100)).toEqual({ kind: 'zone', effect: null });
    expect(d.click(0.5, 0.5, T0 + 200)).toEqual({ kind: 'burst', effect: null });
    d.setSnapshot(snap('working'), T0 + 300);
    expect(d.click(0.5, 0.5, T0 + 300)).toEqual({ kind: 'busy', effect: null });
    expect(director(view()).click(0.5, 0.5, T0)).toBeUndefined();
  });

  it('hidden or unresolved reactions return undefined', () => {
    const v = view({ zones, drag: 'c' });
    const d = director(v, 'waiting');
    expect(d.click(0.5, 0.5, T0)).toBeUndefined();
    d.setSnapshot(snap('idle', 'preview'), T0);
    expect(d.click(0.5, 0.5, T0)).toBeUndefined();
    d.setSnapshot(snap('idle'), T0);
    d.setDragging(true);
    expect(d.click(0.5, 0.5, T0)).toBeUndefined();
    const missing = director(view({ zones: [{ ...zones[0], poses: ['missing'] }] }));
    expect(missing.click(0.5, 0.5, T0)).toBeUndefined();
  });

  it('menu_reports_effect', () => {
    const d = director(view({ menu: [{ id: 'feed', label: 'Feed', poses: ['a'], effect: 'hearts' }, { id: 'other', label: 'Other', poses: ['b'] }, { id: 'empty', label: 'Empty', poses: [] }] }));
    expect(d.menu('feed', T0)).toEqual({ kind: 'menu', effect: 'hearts' });
    expect(d.menu('other', T0)).toEqual({ kind: 'menu', effect: 'sparkle' });
    expect(d.menu('empty', T0)).toBeUndefined();
    expect(d.menu('missing', T0)).toBeUndefined();
  });
});

describe('speech pose reactions', () => {
  const pack = view({ drag: 'a', zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['b'] }], dock: { left: { pose: 'c', inset: 0.25 } } });

  it('beats ordinary reaction and dock, but not drag or attention', () => {
    const d = director(pack);
    d.setDock('left');
    d.click(0.5, 0.5, T0);
    d.reactToSpeech('d', T0);
    expect(d.pick(at(0), false)?.asset).toBe('d.png');
    d.setDragging(true);
    expect(d.pick(at(1), false)?.asset).toBe('a.png');
    d.setSnapshot(snap('waiting'), T0 + 2);
    expect(d.pick(at(2), false)?.reason).toBe('state');
    d.setDragging(false);
    d.setSnapshot(snap('idle'), T0 + 3);
    expect(d.pick(at(3), false)?.asset).toBe('b.png');
  });

  it('expires at exactly 2600 ms and clears independently of an ordinary reaction', () => {
    const d = director(pack);
    d.setDock('left');
    d.reactToSpeech('d', T0);
    expect(d.pick(at(2599), false)?.asset).toBe('d.png');
    expect(d.pick(at(2600), false)?.asset).toBe('c.png');
    d.click(0.5, 0.5, T0 + 3000);
    d.reactToSpeech('d', T0 + 3000);
    d.clearSpeechReaction();
    expect(d.pick(at(3000), false)?.asset).toBe('b.png');
  });

  it('clears on a non-live observation or pack replacement', () => {
    const d = director(pack);
    d.reactToSpeech('d', T0);
    d.setSnapshot(snap('idle', 'demo'), T0 + 1);
    d.setSnapshot(snap('idle'), T0 + 2);
    expect(d.pick(at(2), false)?.reason).toBe('state');
    d.reactToSpeech('d', T0 + 3);
    d.setView(view());
    expect(d.pick(at(3), false)?.reason).toBe('state');
  });
});
