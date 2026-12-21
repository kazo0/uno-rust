// DOM input (10-04): pointer, wheel, keyboard and window activation into the module's input
// boundary (crates/uno-host-wasm/src/input.rs, `uno_input_*`).
//
// Coordinates go through the stable #uno-host rect into window DIPs (a CSS offset or scale of the
// host is undone here; devicePixelRatio only sizes the backing store). Raw DOM fields cross as
// they are and the module validates every one; a refused packet changes nothing. After each call
// the page applies what the core asked for: pointer capture, the cursor, and frame or wake signals
// (through unoHost.dispatchSignals, the pump's). The handled result decides preventDefault, except
// for browser shortcuts, which never reach the core.
//
// Loaded after surface.js and pump.js; wraps start and teardown.
(function (host) {
  'use strict';
  var K = {
    ENTER: 1, LEAVE: 2, MOVE: 3, DOWN: 4, UP: 5, WHEEL: 6, HWHEEL: 7, CANCEL: 8, CAPTURE_LOST: 9,
    KEY_DOWN: 10, KEY_UP: 11, ACTIVATED: 19, DEACTIVATED: 20,
  };
  var DEVICE = { touch: 0, pen: 1, mouse: 2 };
  var PRIMARY = 1 << 16;
  // InputSystemCursorShape -> CSS cursor.
  var CURSORS = ['default', 'crosshair', 'default', 'pointer', 'help', 'text', 'move', 'nesw-resize', 'ns-resize',
    'nwse-resize', 'ew-resize', 'not-allowed', 'default', 'wait', 'default', 'default', 'progress'];
  // KeyboardEvent.code -> Windows.System.VirtualKey (crates/uno-host-win32/src/key_map.rs).
  var VK = {
    Backspace: 8, Tab: 9, Enter: 13, NumpadEnter: 13, Pause: 19, CapsLock: 20, Escape: 27, Space: 32,
    PageUp: 33, PageDown: 34, End: 35, Home: 36, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40,
    PrintScreen: 44, Insert: 45, Delete: 46, Help: 47, MetaLeft: 91, MetaRight: 92, ContextMenu: 93,
    NumpadMultiply: 106, NumpadAdd: 107, NumpadSubtract: 109, NumpadDecimal: 110, NumpadDivide: 111,
    NumLock: 144, ScrollLock: 145, ShiftLeft: 160, ShiftRight: 161, ControlLeft: 162, ControlRight: 163,
    AltLeft: 164, AltRight: 165, Semicolon: 186, Equal: 187, Comma: 188, Minus: 189, Period: 190, Slash: 191,
    Backquote: 192, BracketLeft: 219, Backslash: 220, BracketRight: 221, Quote: 222, IntlBackslash: 226,
  };
  var i;
  for (i = 0; i < 26; i++) VK['Key' + String.fromCharCode(65 + i)] = 65 + i;
  for (i = 0; i < 10; i++) { VK['Digit' + i] = 48 + i; VK['Numpad' + i] = 96 + i; }
  for (i = 1; i <= 24; i++) VK['F' + i] = 111 + i;

  var parent = host.canvas.parentNode; // #uno-host
  parent.style.touchAction = 'none';
  parent.style.userSelect = 'none';
  // The keyboard focus target: a visually hidden textarea outside the tab order. 10-04-2 moves it
  // to the caret and feeds its text and composition events to the core.
  var sink = document.createElement('textarea');
  sink.id = 'uno-input';
  sink.tabIndex = -1;
  sink.setAttribute('aria-hidden', 'true');
  sink.setAttribute('autocomplete', 'off');
  sink.setAttribute('autocorrect', 'off');
  sink.setAttribute('autocapitalize', 'off');
  sink.setAttribute('spellcheck', 'false');
  sink.style.cssText = 'position:absolute;left:0;top:0;width:1px;height:1px;padding:0;border:0;margin:0;'
    + 'opacity:0;resize:none;overflow:hidden;white-space:pre;pointer-events:none;caret-color:transparent;';
  parent.appendChild(sink);

  var captured = new Set(); // DOM pointer ids the core holds captured
  var input = host.input = {
    sink: sink,
    captured: captured,
    stats: { sent: 0, handled: 0, refused: 0, captures: 0, releases: 0, lost: 0, shortcuts: 0, composing: 0 },
    listeners: [],
  };

  function modifiers(e) {
    return (e.ctrlKey ? 1 : 0) | (e.altKey ? 2 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
  }

  // Client coordinates -> window DIPs through the host's rect (offset, CSS size and transform).
  function dips(e) {
    var r = parent.getBoundingClientRect();
    var w = parent.offsetWidth || r.width, h = parent.offsetHeight || r.height;
    return { x: (e.clientX - r.left) * w / r.width, y: (e.clientY - r.top) * h / r.height };
  }

  // Applies what the core asked for during the last call, then the frame/wake signals.
  function after(result) {
    if (result < 0) input.stats.refused++;
    else { input.stats.sent++; if (result === 1) input.stats.handled++; }
    var c;
    while ((c = Module._uno_input_take_capture()) >= 0) {
      var id = Math.floor(c / 2);
      if (c % 2 === 1) {
        captured.add(id);
        input.stats.captures++;
        try { parent.setPointerCapture(id); } catch (_) { /* pointer no longer active */ }
      } else {
        captured.delete(id);
        input.stats.releases++;
        try { if (parent.hasPointerCapture(id)) parent.releasePointerCapture(id); } catch (_) { /* gone */ }
      }
    }
    var cursor = Module._uno_input_cursor();
    if (cursor >= 0) parent.style.cursor = CURSORS[cursor] || 'default';
    host.dispatchSignals();
    return result;
  }

  function pointer(kind, e, wheel, mode) {
    var device = e.pointerType === undefined ? DEVICE.mouse : DEVICE[e.pointerType];
    if (device === undefined) return -1;
    var p = dips(e);
    var id = e.pointerId === undefined ? 1 : e.pointerId;
    var state = (e.buttons & 0x3f) | (e.isPrimary === false ? 0 : PRIMARY);
    var button = kind === K.DOWN || kind === K.UP ? e.button : -1;
    return after(Module._uno_input_pointer(kind, id >>> 0, device, p.x, p.y, state, button, modifiers(e),
      e.pressure || 0, e.tiltX || 0, e.tiltY || 0, e.twist || 0, e.width || 0, e.height || 0,
      wheel || 0, mode || 0, e.timeStamp));
  }

  function onDown(e) {
    // The press is the user gesture that lets the hidden textarea take keyboard focus.
    e.preventDefault();
    if (document.activeElement !== sink) sink.focus({ preventScroll: true });
    pointer(K.DOWN, e);
  }
  function onMove(e) { pointer(K.MOVE, e); }
  function onUp(e) { pointer(K.UP, e); }
  function onCancel(e) { pointer(K.CANCEL, e); }
  function onEnter(e) { pointer(K.ENTER, e); }
  function onLeave(e) { if (!captured.has(e.pointerId)) pointer(K.LEAVE, e); }
  // The browser dropped a capture the core still holds (implicit release, another element).
  function onLost(e) {
    if (!captured.has(e.pointerId)) return;
    captured.delete(e.pointerId);
    input.stats.lost++;
    pointer(K.CAPTURE_LOST, e);
  }
  function onWheel(e) {
    var handled = false;
    if (e.deltaY) handled = pointer(K.WHEEL, e, e.deltaY, e.deltaMode) === 1 || handled;
    if (e.deltaX) handled = pointer(K.HWHEEL, e, e.deltaX, e.deltaMode) === 1 || handled;
    if (handled) e.preventDefault();
  }

  // Browser and devtools shortcuts stay with the browser and never reach the core.
  function browserShortcut(e) {
    var c = e.code, ctrl = e.ctrlKey || e.metaKey;
    if (c === 'F5' || c === 'F11' || c === 'F12') return true;
    if (ctrl && e.shiftKey && (c === 'KeyI' || c === 'KeyJ' || c === 'KeyC' || c === 'KeyN' || c === 'KeyT')) return true;
    if (ctrl && (c === 'KeyR' || c === 'KeyL' || c === 'KeyT' || c === 'KeyW' || c === 'KeyN' || c === 'Tab'
      || c === 'PageUp' || c === 'PageDown')) return true;
    return e.altKey && (c === 'ArrowLeft' || c === 'ArrowRight' || c === 'F4');
  }

  function key(kind, e) {
    if (e.isComposing || e.keyCode === 229) { input.stats.composing++; return; } // the IME owns it
    var vk = VK[e.code];
    if (!vk) return;
    if (browserShortcut(e)) { input.stats.shortcuts++; return; }
    if (input.clipboardKey && input.clipboardKey(kind, e)) return; // 10-04-2: copy/cut/paste
    var repeat = kind === K.KEY_DOWN && e.repeat ? 1 : 0;
    if (after(Module._uno_input_key(kind, vk, modifiers(e), repeat, e.timeStamp)) === 1) e.preventDefault();
  }
  function onKeyDown(e) { key(K.KEY_DOWN, e); }
  function onKeyUp(e) { key(K.KEY_UP, e); }
  function onFocus(e) { after(Module._uno_input_window(K.ACTIVATED, e.timeStamp)); }
  function onBlur(e) { after(Module._uno_input_window(K.DEACTIVATED, e.timeStamp)); }

  function listen(target, type, fn, options) {
    target.addEventListener(type, fn, options);
    input.listeners.push([target, type, fn, options]);
  }
  input.listen = listen;
  input.after = after;

  var start = host.start;
  host.start = function () {
    if (host.started) return;
    listen(parent, 'pointerdown', onDown);
    listen(parent, 'pointermove', onMove);
    listen(parent, 'pointerup', onUp);
    listen(parent, 'pointercancel', onCancel);
    listen(parent, 'pointerenter', onEnter);
    listen(parent, 'pointerleave', onLeave);
    listen(parent, 'lostpointercapture', onLost);
    listen(parent, 'wheel', onWheel, { passive: false });
    listen(parent, 'keydown', onKeyDown);
    listen(parent, 'keyup', onKeyUp);
    listen(window, 'focus', onFocus);
    listen(window, 'blur', onBlur);
    start();
  };

  var teardown = host.teardown;
  host.teardown = function () {
    input.listeners.forEach(function (l) { l[0].removeEventListener(l[1], l[2], l[3]); });
    input.listeners = [];
    captured.clear();
    teardown();
  };
})(unoHost);
