(function () {
  const REPO = "rishabh98080/RustCode";
  const RELEASE_FALLBACK = `https://github.com/${REPO}/releases/latest`;

  // Theme switcher for live editor mockup
  const mockup = document.getElementById("editor-mockup");
  document.querySelectorAll(".theme-switcher .pill").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".theme-switcher .pill").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      if (mockup) mockup.setAttribute("data-theme", btn.dataset.theme);
    });
  });

  // Toast helper
  const toast = document.getElementById("toast");
  let toastTimer;
  function showToast(msg) {
    if (!toast) return;
    toast.textContent = msg;
    toast.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove("show"), 2000);
  }

  // Copy install commands
  document.querySelectorAll(".copy-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const target = document.getElementById(btn.dataset.copy);
      if (!target) return;
      try {
        await navigator.clipboard.writeText(target.textContent.trim());
        showToast("Copied command to clipboard");
      } catch {
        showToast("Select and copy manually");
      }
    });
  });

  // Detect OS for primary hero download CTA
  const ua = (navigator.userAgent || "").toLowerCase();
  const primaryLabel = document.getElementById("primary-download-label");
  let osKey = "linux";
  if (ua.includes("win")) {
    osKey = "windows";
    if (primaryLabel) primaryLabel.textContent = "Download for Windows";
  } else if (ua.includes("mac")) {
    osKey = "macos";
    if (primaryLabel) primaryLabel.textContent = "Download for macOS";
  } else if (primaryLabel) {
    primaryLabel.textContent = "Download for Linux";
  }

  // Fetch latest GitHub Release assets dynamically
  fetch(`https://api.github.com/repos/${REPO}/releases/latest`)
    .then((r) => (r.ok ? r.json() : null))
    .then((data) => {
      if (!data || !Array.isArray(data.assets)) return;
      const tag = data.tag_name || "latest";
      const badge = document.getElementById("release-badge");
      if (badge) badge.textContent = `${tag} · Pure Rust · Zero Electron`;
      const verText = document.getElementById("download-version-text");
      if (verText) verText.textContent = `Latest release: ${tag} — native builds for Linux, Windows, and macOS.`;

      const findAsset = (pred) => data.assets.find((a) => pred(a.name.toLowerCase()));
      const map = [
        ["dl-deb", (n) => n.endsWith(".deb")],
        ["dl-rpm", (n) => n.endsWith(".rpm")],
        ["dl-linux-tar", (n) => n.includes("linux") && n.endsWith(".tar.gz")],
        ["dl-exe", (n) => n.endsWith(".exe")],
        ["dl-win-zip", (n) => n.includes("windows") && n.endsWith(".zip")],
        ["dl-mac-arm", (n) => n.includes("aarch64") && n.includes("darwin") && n.endsWith(".tar.gz")],
        ["dl-mac-intel", (n) => n.includes("x86_64") && n.includes("darwin") && n.endsWith(".tar.gz")],
      ];

      for (const [id, pred] of map) {
        const el = document.getElementById(id);
        const asset = findAsset(pred);
        if (el) el.href = asset ? asset.browser_download_url : RELEASE_FALLBACK;
      }

      const deb = findAsset((n) => n.endsWith(".deb"));
      if (deb) {
        const cmdDeb = document.getElementById("cmd-deb");
        if (cmdDeb) cmdDeb.textContent = `sudo dpkg -i ${deb.name}`;
      }
      const macArm = findAsset((n) => n.includes("aarch64") && n.includes("darwin"));
      if (macArm) {
        const cmdMac = document.getElementById("cmd-mac");
        if (cmdMac) cmdMac.textContent = `tar -xzf ${macArm.name}`;
      }

      const primaryBtn = document.getElementById("primary-download-btn");
      if (primaryBtn) {
        const preferred =
          osKey === "windows"
            ? findAsset((n) => n.endsWith(".exe")) || findAsset((n) => n.endsWith(".zip"))
            : osKey === "macos"
            ? findAsset((n) => n.includes("darwin") && n.endsWith(".tar.gz"))
            : findAsset((n) => n.endsWith(".deb")) || findAsset((n) => n.includes("linux"));
        if (preferred) primaryBtn.href = preferred.browser_download_url;
      }
    })
    .catch(() => {
      // Fallback links already point to GitHub Releases latest
    });
})();
