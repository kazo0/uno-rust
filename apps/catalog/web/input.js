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
// Text (10-04-2): the hidden textarea sits at the caret the core reports (set_ime_state) and
// is the only source of text. A non-composed `beforeinput` insertText becomes one Character;
// compositionstart/update/end become CompositionStart/Update and exactly one Commit or Cancel
// (the trailing `input` event is ignored, so either final event order commits once). Blur
// cancels an open composition. When the core ends one itself (it turned the IME off), the
// browser's composition ends too and nothing more of it is sent. Text crosses as UTF-16 through
// one owned staging buffer, at most 1 MiB, and is scrubbed after the call.
//
// Clipboard (10-04-2): Ctrl+C/X/V, Ctrl+Insert, Shift+Insert and Shift+Delete are not sent to the
// core; the trusted copy, cut and paste events that follow run the command inside a one-event
// clipboard scope (uno_clipboard_command), so the core reads the event's text/plain and its writes
// go to the event's clipboardData. A paste without text/plain is refused before the core could fall back
// to its own older clipboard; a cut first checks that the event can be written. Untrusted
// events are ignored. Counts are kept; payloads are never logged.
//
// Loaded after surface.js and pump.js; wraps start, frame and teardown.
(function (host) {
  'use strict';
  var K = {
    ENTER: 1, LEAVE: 2, MOVE: 3, DOWN: 4, UP: 5, WHEEL: 6, HWHEEL: 7, CANCEL: 8, CAPTURE_LOST: 9,
    KEY_DOWN: 10, KEY_UP: 11, ACTIVATED: 19, DEACTIVATED: 20,
  };
  var DEVICE = { touch: 0, pen: 1, mouse: 2 };
  var TEXT = { CHAR: 12, START: 13, UPDATE: 14, COMMIT: 15, CANCEL: 16 };
  var CLIP = { copy: 1, cut: 2, paste: 3 };
  var MAX_UNITS = 512 * 1024;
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
  // KeyboardEvent.key names that are no code, for keys without one (Uno BrowserVirtualKeyHelper.FromKey).
  var NAMED = { Shift: 16, Control: 17, Alt: 18, Meta: 91 };

  var parent = host.canvas.parentNode; // #uno-host
  parent.style.touchAction = 'none';
  parent.style.userSelect = 'none';
  // The keyboard focus target: a visually hidden textarea outside the tab order, moved to the
  // caret and the only source of text and composition.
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
    stats: { sent: 0, handled: 0, refused: 0, captures: 0, releases: 0, lost: 0, shortcuts: 0, composing: 0,
      chars: 0, starts: 0, updates: 0, commits: 0, cancels: 0, copies: 0, cuts: 0, pastes: 0, denied: 0,
      untrusted: 0, clipboardKeys: 0, imeMoves: 0 },
    listeners: [],
    composing: false,
    imeGeneration: -1,
    imeOffs: -1,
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
    placeIme();
    host.dispatchSignals();
    return result;
  }

  // Keeps the textarea at the caret rectangle the core last reported (window DIPs, which are
  // the host's untransformed CSS px), so IME candidates open next to the text.
  function placeIme() {
    var generation = Module._uno_ime_state(6);
    if (generation === input.imeGeneration) return;
    input.imeGeneration = generation;
    input.stats.imeMoves++;
    var offs = Module._uno_ime_state(7);
    if (offs !== input.imeOffs) {
      input.imeOffs = offs;
      if (input.composing) dropComposition();
    }
    if (Module._uno_ime_state(0) !== 1) return;
    sink.style.left = Module._uno_ime_state(1) + 'px';
    sink.style.top = Module._uno_ime_state(2) + 'px';
    sink.style.height = Math.max(1, Module._uno_ime_state(4)) + 'px';
  }

  // The core ended the composition and told its control. From here on the handlers send nothing of it,
  // whatever the browser still says. A blur ends it in the browser, but not inside of a composition
  // event: the browser would go on with the update it is in the middle of.
  var inComposition = false;
  function dropComposition() {
    input.composing = false;
    input.stats.cancels++;
    if (inComposition) setTimeout(endInBrowser, 0);
    else endInBrowser();
  }
  function endInBrowser() {
    if (input.composing || document.activeElement !== sink) return; // another one began, or a blur was first
    sink.blur(); // onSinkBlur clears the textarea
    sink.focus({ preventScroll: true });
  }
  // A timer of the app can have ended the composition since the page last looked, so look first.
  function composition(handler) {
    return function (e) {
      inComposition = true;
      placeIme();
      handler(e);
      inComposition = false;
    };
  }

  // At rest the textarea holds one selected space, so the browser always has a selection to
  // copy or cut (and fires those events); the space itself is never sent.
  function rest() {
    sink.value = ' ';
    sink.setSelectionRange(0, 1);
  }

  // Writes `text` (UTF-16) into the module's staging buffer; returns the unit count or -1.
  function stage(text) {
    var n = text.length;
    if (n === 0) return 0;
    if (n > MAX_UNITS) return -1;
    var ptr = Module._uno_input_text_buffer(n);
    if (!ptr) return -1;
    var units = new Uint16Array(Module.HEAPU8.buffer, ptr, n);
    for (var j = 0; j < n; j++) units[j] = text.charCodeAt(j);
    return n;
  }

  function sendText(kind, text, caret, time) {
    var n = stage(text);
    if (n < 0) { input.stats.refused++; return -1; }
    return after(Module._uno_input_text(kind, n, caret || 0, 0, time === undefined ? performance.now() : time));
  }

  // Editing keys an on-screen keyboard reports only as input (Uno BrowserInvisibleTextBoxViewExtension.ts
  // handles the line breaks; its input element also holds the text, so there the browser deletes).
  var EDIT_KEYS = { deleteContentBackward: VK.Backspace, insertLineBreak: VK.Enter, insertParagraph: VK.Enter };
  function onBeforeInput(e) {
    // Composition text arrives through the composition events (these are not cancelable).
    if (e.isComposing || /Composition/.test(e.inputType)) return;
    e.preventDefault();
    if (e.inputType === 'insertText' && e.data) { input.stats.chars++; sendText(TEXT.CHAR, e.data, 0, e.timeStamp); }
    var vk = EDIT_KEYS[e.inputType];
    if (!vk || vk === lastDown) return; // the key down that caused this edit was already sent
    after(Module._uno_input_key(K.KEY_DOWN, vk, 0, 0, e.timeStamp));
    after(Module._uno_input_key(K.KEY_UP, vk, 0, 0, e.timeStamp));
  }
  function onCompositionStart(e) {
    input.composing = true;
    input.stats.starts++;
    sendText(TEXT.START, '', 0, e.timeStamp);
  }
  function onCompositionUpdate(e) {
    if (!input.composing) return;
    input.stats.updates++;
    var data = e.data || '';
    sendText(TEXT.UPDATE, data, data.length, e.timeStamp);
  }
  function onCompositionEnd(e) {
    if (!input.composing) return;
    input.composing = false;
    // Chrome also ends an open composition this way when the textarea blurs (it commits the
    // text first); that is one commit like any other. Only a composition still open at blur is
    // cancelled (onSinkBlur).
    if (e.data) { input.stats.commits++; sendText(TEXT.COMMIT, e.data, 0, e.timeStamp); }
    else { input.stats.cancels++; sendText(TEXT.CANCEL, '', 0, e.timeStamp); }
    // The composed text (a password, perhaps) leaves the textarea once the browser is done with it.
    setTimeout(function () { if (!input.composing) rest(); }, 0);
  }
  function onInput() { if (!input.composing) rest(); }
  function onSinkBlur(e) {
    if (input.composing) {
      input.composing = false;
      input.stats.cancels++;
      sendText(TEXT.CANCEL, '', 0, e.timeStamp);
    }
    rest();
  }

  // Ctrl+C/X/V, Ctrl+Insert (copy), Shift+Insert (paste) and Shift+Delete (cut): let the browser
  // raise the trusted clipboard event instead of sending the key. The core would paste its own
  // older clipboard, and the text of a cut would be lost. Without an event the text stays.
  input.clipboardKey = function (kind, e) {
    var c = e.code || e.key, ctrl = e.ctrlKey || e.metaKey;
    if (e.altKey) return false;
    if (!(ctrl && (c === 'KeyC' || c === 'KeyX' || c === 'KeyV')) && !(c === 'Insert' && ctrl !== e.shiftKey)
      && !(c === 'Delete' && e.shiftKey && !ctrl)) return false;
    if (kind === K.KEY_DOWN) input.stats.clipboardKeys++;
    return true;
  };

  input.clipboardEvent = function (kind, e) {
    if (!e.isTrusted) { input.stats.untrusted++; return; }
    e.preventDefault();
    var data = e.clipboardData;
    if (!data) { input.stats.denied++; return; }
    var r;
    if (kind === CLIP.paste) {
      var text = Array.prototype.indexOf.call(data.types || [], 'text/plain') >= 0 ? data.getData('text/plain') : '';
      if (!text) { input.stats.denied++; return; } // never the core's older local clipboard
      var n = stage(text);
      if (n < 0) { input.stats.refused++; return; }
      r = after(Module._uno_clipboard_command(CLIP.paste, n, e.timeStamp));
      if (r === 1) input.stats.pastes++;
      return;
    }
    // Preflight: the event must accept a write before a cut removes anything.
    try { data.setData('text/plain', ''); data.clearData(); } catch (_) { input.stats.denied++; return; }
    r = after(Module._uno_clipboard_command(kind, 0, e.timeStamp));
    if (r === 1) {
      var ptr = Module._uno_clipboard_result_ptr(), len = Module._uno_clipboard_result_len();
      data.setData('text/plain', new TextDecoder('utf-16le').decode(Module.HEAPU8.slice(ptr, ptr + len * 2)));
      Module._uno_clipboard_clear();
      if (kind === CLIP.cut) input.stats.cuts++; else input.stats.copies++;
    }
  };
  function onCopy(e) { input.clipboardEvent(CLIP.copy, e); }
  function onCut(e) { input.clipboardEvent(CLIP.cut, e); }
  function onPaste(e) { input.clipboardEvent(CLIP.paste, e); }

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
    var c = e.code || e.key, ctrl = e.ctrlKey || e.metaKey;
    if (c === 'F5' || c === 'F11' || c === 'F12') return true;
    if (ctrl && e.shiftKey && (c === 'KeyI' || c === 'KeyJ' || c === 'KeyC' || c === 'KeyN' || c === 'KeyT')) return true;
    if (ctrl && (c === 'KeyR' || c === 'KeyL' || c === 'KeyT' || c === 'KeyW' || c === 'KeyN' || c === 'Tab'
      || c === 'PageUp' || c === 'PageDown')) return true;
    return e.altKey && (c === 'ArrowLeft' || c === 'ArrowRight' || c === 'F4');
  }

  var lastDown = 0; // the key of the last key down, while it is down and if the core got it
  var held = new Set(); // keys the core got a key down for and no key up yet
  function key(kind, e) {
    lastDown = 0;
    if (e.isComposing || e.keyCode === 229) { input.stats.composing++; return; } // the IME owns it
    // On-screen keyboards send some keys without a code. Only named keys are looked up by name: a
    // character arrives as text (Uno BrowserKeyboardInputSource.cs).
    var vk = VK[e.code] || (!e.code && e.key && e.key.length > 1 && (VK[e.key] || NAMED[e.key]));
    if (!vk) return;
    // Such a key up can follow a key down that the IME took.
    if (kind === K.KEY_UP && !held.delete(vk) && !e.code) return;
    if (browserShortcut(e)) { input.stats.shortcuts++; return; }
    if (input.clipboardKey && input.clipboardKey(kind, e)) return; // 10-04-2: copy/cut/paste
    if (kind === K.KEY_DOWN) { lastDown = vk; held.add(vk); }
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

  var frame = host.frame;
  var start = host.start;
  host.start = function () {
    if (host.started || !host.hasHost()) return;
    listen(parent, 'pointerdown', onDown);
    listen(parent, 'pointermove', onMove);
    listen(parent, 'pointerup', onUp);
    listen(parent, 'pointercancel', onCancel);
    listen(parent, 'pointerenter', onEnter);
    listen(parent, 'pointerleave', onLeave);
    listen(parent, 'lostpointercapture', onLost);
    listen(parent, 'wheel', onWheel, { passive: false });
    // The app shows its own flyout (Uno WebAssemblyWindowWrapper.ts prevents it on `window`).
    listen(parent, 'contextmenu', function (e) { e.preventDefault(); });
    listen(parent, 'keydown', onKeyDown);
    listen(parent, 'keyup', onKeyUp);
    listen(window, 'focus', onFocus);
    listen(window, 'blur', onBlur);
    listen(sink, 'beforeinput', onBeforeInput);
    listen(sink, 'input', onInput);
    listen(sink, 'compositionstart', composition(onCompositionStart));
    listen(sink, 'compositionupdate', composition(onCompositionUpdate));
    listen(sink, 'compositionend', composition(onCompositionEnd));
    listen(sink, 'blur', composition(onSinkBlur));
    listen(sink, 'copy', onCopy);
    listen(sink, 'cut', onCut);
    listen(sink, 'paste', onPaste);
    rest();
    // The core reports the caret after the layout of a frame, so a frame moves the textarea too.
    host.frame = function (now) {
      frame(now);
      placeIme();
    };
    start();
    // The keyboard works before the first click: the textarea takes the keys, and a page that
    // already has focus gets no window focus event, so the core is activated here.
    sink.focus({ preventScroll: true });
    if (document.hasFocus()) after(Module._uno_input_window(K.ACTIVATED, performance.now()));
  };

  var teardown = host.teardown;
  host.teardown = function () {
    input.listeners.forEach(function (l) { l[0].removeEventListener(l[1], l[2], l[3]); });
    input.listeners = [];
    captured.clear();
    held.clear();
    lastDown = 0;
    // A composition that is open ends with the app, and its text leaves the textarea. The listeners
    // are gone, so none of it is sent.
    input.composing = false;
    sink.blur();
    rest();
    input.imeGeneration = input.imeOffs = -1; // the next host counts from 0
    parent.style.cursor = '';
    host.frame = frame;
    teardown();
  };
})(unoHost);
