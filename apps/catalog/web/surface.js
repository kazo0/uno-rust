// Presentation (10-02): the single requestAnimationFrame owner and two separate canvases under
// the stable #uno-host parent. Raster frames are copied into the 2D canvas (#uno-canvas); WebGL2
// frames are drawn by Ganesh into #uno-gl, which only Emscripten ever gets a context for. A
// failure before or after WebGL acquisition, or a context loss, presents raster from the same
// content root; restoration rebuilds GPU state and repaints.
//
// Loaded before the generated glue (build.ps1 injects it at the optional-scripts marker). It
// replaces the requestFrame, frame and present slots and wraps start and teardown.
//
//   ?backend=webgl   request WebGL2 (raster while unavailable or lost)
//   ?backend=raster  force raster (the default)
(function () {
  'use strict';
  var host = unoHost;
  var RASTER = 1, WEBGL = 2;
  var wanted = new URLSearchParams(location.search).get('backend') === 'webgl' ? WEBGL : RASTER;
  var parent = host.canvas.parentNode;
  var raster = host.canvas;
  var glCanvas = document.createElement('canvas');
  glCanvas.id = 'uno-gl';
  glCanvas.width = 1; glCanvas.height = 1;
  glCanvas.style.cssText = 'position:absolute;left:0;top:0;width:100%;height:100%;display:none';
  parent.insertBefore(glCanvas, raster.nextSibling);
  var rasterPresent = host.present;

  var s = host.surface = {
    wanted: wanted,
    backend: 0,
    generation: 0,
    lost: false,
    raf: 0,
    requests: 0,      // rAF registrations
    coalesced: 0,     // requests folded into the outstanding callback
    callbacks: 0,     // rAF callbacks run
    events: [],       // surface transitions, for evidence
    frames: [],       // last 256 { t, id, backend, generation }
    width: 1024,      // the module's window in DIPs (F3)
    height: 720,
    dpr: window.devicePixelRatio || 1,
    // Test hooks (diagnostic runs): called inside the rAF callback around the module call.
    hooks: { beforeFrame: null, afterFrame: null },
    listeners: [],
  };

  // Frozen golden-case captures (--case <stem>) pin the fixed 1024x720 window the cases were
  // captured at; they must never observe a viewport-driven resize (F3). The host element is pinned
  // to the same box so the presented canvas is never CSS-scaled against its backing store.
  var pinned = Array.isArray(Module.arguments) && Module.arguments.indexOf('--case') >= 0;
  if (pinned) {
    parent.style.width = '1024px';
    parent.style.height = '720px';
  }

  function note(what) {
    s.events.push({ what: what, backend: s.backend, generation: s.generation, t: performance.now() });
  }

  function show(backend) {
    glCanvas.style.display = backend === WEBGL ? 'block' : 'none';
    raster.style.visibility = backend === WEBGL ? 'hidden' : 'visible';
  }

  // Reads the renderer the module actually uses; never trusts the request.
  function sync() {
    s.backend = Module._uno_surface_backend();
    s.generation = Module._uno_surface_generation();
    show(s.backend);
    return s.backend;
  }

  function cancel() {
    if (s.raf) cancelAnimationFrame(s.raf);
    s.raf = 0;
    host.frameRequested = false;
  }

  // One outstanding callback: repeated requests before it runs are coalesced.
  host.requestFrame = function () {
    if (s.raf) { s.coalesced++; return; }
    if (document.hidden || !host.started) return;
    s.requests++;
    host.frameRequested = true;
    s.raf = requestAnimationFrame(host.frame);
  };

  host.frame = function (now) {
    // A DPR change can arrive with no event at all under emulation (F3): a real browser pairs it
    // with a resize event the observer catches, and this per-frame check is the safety net.
    if ((window.devicePixelRatio || 1) !== s.dpr) requery();
    // Clear before calling into the module, so a request made during the frame registers anew.
    s.raf = 0;
    host.frameRequested = false;
    s.callbacks++;
    if (s.hooks.beforeFrame) s.hooks.beforeFrame(now);
    var id = Module._uno_frame(now);
    if (id > 0) host.present();
    var record = { t: now, id: id, backend: s.backend, generation: s.generation };
    s.frames.push(record);
    if (s.frames.length > 256) s.frames.shift();
    if (s.hooks.afterFrame) s.hooks.afterFrame(record);
    host.dispatchSignals();
  };

  // Raster copies the readback (rasterPresent re-reads HEAPU8 after the module call, so a grown
  // heap is never read through a stale view). WebGL frames are already on #uno-gl.
  host.present = function () {
    if (sync() === WEBGL) { host.presented++; return; }
    rasterPresent();
  };

  // DPR or size change (F3): the host element fills the window (index.html), so the module's
  // window follows the viewport in DIPs at the current DPR; case mode keeps the frozen captures'
  // fixed 1024x720 window. The module re-sizes the backing store once; snapshots carry the scale.
  function requery() {
    var dpr = window.devicePixelRatio || 1;
    var w = pinned ? 1024 : parent.clientWidth;
    var h = pinned ? 720 : parent.clientHeight;
    watchDpr();
    if (!w || !h) return; // not laid out yet; the observer's next callback resizes
    if (dpr !== s.dpr || w !== s.width || h !== s.height) {
      s.dpr = dpr; s.width = w; s.height = h;
      if (host.resize(w, h, dpr) !== 0) note('resize-rejected');
      else note('resize');
      host.dispatchSignals();
    }
  }
  var dprQuery = null;
  function watchDpr() {
    if (dprQuery) dprQuery.removeEventListener('change', requery);
    dprQuery = matchMedia('(resolution: ' + (window.devicePixelRatio || 1) + 'dppx)');
    dprQuery.addEventListener('change', requery);
  }
  // Viewport-driven resizing (F3): a ResizeObserver on the host element (a window resize event as
  // the fallback) reaches requery, which owns the one _uno_resize call.
  var resizeObserver = null;
  function watchSize() {
    if (pinned) return;
    if (window.ResizeObserver) {
      resizeObserver = new ResizeObserver(requery);
      resizeObserver.observe(parent);
    } else {
      listen(window, 'resize', requery);
    }
  }

  function listen(target, type, fn) {
    target.addEventListener(type, fn);
    s.listeners.push([target, type, fn]);
  }

  function onLost(e) {
    e.preventDefault(); // required for webglcontextrestored
    s.lost = true;
    cancel(); // the outstanding callback belongs to the lost generation
    Module._uno_surface_lost();
    sync();
    note('lost');
    host.dispatchSignals(); // a raster frame from the same root
  }

  function onRestored() {
    s.lost = false;
    requery();
    Module._uno_surface_restored();
    sync();
    note(s.backend === WEBGL ? 'restored' : 'restore-failed');
    host.dispatchSignals(); // a full repaint on the rebuilt surface
  }

  // Hidden: drop the outstanding callback. Shown: requery size and scale; index.html's own
  // listener then reaches the scheduler slot (onVisibility), which asks for the fresh frame.
  function onVisibility() {
    if (document.hidden) cancel();
    else requery();
  }

  var start = host.start;
  host.start = function () {
    if (host.started) return;
    listen(glCanvas, 'webglcontextlost', onLost);
    listen(glCanvas, 'webglcontextrestored', onRestored);
    listen(document, 'visibilitychange', onVisibility);
    watchDpr();
    watchSize();
    Module._uno_surface_set_backend(wanted === WEBGL ? 1 : 0);
    sync();
    note(wanted === WEBGL && s.backend !== WEBGL ? 'webgl-unavailable' : 'start');
    start();
  };

  var teardown = host.teardown;
  host.teardown = function () {
    cancel();
    s.listeners.forEach(function (l) { l[0].removeEventListener(l[1], l[2]); });
    s.listeners = [];
    if (resizeObserver) { resizeObserver.disconnect(); resizeObserver = null; }
    if (dprQuery) dprQuery.removeEventListener('change', requery);
    dprQuery = null;
    s.hooks.beforeFrame = s.hooks.afterFrame = null;
    teardown();
    // The next host has its first size again.
    s.width = 1024; s.height = 720; s.dpr = window.devicePixelRatio || 1;
    s.lost = false;
  };

  // Evidence: dimensions and the GL renderer, read from the context only while WebGL presents
  // (asking a raster-only canvas for a context would create one).
  s.info = function () {
    var info = {
      backend: sync(), generation: s.generation, dpr: window.devicePixelRatio || 1,
      raster: { width: raster.width, height: raster.height },
      gl: { width: glCanvas.width, height: glCanvas.height },
      frame: { width: Module._uno_frame_width(), height: Module._uno_frame_height() },
    };
    if (s.backend === WEBGL) {
      var ctx = glCanvas.getContext('webgl2');
      var debug = ctx.getExtension('WEBGL_debug_renderer_info');
      info.gl.renderer = debug ? ctx.getParameter(debug.UNMASKED_RENDERER_WEBGL) : ctx.getParameter(ctx.RENDERER);
      info.gl.vendor = debug ? ctx.getParameter(debug.UNMASKED_VENDOR_WEBGL) : ctx.getParameter(ctx.VENDOR);
      info.gl.version = ctx.getParameter(ctx.VERSION);
      info.gl.drawingBuffer = { width: ctx.drawingBufferWidth, height: ctx.drawingBufferHeight };
      info.gl.attributes = ctx.getContextAttributes();
      info.gl.interface = ['none', 'native', 'assembled'][Module._uno_surface_gl_info(0)] || 'unknown';
      info.gl.fbo = Module._uno_surface_gl_info(1);
      info.gl.samples = Module._uno_surface_gl_info(2);
      info.gl.stencil = Module._uno_surface_gl_info(3);
    }
    return info;
  };
})();
