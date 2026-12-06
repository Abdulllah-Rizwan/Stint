'use strict';

// The nudge card. The backend's coach decides what to show (see coach.rs) and
// sends it here; this page only renders it and reports which button was clicked.
// SECURITY: app and session names come from other programs and from the user;
// text is only ever set with textContent.

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

const $ = (id) => document.getElementById(id);
const card = $('card');
const primary = $('primary');
const secondary = $('secondary');

let current = null;
let receivedAt = 0;

/** `3 min`, at least 1. */
function mins(secs) {
  return `${Math.max(1, Math.round(secs / 60))} min`;
}

/** `25m`, `1h 30m`. */
function dur(secs) {
  secs = Math.max(0, Math.round(secs));
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (h > 0) return m ? `${h}h ${m}m` : `${h}h`;
  return `${m}m`;
}

/** "Yes, it's work" lasts until the end of the day, local time. */
function nextMidnight() {
  const d = new Date();
  return Math.floor(new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1).getTime() / 1000);
}

// What each kind of nudge says. `extra` is seconds since it arrived.
const KINDS = {
  distracted: (n, extra) => {
    let text = 'Is this part of your work right now?';
    if (n.focusLabel != null) {
      text = n.focusLabel
        ? `You planned to focus on “${n.focusLabel}”. Is this part of it?`
        : 'You’re in a focus session. Is this part of it?';
    }
    return {
      eyebrow: 'Quick check-in',
      title: `${mins(n.secs + extra)} on ${n.app}`,
      text,
      secondary: ['Yes, it’s work', 'itsWork'],
      primary: ['Thanks for the nudge', 'dismiss'],
    };
  },
  breakDue: (n) => ({
    eyebrow: 'Break time',
    title: 'Time for a break?',
    text: `You’ve worked ${dur(n.workedSecs)} straight. A ${n.breakMinutes}-minute break now keeps the next stretch sharp.`,
    secondary: ['Not now', 'dismiss'],
    primary: [`Take ${n.breakMinutes} min`, 'takeBreak'],
  }),
  focusDone: (n) => ({
    eyebrow: 'Focus session complete',
    title: n.label ? `Done: ${n.label}` : `${n.minutes} minutes of focus, done`,
    text: `Nice work. Step away for ${n.breakMinutes} minutes to recharge before the next one.`,
    secondary: ['Keep going', 'dismiss'],
    primary: [`Take ${n.breakMinutes} min`, 'takeBreak'],
  }),
  breakOver: (n) => ({
    eyebrow: 'Welcome back',
    title: 'Break’s over',
    text: `Your ${dur(n.breakSecs)} break has ended and tracking is back on.`,
    secondary: ['Got it', 'dismiss'],
    primary: ['Start 25-min focus', 'startFocus'],
  }),
};

function setButton(btn, [label, answer]) {
  btn.textContent = label;
  btn.dataset.answer = answer;
  btn.disabled = false;
}

function render() {
  const build = current && KINDS[current.kind];
  if (!build) {
    card.classList.remove('show');
    card.setAttribute('aria-hidden', 'true');
    primary.disabled = true;
    secondary.disabled = true;
    return;
  }
  const v = build(current, Date.now() / 1000 - receivedAt);
  card.dataset.kind = current.kind;
  $('eyebrow').textContent = v.eyebrow;
  $('title').textContent = v.title;
  $('title').title = v.title;
  $('text').textContent = v.text;
  setButton(secondary, v.secondary);
  setButton(primary, v.primary);
  card.setAttribute('aria-hidden', 'false');
  card.classList.add('show');
}

function show(nudge) {
  current = nudge || null;
  receivedAt = Date.now() / 1000;
  render();
}

function answer(btn) {
  const a = btn.dataset.answer;
  if (!a || !current) return;
  const until = a === 'itsWork' ? nextMidnight() : null;
  show(null); // hide right away; the backend confirms with its own event
  invoke('nudge_answer', { answer: a, until }).catch(console.error);
}

primary.addEventListener('click', () => answer(primary));
secondary.addEventListener('click', () => answer(secondary));
document.addEventListener('contextmenu', (e) => e.preventDefault());

listen('nudge', (e) => show(e.payload)).catch(console.error);
invoke('nudge_current').then(show).catch(console.error);
// Keep "4 min on YouTube" current while the card is up.
setInterval(() => { if (current && current.kind === 'distracted') render(); }, 15000);
