(() => {
  const REPO = 'rishabh98080/Cube';
  const RELEASES = `https://github.com/${REPO}/releases/latest`;
  const root = document.documentElement;
  const themeButton = document.getElementById('theme-toggle');
  const themeLabel = themeButton?.querySelector('.theme-label');
  const themeIcon = themeButton?.querySelector('.theme-icon');

  // Theme preference is intentionally local to the browser.
  const savedTheme = localStorage.getItem('cube-site-theme');
  if (savedTheme === 'light' || savedTheme === 'dark') root.dataset.theme = savedTheme;
  function syncThemeControl() {
    const light = root.dataset.theme === 'light';
    if (themeLabel) themeLabel.textContent = light ? 'Dark mode' : 'Light mode';
    if (themeIcon) themeIcon.textContent = light ? '☼' : '◐';
  }
  syncThemeControl();
  themeButton?.addEventListener('click', () => {
    root.dataset.theme = root.dataset.theme === 'light' ? 'dark' : 'light';
    localStorage.setItem('cube-site-theme', root.dataset.theme);
    syncThemeControl();
  });

  const menuButton = document.getElementById('menu-toggle');
  const nav = document.getElementById('main-nav');
  menuButton?.addEventListener('click', () => {
    const open = nav.classList.toggle('open');
    menuButton.setAttribute('aria-expanded', String(open));
  });
  nav?.querySelectorAll('a').forEach(a => a.addEventListener('click', () => {
    nav.classList.remove('open'); menuButton?.setAttribute('aria-expanded', 'false');
  }));

  const toast = document.getElementById('toast');
  let toastTimer;
  function showToast(message) {
    if (!toast) return;
    toast.textContent = message; toast.classList.add('show');
    clearTimeout(toastTimer); toastTimer = setTimeout(() => toast.classList.remove('show'), 1800);
  }
  document.querySelectorAll('.copy-btn').forEach(button => button.addEventListener('click', async () => {
    const source = document.getElementById(button.dataset.copy);
    if (!source) return;
    try { await navigator.clipboard.writeText(source.textContent.trim()); showToast('Command copied'); }
    catch { showToast('Clipboard unavailable — copy the command manually'); }
  }));

  const year = document.getElementById('year');
  if (year) year.textContent = new Date().getFullYear();
  const ua = navigator.userAgent.toLowerCase();
  const os = ua.includes('win') ? 'windows' : ua.includes('mac') ? 'macos' : 'linux';
  const primaryLabel = document.getElementById('primary-download-label');
  if (primaryLabel) primaryLabel.textContent = `Download for ${os === 'macos' ? 'macOS' : os[0].toUpperCase() + os.slice(1)}`;
  document.querySelectorAll('.download-card').forEach(card => {
    const recommended = card.dataset.platform === os;
    card.classList.toggle('is-recommended', recommended);
    const action = card.querySelector('.platform-download small');
    if (recommended && action) action.textContent = 'Recommended for your device';
  });

  // Resolve asset links from the latest public GitHub release; fallback links remain usable offline.
  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: 'application/vnd.github+json' } })
    .then(response => response.ok ? response.json() : null)
    .then(release => {
      if (!release || !Array.isArray(release.assets)) return;
      const assets = release.assets;
      const find = predicate => assets.find(asset => predicate(asset.name.toLowerCase()));
      const setLink = (id, predicate) => {
        const element = document.getElementById(id), asset = find(predicate);
        if (element && asset) element.href = asset.browser_download_url;
      };
      setLink('dl-deb', name => name.endsWith('.deb'));
      setLink('dl-rpm', name => name.endsWith('.rpm'));
      setLink('dl-linux-tar', name => name.includes('linux') && name.endsWith('.tar.gz'));
      setLink('dl-exe', name => name.endsWith('.exe'));
      setLink('dl-win-zip', name => name.includes('windows') && name.endsWith('.zip'));
      setLink('dl-mac-arm', name => name.includes('aarch64') && name.includes('darwin') && name.endsWith('.tar.gz'));
      setLink('dl-mac-intel', name => name.includes('x86_64') && name.includes('darwin') && name.endsWith('.tar.gz'));
      setLink('dl-primary-linux', name => name.endsWith('.deb') || (name.includes('linux') && name.endsWith('.tar.gz')));
      setLink('dl-primary-windows', name => name.endsWith('.exe') || (name.includes('windows') && name.endsWith('.zip')));
      setLink('dl-primary-macos', name => name.includes('darwin') && name.endsWith('.tar.gz')); 
      const deb = find(name => name.endsWith('.deb'));
      const mac = find(name => name.includes('aarch64') && name.includes('darwin') && name.endsWith('.tar.gz'));
      if (deb) document.getElementById('cmd-deb').textContent = `sudo dpkg -i ${deb.name}`;
      if (mac) document.getElementById('cmd-mac').textContent = `tar -xzf ${mac.name}`;
      const badge = document.getElementById('release-badge');
      if (badge && release.tag_name) badge.textContent = `${release.tag_name} · Native Rust application`;
      const version = document.getElementById('download-version-text');
      if (version && release.tag_name) version.textContent = `Latest release ${release.tag_name}. Choose a native build for your platform.`;
      const preferred = os === 'windows' ? find(n => n.endsWith('.exe')) || find(n => n.endsWith('.zip'))
        : os === 'macos' ? find(n => n.includes('darwin') && n.endsWith('.tar.gz'))
        : find(n => n.endsWith('.deb')) || find(n => n.includes('linux'));
      if (preferred) {
        document.getElementById('primary-download-btn').href = preferred.browser_download_url;
        const platformLink = document.getElementById(`dl-primary-${os}`);
        if (platformLink) platformLink.href = preferred.browser_download_url;
      }
    }).catch(() => { /* Release links gracefully fall back to GitHub's latest release page. */ });
})();
