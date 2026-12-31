const NATIVE_HOST_NAME = "work.sottomano.browser_pages";
const EXTENSION_VERSION = browser.runtime.getManifest().version;

let nativePort = null;
let hostLink = { state: "connecting" };

function hostReportsVersions() {
  return hostLink.state === "answered";
}

function traceEvent(level, event, details = {}) {
  console[level]("sottomano:", event, details);
  if (nativePort !== null && hostReportsVersions()) {
    nativePort.postMessage({ kind: "trace", level, event, details: JSON.stringify(details) });
  }
}

function adoptComponentVersions(hostFrame) {
  hostLink = {
    state: "answered",
    hostVersion: hostFrame.host_version,
    shell: hostFrame.shell,
  };
}

function connectedNativePort() {
  if (nativePort !== null) {
    return nativePort;
  }
  const connectingPort = browser.runtime.connectNative(NATIVE_HOST_NAME);
  connectingPort.onMessage.addListener(followHostFrame);
  connectingPort.onDisconnect.addListener((disconnectedPort) => {
    if (nativePort !== disconnectedPort) {
      return;
    }
    nativePort = null;
    hostLink = {
      state: "disconnected",
      reason: disconnectedPort.error?.message ?? "the native host closed the connection",
    };
    traceEvent("warn", "native host disconnected", { reason: hostLink.reason });
    forgetHostState();
  });
  hostLink = { state: "connecting" };
  nativePort = connectingPort;
  return connectingPort;
}

function sendFrame(extensionFrame) {
  connectedNativePort().postMessage(extensionFrame);
}

browser.runtime.onMessage.addListener((pageRequest) => {
  if (pageRequest.request === "component-status") {
    return Promise.resolve({ extensionVersion: EXTENSION_VERSION, hostLink, newTabPlacement });
  }
});
