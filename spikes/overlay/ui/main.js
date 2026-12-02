const { core: { invoke, convertFileSrc }, event: { listen } } = window.__TAURI__;
const layers = [...document.querySelectorAll('img')];
const fallback = document.querySelector('[role=status]');
let active = 0;
let generation = 0;

function showPose(pose) {
  const next = layers[1 - active];
  const request = ++generation;
  if (!pose) {
    fallback.hidden = false;
    return;
  }
  next.className = pose.animation;
  next.src = convertFileSrc(pose.asset);
  next.decode().then(() => {
    if (request !== generation) return;
    layers[active].hidden = true;
    next.hidden = false;
    fallback.hidden = true;
    active = 1 - active;
  }).catch(() => {
    if (request === generation && layers[active].hidden) fallback.hidden = false;
  });
}

await listen('u2ac://state', ({ payload }) => showPose(payload));
const initialGeneration = generation;
const pose = await invoke('current_pose');
if (initialGeneration === generation) showPose(pose);

// Wait for motion before dragging so a stationary press still emits a click.
let press;
document.addEventListener('pointerdown', (event) => {
  if (event.button === 0) press = [event.clientX, event.clientY];
});
document.addEventListener('pointermove', (event) => {
  if (press && (event.buttons & 1) && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = null;
    void invoke('start_drag');
  }
});
document.addEventListener('pointerup', () => { press = null; });
document.addEventListener('pointercancel', () => { press = null; });
document.addEventListener('click', () => { void invoke('report_click'); });
