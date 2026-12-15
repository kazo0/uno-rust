// requestAnimationFrame is the frame source; the Rust module never owns a loop.
function startFrames() {
  var result = document.getElementById('result');
  var n = 0;
  function frame(ts) {
    window.__frames = Module._uno_frame(ts);
    n++;
    // Repaint the counter every frame: headless Chrome only emits compositor frames on change.
    result.textContent = 'frames=' + n;
    if (n < 120) {
      requestAnimationFrame(frame);
    } else {
      result.textContent = 'FRAMES=' + n;
    }
  }
  requestAnimationFrame(frame);
}
