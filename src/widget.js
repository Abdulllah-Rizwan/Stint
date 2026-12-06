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
  if (st.sessionStart != null) return workView(st, t);
  return { state: 'away', time: '–', label: 'Away', progress: 0, tip: 'Waiting for activity' };
}

/** `12m`, `1h 05m`: for tooltips. */
function dur(secs) {
  secs = Math.max(0, Math.round(secs));
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h > 0 ? `${h}h ${String(m).padStart(2, '0')}m` : `${m}m`;
}

/**
 * Plain work, without a timer. The ring tells you where you are:
 * - warming up: it fills as productive work builds toward the focus threshold,
 *   colored by how productive the app in front is;
 * - in focus (Rize-style, automatic): it turns blue and fills toward the
 *   suggested break;
 * - break due: it turns amber.
 */
function workView(st, t) {
  const elapsed = t - st.sessionStart;
  const app = st.current ? st.current.app : null;
  const run = st.focusRun;
  // The run grows with the clock while you keep working productively.
  const runEnd = run ? (st.currentProductivity === 'productive' ? t : run.end) : 0;
  const runSecs = run ? Math.max(0, runEnd - run.start) : 0;
  const focusing = runSecs >= st.focusAfterSecs;
  const breakAfter = st.breakAfterSecs;
  const inApp = app ? `\nNow: ${app}` : '';

  if (breakAfter > 0 && elapsed >= breakAfter) {
    return {
      state: 'rest',
      time: fmt(elapsed),
      label: 'Break?',
      progress: 1,
      tip: `${dur(elapsed)} without a break. A short one keeps your focus sharp.${inApp}`,
    };
  }
  if (focusing) {
    return {
      state: 'flow',
      time: fmt(elapsed),
      label: 'Focus',
      progress: breakAfter > 0 ? elapsed / breakAfter : (elapsed % 3600) / 3600,
      tip: `In focus for ${dur(runSecs)} · session ${dur(elapsed)}${inApp}`,
    };
  }
  const toGo = st.focusAfterSecs - runSecs;
  return {
    state: 'work',
    time: fmt(elapsed),
    label: 'Work',
    progress: runSecs / st.focusAfterSecs,
    tip: st.currentProductivity === 'productive'
      ? `Working for ${dur(elapsed)} · focus in ${dur(toGo)}${inApp}`
      : `Working for ${dur(elapsed)}${inApp}`,
  };
}

let lastState = null;

function render() {
  if (!status) return;
  document.body.classList.toggle('concealed', !!status.fullscreen);
  const v = view(status, now());
  // A little ripple when you slip into focus.
  if (lastState === 'work' && v.state === 'flow') {
    orb.classList.remove('arrived');
    void orb.offsetWidth; // restart the animation
    orb.classList.add('arrived');
  }
  lastState = v.state;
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
