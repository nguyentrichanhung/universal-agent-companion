import type { PresentationState, UiSnapshot } from '@u2ac/character-engine';

export function canPlayVoice(s: {
  voice: boolean; silent: boolean; visible: boolean; clickThrough: boolean;
  state: PresentationState; source: UiSnapshot['source'];
}): boolean {
  return s.voice && !s.silent && s.visible && !s.clickThrough && s.source === 'live' &&
    s.state !== 'waiting' && s.state !== 'error' && s.state !== 'disconnected';
}

export function createVoicePlayer(audio: HTMLAudioElement, logOnce: () => void) {
  let generation = 0;
  let playing = false;
  let failed = false;
  function stop() {
    ++generation;
    if (!playing) return;
    playing = false;
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
  }
  function setVolume(volume: number) {
    audio.volume = Math.max(0, Math.min(100, volume)) / 100;
  }
  function fail(request: number) {
    if (request !== generation || !playing || failed) return;
    failed = true;
    stop();
    logOnce();
  }
  // Some decoders fail after play() has already been acknowledged.
  audio.addEventListener('error', () => { if (audio.error) fail(generation); });
  function start(url: string, volume: number, onPlaying?: (audio: HTMLAudioElement) => void) {
    stop();
    if (failed) return;
    const request = generation;
    setVolume(volume);
    playing = true;
    try {
      audio.src = url;
      void audio.play().then(() => {
        if (request === generation && playing) onPlaying?.(audio);
      }, () => fail(request));
    } catch {
      fail(request);
    }
  }
  return { start, stop, setVolume };
}
