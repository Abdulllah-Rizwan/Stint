'use strict';

// The session widget. Shows how long the current session has been running;
// clicking opens the native session menu, dragging moves the widget.
// SECURITY: like app.js, text is only ever set with textContent.

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

const RING_LEN = 169.65; // 2πr for r = 27, matches widget.css
const DRAG_THRESHOLD = 4; // px of movement before a press becomes a drag

const orb = document.getElementById('orb');
const ring = document.getElementById('ring');
const timeEl = document.getElementById('time');
const labelEl = document.getElementById('label');

let status = null;
let skew = 0; // backend clock minus local clock, in seconds

const now = () => Date.now() / 1000 + skew;

/** `12:34` under an hour, `1h05` above. */
function fmt(secs) {
  secs = Math.max(0, Math.floor(secs));
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  if (h > 0) return `${h}h${String(m).padStart(2, '0')}`;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

/** A focus session or break, counting down to its target and then up past it. */
function timed(start, targetMinutes, t) {
  const elapsed = t - start;
  const target = targetMinutes * 60;
  const left = target - elapsed;
  return {
    over: left < 0,
    time: left >= 0 ? fmt(left) : `+${fmt(-left)}`,
    progress: Math.min(1, elapsed / target),
    left: left >= 0 ? `${fmt(left)} left` : `${fmt(-left)} over`,
  };
}

function view(st, t) {
  if (st.activeFocus) {
    const f = st.activeFocus;
    const x = timed(f.start, f.targetMinutes, t);
    return {
      state: x.over ? 'focus-done' : 'focus',
      time: x.time,
      label: x.over ? 'Done' : 'Focus',
      progress: x.progress,
      tip: `${f.label || 'Focus session'} · ${x.left}`,
    };
  }
  if (st.activeBreak) {
    const b = st.activeBreak;
    const x = timed(b.start, b.targetMinutes, t);
    return {
      state: x.over ? 'break-over' : 'break',
      time: x.time,
      label: x.over ? 'Over' : 'Break',
      progress: x.progress,
      tip: `On a break · ${x.left}`,
    };
  }
  if (st.paused) {
    return { state: 'paused', time: '–', label: 'Paused', progress: 0, tip: 'Tracking is paused' };
  }
  if (st.sessionStart != null) {
    const elapsed = t - st.sessionStart;
    const app = st.current ? ` · now in ${st.current.app}` : '';
    return {
      state: 'work',
      time: fmt(elapsed),
      label: 'Session',
      // The ring fills once an hour, like a clock's minute hand.
      progress: (elapsed % 3600) / 3600,
      tip: `Working for ${fmt(elapsed)}${app}`,
    };
  }
  return { state: 'away', time: '–', label: 'Away', progress: 0, tip: 'Waiting for activity' };
}

function render() {
  if (!status) return;
  const v = view(status, now());
  orb.dataset.state = v.state;
  orb.dataset.prod = status.currentProductivity || '';
  timeEl.textContent = v.time;
  timeEl.classList.toggle('long', v.time.length > 5);
  labelEl.textContent = v.label;
  ring.style.strokeDashoffset = String(RING_LEN * (1 - Math.max(0, Math.min(1, v.progress))));
  orb.title = `${v.tip}\nClick for options · drag to move`;
  orb.setAttribute('aria-label', `Stint: ${v.tip}`);
}

async function refresh() {
  try {
    status = await invoke('get_status');
    skew = status.now - Date.now() / 1000;
    render();
  } catch (e) {
    console.error(e);
  }
}

function openMenu() {
  invoke('widget_menu').catch(console.error);
}

// A press that moves becomes a drag (the OS moves the window); one that doesn't is a click.
let press = null;
orb.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  press = { x: e.screenX, y: e.screenY };
});
orb.addEventListener('pointermove', (e) => {
  if (!press || !(e.buttons & 1)) return;
  if (Math.hypot(e.screenX - press.x, e.screenY - press.y) < DRAG_THRESHOLD) return;
  press = null;
  invoke('widget_drag').catch(console.error);
});
orb.addEventListener('pointerup', (e) => {
  if (e.button !== 0 || !press) return;
  press = null;
  openMenu();
});
orb.addEventListener('pointercancel', () => { press = null; });
orb.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openMenu(); }
});
// Right-click opens the same menu instead of the webview's default one.
document.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  if (orb.contains(e.target)) openMenu();
});

listen('status-changed', refresh).catch(console.error);
document.addEventListener('visibilitychange', () => { if (!document.hidden) refresh(); });
refresh();
setInterval(render, 1000);
setInterval(refresh, 5000);
