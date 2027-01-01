// Event-driven pump (10-03): turns the dispatcher's wake signal and deadlines into browser turns.
//
//   posted work, due timer (delay 0) -> one queued MessageChannel task -> uno_drain
//   future deadline (delay > 0)      -> one replaceable setTimeout, rechecked when it fires
//   idle (delay -1)                  -> nothing armed: an idle page does no work
//   frame demand (signal bit 2)      -> unoHost.requestFrame, the surface's single rAF hook
//
// Replaces the 10-01 slots `wake`, `drain`, `schedule`, `dispatchSignals`, `onVisibility`, `start`
// and `teardown`. It never owns rAF and never replaces `requestFrame`, `frame` or `present`
// (the surface's). The module raises signal bits only inside calls the page makes; every slot
// that calls the module reads them through `dispatchSignals`, which also rechecks the deadline
// when no turn is queued (after a frame, input, resize or probe call).
(function (host) {
  'use strict';
  var WAKE = 1, FRAME = 2;
  // setTimeout's signed 32-bit delay ceiling.
  var MAX_DELAY_MS = 0x7fffffff;
  var channel = new MessageChannel();
  var baseStart = host.start;
  var baseTeardown = host.teardown;

  host.wakeQueued = false;
  host.wakeGen = 0;
  host.timer = 0;
  host.timerGen = 0;
  host.timerMs = -1;
  host.hidden = false;
  host.size = null;
  // Deterministic counters the pump scenario reads.
  host.pumpStats = {
    turns: 0, drains: 0, rechecks: 0, queued: 0, coalesced: 0, armed: 0, timerFires: 0,
    staleTimers: 0, staleWakes: 0, invalidTime: 0, hiddenSignals: 0, resumes: 0, errors: 0,
  };
  // The page's monotonic clock in milliseconds. Replaceable for deterministic probes.
  host.clock = function () { return performance.now(); };

  // One sample per turn; rejects NaN, infinities and negative values before any arithmetic.
  function now() {
    var t = host.clock();
    if (typeof t !== 'number' || !isFinite(t) || t < 0) {
      host.pumpStats.invalidTime++;
      return -1;
    }
    return t;
  }

  function cancelTimer() {
    if (host.timer) clearTimeout(host.timer);
    host.timer = 0;
    host.timerMs = -1;
    host.timerGen++;
  }

  function arm(delay) {
    cancelTimer();
    var gen = host.timerGen;
    var ms = Math.min(Math.ceil(delay), MAX_DELAY_MS);
    host.timerMs = ms;
    host.timer = setTimeout(function () { host.onTimer(gen); }, ms);
    host.pumpStats.armed++;
  }

  // Acts on the bits the last module call raised. Hidden pages present nothing: the content
  // root keeps its dirty state and uno_visibility(1) asks for one fresh frame on return.
  function takeSignals() {
    var bits = Module._uno_signals();
    if (host.hidden) {
      if (bits) host.pumpStats.hiddenSignals++;
      return bits;
    }
    if (bits & FRAME) host.requestFrame();
    if (bits & WAKE) host.wake();
    return bits;
  }

  host.dispatchSignals = function () {
    var bits = takeSignals();
    if (!(bits & WAKE) && host.started && !host.hidden && !host.wakeQueued) host.recheck();
  };

  // Asks for the next deadline after a call that may have posted work or started or stopped a
  // timer. `uno_next` runs nothing, so nothing becomes due inside the foreign turn: what is due
  // queues a turn of its own. The delay counts from now, not from the last call with a time.
  host.recheck = function () {
    var t = now();
    if (t < 0 || !host.started) return;
    host.pumpStats.rechecks++;
    var delay = Module._uno_next(t);
    takeSignals();
    host.schedule(delay);
  };

  host.wake = function () {
    if (host.hidden || !host.started) return;
    if (host.wakeQueued) { host.pumpStats.coalesced++; return; }
    host.wakeQueued = true;
    host.pumpStats.queued++;
    channel.port2.postMessage(host.wakeGen);
  };

  channel.port1.onmessage = function (event) {
    if (event.data !== host.wakeGen || !host.wakeQueued) { host.pumpStats.staleWakes++; return; }
    host.pumpStats.turns++;
    // Cleared before the pump, so work posted by callbacks queues the next turn (a yield).
    host.wakeQueued = false;
    host.drain();
  };

  host.drain = function () {
    var t = now();
    if (t < 0 || !host.started) return;
    host.pumpStats.drains++;
    var delay = Module._uno_drain(t);
    takeSignals();
    host.schedule(delay);
  };

  // delay: -1 idle, 0 due now, otherwise milliseconds until the next deadline; -2 error.
  host.schedule = function (delay) {
    if (host.hidden) { cancelTimer(); return; }
    if (delay === 0) { cancelTimer(); host.wake(); return; }
    if (typeof delay === 'number' && delay > 0 && isFinite(delay)) { arm(delay); return; }
    cancelTimer();
    if (delay !== -1) {
      host.pumpStats.errors++;
      console.error('uno: drain failed', delay);
    }
  };

  // A timer handle from an older generation (replaced, cancelled or hidden) is rejected.
  host.onTimer = function (gen) {
    if (gen !== host.timerGen || !host.timer) { host.pumpStats.staleTimers++; return false; }
    host.timer = 0;
    host.timerMs = -1;
    host.pumpStats.turns++;
    host.pumpStats.timerFires++;
    // The drain rechecks: an early firing re-arms for the remainder.
    host.drain();
    return true;
  };

  function currentSize() {
    return { w: host.canvas.clientWidth, h: host.canvas.clientHeight, dpr: window.devicePixelRatio || 1 };
  }

  // Resizes the host when the layout size or devicePixelRatio changed while hidden. A zero size
  // suspends (no resize is sent).
  function checkSize() {
    var s = currentSize();
    if (!(s.w > 0 && s.h > 0)) return;
    if (host.size && host.size.w === s.w && host.size.h === s.h && host.size.dpr === s.dpr) return;
    if (host.resize(s.w, s.h, s.dpr) === 0) host.size = s;
    takeSignals();
  }

  host.onVisibility = function (visible) {
    if (!host.started) return;
    if (!visible) {
      if (host.hidden) return;
      host.hidden = true;
      cancelTimer();
      host.wakeQueued = false;
      host.wakeGen++;
      Module._uno_visibility(0);
      takeSignals();
      return;
    }
    if (!host.hidden) return;
    host.hidden = false;
    host.pumpStats.resumes++;
    checkSize();
    // Raises wake and frame: one queued drain (late repeating timers fire once, missed periods
    // are skipped by the dispatcher) and one fresh redraw.
    Module._uno_visibility(1);
    host.dispatchSignals();
  };

  host.start = function () {
    if (host.started) return;
    host.hidden = document.hidden;
    host.size = currentSize();
    baseStart();
    if (host.hidden) Module._uno_visibility(0);
  };

  host.teardown = function () {
    cancelTimer();
    host.wakeQueued = false;
    host.wakeGen++;
    baseTeardown();
  };
})(unoHost);
