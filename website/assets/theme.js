// Runs before the first paint, so that a stored theme never flashes.
try {
  const stored = localStorage.getItem('concord-theme');
  if (stored === 'light' || stored === 'dark') document.documentElement.dataset.theme = stored;
} catch {
  // Storage is not available: the theme of the system applies.
}
document.documentElement.classList.add('js');
