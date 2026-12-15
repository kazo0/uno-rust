// requestAnimationFrame is the frame source; the Rust module never owns a loop.
// Each frame's Skia pixels are hashed so a static frame cannot pass as a run.
function startFrames() {
  var result = document.getElementById('result');
  var canvas = document.getElementById('frame');
  var ctx = canvas.getContext('2d');
  var w = canvas.width;
  var h = canvas.height;
  var img = ctx.createImageData(w, h);
  var n = 0;
  var hashes = new Set();

  function fnv(bytes) {
    var hash = 0x811c9dc5;
    for (var i = 0; i < bytes.length; i += 97) {
      hash ^= bytes[i];
      hash = Math.imul(hash, 0x01000193) >>> 0;
    }
    return hash;
  }

  function frame(ts) {
    window.__frames = Module._uno_frame(ts);
    var ptr = Module._uno_pixels();
    var bytes = Module.HEAPU8.subarray(ptr, ptr + w * h * 4);
    img.data.set(bytes);
    ctx.putImageData(img, 0, 0);
    hashes.add(fnv(bytes));
    n++;
    // Repaint the counter every frame: headless Chrome only emits compositor frames on change.
    result.textContent = 'frames=' + n + ' distinct=' + hashes.size;
    if (n < 120) {
      requestAnimationFrame(frame);
    } else {
      result.textContent = 'FRAMES=' + n + ' DISTINCT=' + hashes.size;
    }
  }
  requestAnimationFrame(frame);
}
