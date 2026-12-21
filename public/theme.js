// Sets light or dark before the page paints: your saved choice, or else what this computer is set to.
(function () {
  var theme = null;
  try { theme = localStorage.getItem('brooklet-theme'); } catch (e) { /* private mode */ }
  if (theme !== 'dark' && theme !== 'light') {
    theme = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  document.documentElement.setAttribute('data-theme', theme);
})();
