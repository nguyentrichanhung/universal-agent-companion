import type { WeatherEffect, WeatherKind } from '@u2ac/character-engine';

const rendered = new WeakMap<HTMLElement, string>();

export function renderWeather(layer: HTMLElement, kind: WeatherKind | null, effect: WeatherEffect): void {
  const key = effect.frostOpacity || effect.particles ? `${kind}:${effect.particles}:${effect.frostOpacity}` : '';
  if ((rendered.get(layer) ?? '') === key) return;
  rendered.set(layer, key);
  layer.replaceChildren();
  if (!kind || !key) return;
  const doc = layer.ownerDocument;
  if (effect.frostOpacity) {
    const frost = doc.createElement('span');
    frost.className = 'weather-frost';
    frost.style.opacity = String(effect.frostOpacity);
    layer.append(frost);
    return;
  }
  const particles = Array.from({ length: effect.particles }, (_, i) => {
    const particle = doc.createElement('span');
    particle.className = `weather-particle weather-${kind}`;
    const duration = 0.85 + (i % 9) * 0.2;
    particle.style.setProperty('--weather-x', `${(i * 37) % 100}%`);
    particle.style.setProperty('--weather-y', `${(i * 23) % 100}%`);
    particle.style.setProperty('--weather-period', `${duration}s`);
    particle.style.setProperty('--weather-delay', `${-duration * ((i * 13) % 41) / 41}s`);
    return particle;
  });
  layer.append(...particles);
}
