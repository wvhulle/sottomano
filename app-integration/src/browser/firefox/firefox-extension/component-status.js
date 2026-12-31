const STATUS_REFRESH_MILLISECONDS = 1000;

function hostVersionText(hostLink) {
  switch (hostLink.state) {
    case "answered":
      return hostLink.hostVersion;
    case "disconnected":
      return `not connected: ${hostLink.reason}`;
    default:
      return "no version reported, it may be too old";
  }
}

function shellVersionText(hostLink) {
  if (hostLink.state !== "answered") {
    return "unknown without the native host";
  }
  return hostLink.shell.state === "answered"
    ? hostLink.shell.version
    : `no answer: ${hostLink.shell.reason}`;
}

function releaseNumber(componentVersion) {
  return componentVersion.split(".").slice(0, 3).join(".");
}

function versionVerdict(extensionVersion, hostLink) {
  if (hostLink.state !== "answered" || hostLink.shell.state !== "answered") {
    return "Some versions are unknown. Update or start the parts that do not answer, then restart Firefox.";
  }
  const releaseNumbers = [extensionVersion, hostLink.hostVersion, hostLink.shell.version].map(
    releaseNumber,
  );
  return new Set(releaseNumbers).size === 1
    ? "All parts have the same version."
    : "The versions differ, so some features may not work. Update the older parts, then restart Firefox.";
}

function showText(elementId, shownText) {
  const statusElement = document.getElementById(elementId);
  if (statusElement.textContent !== shownText) {
    statusElement.textContent = shownText;
  }
}

async function showComponentStatus() {
  const { extensionVersion, hostLink, newTabPlacement } = await browser.runtime.sendMessage({
    request: "component-status",
  });
  showText("extension-version", extensionVersion);
  showText("host-version", hostVersionText(hostLink));
  showText("shell-version", shellVersionText(hostLink));
  showText(
    "new-tab-placement",
    newTabPlacement === "own-window" ? "move to their own window" : "stay in the same window",
  );
  showText("version-verdict", versionVerdict(extensionVersion, hostLink));
}

showComponentStatus();
setInterval(showComponentStatus, STATUS_REFRESH_MILLISECONDS);
