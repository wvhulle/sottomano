const DOWNLOAD_PROGRESS_INTERVAL_MILLISECONDS = 1000;
const WINDOW_MARKER_FRAME = "\u2063";
const WINDOW_MARKER_DIGITS = ["\u200B", "\u200C", "\u200D", "\u2060"];
const REPORTED_TAB_PROPERTIES = [
  "title",
  "url",
  "favIconUrl",
  "audible",
  "mutedInfo",
  "status",
  "sharingState",
  "attention",
  "discarded",
  "isArticle",
];

let lastReportedPages = null;
let downloadProgressTimer = null;
const downloadWindows = new Map();
const bytesAtLastResume = new Map();
let reportRunning = false;
let reportRequested = false;
let newTabPlacement = "same-window";

function followHostFrame(hostFrame) {
  switch (hostFrame.kind) {
    case "component-versions":
      adoptComponentVersions(hostFrame);
      break;
    case "tab-command":
      followTabCommand(hostFrame);
      break;
    case "new-tab-placement":
      newTabPlacement = hostFrame.placement;
      traceEvent("info", "new tab placement adopted", { placement: newTabPlacement });
      break;
    case "open-window":
      openWindow(hostFrame);
      break;
    case "reopen-window":
      reopenClosedWindow();
      break;
    case "download-command":
      followDownloadCommand(hostFrame);
      break;
  }
}

async function openWindow(hostFrame) {
  const windowDetails = {};
  if (hostFrame.page.content === "address") {
    windowDetails.url = hostFrame.page.url;
  }
  if (hostFrame.context.origin === "like-tab") {
    try {
      const originTab = await browser.tabs.get(hostFrame.context.tab_id);
      if (originTab.incognito) {
        windowDetails.incognito = true;
      } else {
        windowDetails.cookieStoreId = originTab.cookieStoreId;
      }
    } catch (originFailure) {
      traceEvent("warn", "found no tab to open a window like", { failure: String(originFailure) });
    }
  }
  try {
    await browser.windows.create(windowDetails);
  } catch (openFailure) {
    traceEvent("warn", "could not open a window", { failure: String(openFailure) });
  }
}

async function reopenClosedWindow() {
  try {
    await browser.sessions.restore();
  } catch (restoreFailure) {
    traceEvent("warn", "could not reopen a closed window", { failure: String(restoreFailure) });
  }
}

async function retryDownload(downloadId) {
  const [failedDownload] = await browser.downloads.search({ id: downloadId });
  if (failedDownload === undefined) {
    traceEvent("warn", "found no download to retry", { downloadId });
    return;
  }
  const sourceWindowId = await downloadingWindowId(failedDownload);
  const progressedSinceResume =
    failedDownload.bytesReceived > (bytesAtLastResume.get(downloadId) ?? 0);
  if (failedDownload.canResume && progressedSinceResume) {
    bytesAtLastResume.set(downloadId, failedDownload.bytesReceived);
    downloadWindows.set(downloadId, sourceWindowId);
    await browser.downloads.resume(downloadId);
    return;
  }
  bytesAtLastResume.delete(downloadId);
  const retryOptions = {
    url: failedDownload.url,
    filename: downloadFileName(failedDownload.filename),
  };
  if (failedDownload.referrer) {
    retryOptions.headers = [{ name: "Referer", value: failedDownload.referrer }];
  }
  if (failedDownload.incognito) {
    retryOptions.incognito = true;
  } else if (failedDownload.cookieStoreId) {
    retryOptions.cookieStoreId = failedDownload.cookieStoreId;
  }
  const restartedId = await browser.downloads.download(retryOptions);
  downloadWindows.set(restartedId, sourceWindowId);
  requestPageReport();
}

async function followDownloadCommand(hostFrame) {
  try {
    switch (hostFrame.command) {
      case "cancel":
        await browser.downloads.cancel(hostFrame.download_id);
        break;
      case "retry":
        await retryDownload(hostFrame.download_id);
        break;
      case "show-in-folder":
        await browser.downloads.show(hostFrame.download_id);
        break;
    }
  } catch (commandFailure) {
    traceEvent("warn", "download command failed", {
      command: hostFrame.command,
      downloadId: hostFrame.download_id,
      failure: String(commandFailure),
    });
  }
}

function followTabCommand(hostFrame) {
  switch (hostFrame.command) {
    case "mute":
      browser.tabs.update(hostFrame.tab_id, { muted: true });
      break;
    case "unmute":
      browser.tabs.update(hostFrame.tab_id, { muted: false });
      break;
    case "reload":
      browser.tabs.reload(hostFrame.tab_id);
      break;
  }
}

