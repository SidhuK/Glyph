(function () {
  var host = window.webkit.messageHandlers.glyphEmbed;
  function tell(report) {
    host.postMessage(JSON.stringify(report));
  }
  function fail(reason) {
    tell({ failed: String((reason && reason.message) || reason || "Script error") });
  }
  var last = -1;
  var waiting = false;
  function measure() {
    waiting = false;
    var root = document.documentElement;
    var body = document.body;
    var height = Math.max(body.scrollHeight, body.offsetHeight, root.offsetHeight);
    if (height === last) return;
    last = height;
    tell({ height: height });
  }
  function soon() {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(measure);
  }
  window.addEventListener("error", function (event) {
    fail(event.message);
  });
  window.addEventListener("unhandledrejection", function (event) {
    fail(event.reason);
  });
  document.addEventListener("DOMContentLoaded", function () {
    new ResizeObserver(soon).observe(document.body);
    new MutationObserver(soon).observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      characterData: true,
    });
    measure();
  });
  window.addEventListener("load", soon);
})();
