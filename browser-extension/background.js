const NATIVE_HOST_NAME = "work.sottomano.browser_pages";
const REPORTED_TAB_PROPERTIES = ["title", "url", "favIconUrl", "audible", "mutedInfo", "status"];

let nativePort = null;
let reportRunning = false;
let reportRequested = false;

function followHostFrame(hostFrame) {
  if (hostFrame.kind === "set-tab-muted") {
    browser.tabs.update(hostFrame.tab_id, { muted: hostFrame.muted });
  }
}

function connectedNativePort() {
  if (nativePort !== null) {
    return nativePort;
  }
  const connectingPort = browser.runtime.connectNative(NATIVE_HOST_NAME);
  connectingPort.onMessage.addListener(followHostFrame);
  connectingPort.onDisconnect.addListener((disconnectedPort) => {
    if (disconnectedPort.error) {
      console.warn("sottomano native host disconnected:", disconnectedPort.error.message);
    }
    if (nativePort === disconnectedPort) {
      nativePort = null;
    }
  });
  nativePort = connectingPort;
  return connectingPort;
}

function sendFrame(extensionFrame) {
  connectedNativePort().postMessage(extensionFrame);
}

function pageHost(pageUrl) {
  try {
    const parsedUrl = new URL(pageUrl);
    return ["http:", "https:"].includes(parsedUrl.protocol) ? parsedUrl.host : "";
  } catch {
    return "";
  }
}

async function containerNamesByStore() {
  try {
    const containerIdentities = await browser.contextualIdentities.query({});
    return new Map(
      containerIdentities.map((containerIdentity) => [
        containerIdentity.cookieStoreId,
        containerIdentity.name,
      ]),
    );
  } catch {
    return new Map();
  }
}

async function reportOpenPages() {
  const [activeTabs, containerNames] = await Promise.all([
    browser.tabs.query({ active: true }),
    containerNamesByStore(),
  ]);
  sendFrame({
    kind: "open-pages",
    pages: activeTabs.map((activeTab) => ({
      tab_id: activeTab.id,
      window_title: activeTab.title ?? "",
      host: pageHost(activeTab.url ?? ""),
      favicon_url: activeTab.favIconUrl ?? "",
      audible: activeTab.audible ?? false,
      muted: activeTab.mutedInfo?.muted ?? false,
      container_name: containerNames.get(activeTab.cookieStoreId) ?? "",
      private: activeTab.incognito,
    })),
  });
}

async function requestPageReport() {
  reportRequested = true;
  if (reportRunning) {
    return;
  }
  reportRunning = true;
  while (reportRequested) {
    reportRequested = false;
    await reportOpenPages();
  }
  reportRunning = false;
}

function downloadFileName(downloadPath) {
  return downloadPath.split(/[\\/]/).pop();
}

async function reportDownloadChange(downloadDelta) {
  if (downloadDelta.state === undefined) {
    return;
  }
  const [changedDownload] = await browser.downloads.search({ id: downloadDelta.id });
  if (changedDownload === undefined) {
    return;
  }
  const downloadFrame = {
    kind: "download",
    download_id: changedDownload.id,
    file_name: downloadFileName(changedDownload.filename),
  };
  if (downloadDelta.state.current === "complete") {
    sendFrame({ ...downloadFrame, stage: "finished" });
  } else if (downloadDelta.state.current === "interrupted") {
    sendFrame({
      ...downloadFrame,
      stage: { failed: { failure_reason: changedDownload.error ?? "interrupted" } },
    });
  }
}

browser.tabs.onUpdated.addListener(requestPageReport, { properties: REPORTED_TAB_PROPERTIES });
browser.tabs.onActivated.addListener(requestPageReport);
browser.tabs.onRemoved.addListener(requestPageReport);
browser.tabs.onAttached.addListener(requestPageReport);
browser.windows.onCreated.addListener(requestPageReport);
browser.windows.onRemoved.addListener(requestPageReport);
browser.downloads.onCreated.addListener((createdDownload) =>
  sendFrame({
    kind: "download",
    download_id: createdDownload.id,
    file_name: downloadFileName(createdDownload.filename),
    stage: "started",
  }),
);
browser.downloads.onChanged.addListener(reportDownloadChange);

requestPageReport();