function forgetHostState() {
  lastReportedPages = null;
  newTabPlacement = "same-window";
}

function windowMarker(windowId) {
  let digits = "";
  let remaining = windowId;
  do {
    digits = WINDOW_MARKER_DIGITS[remaining % WINDOW_MARKER_DIGITS.length] + digits;
    remaining = Math.floor(remaining / WINDOW_MARKER_DIGITS.length);
  } while (remaining > 0);
  return WINDOW_MARKER_FRAME + digits + WINDOW_MARKER_FRAME;
}

async function markWindow(windowId) {
  try {
    await browser.windows.update(windowId, { titlePreface: windowMarker(windowId) });
  } catch (markFailure) {
    traceEvent("warn", "could not mark a window", { windowId, failure: String(markFailure) });
  }
}

async function markOpenWindows() {
  const openWindows = await browser.windows.getAll();
  await Promise.all(openWindows.map((openWindow) => markWindow(openWindow.id)));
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

function tabSound(reportedTab) {
  if (reportedTab.mutedInfo?.muted) {
    return "muted";
  }
  return reportedTab.audible ? "audible" : "silent";
}

function screenShare(sharingState) {
  switch (sharingState?.screen) {
    case "Screen":
      return "screen";
    case "Window":
      return "window";
    case "Application":
      return "application";
    default:
      return "off";
  }
}

function readerMode(reportedTab) {
  if (reportedTab.isInReaderMode) {
    return "on";
  }
  return reportedTab.isArticle ? "off" : "unavailable";
}

async function zoomPercent(tabId) {
  try {
    return Math.round((await browser.tabs.getZoom(tabId)) * 100);
  } catch {
    return 100;
  }
}

function emptyWindowDownloads() {
  return { active: 0, receivedBytes: 0, totalBytes: 0 };
}

function downloadsByWindow(runningDownloads) {
  const windowDownloads = new Map();
  runningDownloads.forEach((runningDownload) => {
    const windowId = downloadWindows.get(runningDownload.id);
    if (windowId === undefined) {
      return;
    }
    const tally = windowDownloads.get(windowId) ?? emptyWindowDownloads();
    tally.active += 1;
    tally.receivedBytes += runningDownload.bytesReceived;
    tally.totalBytes += runningDownload.totalBytes > 0 ? runningDownload.totalBytes : 0;
    windowDownloads.set(windowId, tally);
  });
  return windowDownloads;
}

function sendDownloadFrame(reportedDownload, windowId, stage) {
  sendFrame({
    kind: "download",
    download_id: reportedDownload.id,
    file_name: downloadFileName(reportedDownload.filename),
    file_path: reportedDownload.filename,
    origin: { source: "window", window_id: windowId },
    stage,
  });
}

function sendRunningDownloads(runningDownloads) {
  if (!hostReportsVersions()) {
    return;
  }
  runningDownloads.forEach((runningDownload) => {
    const windowId = downloadWindows.get(runningDownload.id);
    if (windowId === undefined) {
      return;
    }
    sendDownloadFrame(runningDownload, windowId, {
      running: {
        received: runningDownload.bytesReceived,
        total: Math.max(runningDownload.totalBytes, 0),
      },
    });
  });
}

function followDownloadProgress(runningDownloads) {
  if (runningDownloads.length > 0 && downloadProgressTimer === null) {
    downloadProgressTimer = setInterval(requestPageReport, DOWNLOAD_PROGRESS_INTERVAL_MILLISECONDS);
  } else if (runningDownloads.length === 0 && downloadProgressTimer !== null) {
    clearInterval(downloadProgressTimer);
    downloadProgressTimer = null;
  }
}

async function reportOpenPages() {
  const [activeTabs, containerNames, runningDownloads] = await Promise.all([
    browser.tabs.query({ active: true }),
    containerNamesByStore(),
    browser.downloads.search({ state: "in_progress" }),
  ]);
  followDownloadProgress(runningDownloads);
  sendRunningDownloads(runningDownloads);
  const windowDownloads = downloadsByWindow(runningDownloads);
  const zoomPercents = await Promise.all(activeTabs.map((activeTab) => zoomPercent(activeTab.id)));
  const openPagesFrame = {
    kind: "open-pages",
    extension_version: EXTENSION_VERSION,
    pages: activeTabs.map((activeTab, tabIndex) => {
      const pageDownloads = windowDownloads.get(activeTab.windowId) ?? emptyWindowDownloads();
      return {
        tab_id: activeTab.id,
        window_id: activeTab.windowId,
        window_title: activeTab.title ?? "",
        host: pageHost(activeTab.url ?? ""),
        url: activeTab.url ?? "",
        favicon_url: activeTab.favIconUrl ?? "",
        sound: tabSound(activeTab),
        container_name: containerNames.get(activeTab.cookieStoreId) ?? "",
        privacy: activeTab.incognito ? "private" : "regular",
        captures: {
          camera: activeTab.sharingState?.camera ?? false,
          microphone: activeTab.sharingState?.microphone ?? false,
          screen: activeTab.sharingState?.screen !== undefined,
        },
        load: activeTab.status === "loading" ? "loading" : "loaded",
        attention: activeTab.attention ? "requested" : "calm",
        residence: activeTab.discarded ? "unloaded" : "loaded",
        screen_share: screenShare(activeTab.sharingState),
        zoom_percent: zoomPercents[tabIndex],
        reader_mode: readerMode(activeTab),
        downloads: {
          active: pageDownloads.active,
          received: pageDownloads.receivedBytes,
          total: pageDownloads.totalBytes,
        },
      };
    }),
  };
  const reportedPages = JSON.stringify(openPagesFrame);
  if (reportedPages === lastReportedPages) {
    return;
  }
  lastReportedPages = reportedPages;
  sendFrame(openPagesFrame);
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

function endedStage(changedDownload) {
  if (changedDownload.state === "complete") {
    return "finished";
  }
  if (changedDownload.error === "USER_CANCELED") {
    return "cancelled";
  }
  return { failed: { failure_reason: changedDownload.error ?? "interrupted" } };
}

async function reportDownloadChange(downloadDelta) {
  if (downloadDelta.state === undefined) {
    return;
  }
  const [changedDownload] = await browser.downloads.search({ id: downloadDelta.id });
  if (changedDownload === undefined) {
    return;
  }
  if (changedDownload.state !== "in_progress") {
    const windowId =
      downloadWindows.get(changedDownload.id) ?? (await downloadingWindowId(changedDownload));
    if (!changedDownload.paused) {
      downloadWindows.delete(changedDownload.id);
    }
    const stage = endedStage(changedDownload);
    traceEvent("info", "download ended", { downloadId: changedDownload.id, windowId, stage });
    if (stage !== "cancelled" || hostReportsVersions()) {
      sendDownloadFrame(changedDownload, windowId, stage);
    }
  }
  requestPageReport();
}

async function moveTabToOwnWindow(createdTab) {
  const tabPlace = { tabId: createdTab.id, windowId: createdTab.windowId };
  if (newTabPlacement !== "own-window") {
    traceEvent("debug", "new tab stays in its window", { ...tabPlace, placement: newTabPlacement });
    return;
  }
  try {
    const windowTabs = await browser.tabs.query({ windowId: createdTab.windowId });
    if (windowTabs.length > 1) {
      const ownWindow = await browser.windows.create({ tabId: createdTab.id });
      traceEvent("info", "new tab moved to its own window", {
        ...tabPlace,
        ownWindowId: ownWindow.id,
      });
    }
  } catch (moveFailure) {
    traceEvent("warn", "could not move a new tab to its own window", {
      ...tabPlace,
      failure: String(moveFailure),
    });
  }
}

browser.tabs.onCreated.addListener(moveTabToOwnWindow);
browser.tabs.onUpdated.addListener(requestPageReport, { properties: REPORTED_TAB_PROPERTIES });
browser.tabs.onActivated.addListener(requestPageReport);
browser.tabs.onZoomChange.addListener(requestPageReport);
browser.tabs.onRemoved.addListener(requestPageReport);
browser.tabs.onAttached.addListener(requestPageReport);
browser.windows.onCreated.addListener((createdWindow) => {
  markWindow(createdWindow.id);
  requestPageReport();
});
browser.windows.onRemoved.addListener(requestPageReport);
async function downloadingWindowId(createdDownload) {
  const allTabs = await browser.tabs.query({});
  const referringTab = allTabs.find((openTab) => openTab.url === createdDownload.referrer);
  if (referringTab !== undefined) {
    return referringTab.windowId;
  }
  const focusedWindow = await browser.windows.getLastFocused();
  return focusedWindow.id;
}

async function reportDownloadStart(createdDownload) {
  const windowId = await downloadingWindowId(createdDownload);
  if (!downloadWindows.has(createdDownload.id)) {
    downloadWindows.set(createdDownload.id, windowId);
  }
  traceEvent("info", "download started", { downloadId: createdDownload.id, windowId });
  requestPageReport();
}

browser.downloads.onCreated.addListener(reportDownloadStart);
browser.downloads.onChanged.addListener(reportDownloadChange);

markOpenWindows();
requestPageReport();
