// The page Plaid sends a person to when they are done connecting a bank. It tells the app they are back and
// gets out of the way: a tab the app opened closes itself, and one it may not close says where to go.
(() => {
  'use strict';
  const inApp = new URLSearchParams(location.search).get('in') === 'app';
  history.replaceState(null, '', location.pathname); // the attempt's id has done its work
  if (inApp) {
    document.getElementById('where').textContent = 'The Brooklet window carries on by itself. You can close this tab.';
    return;
  }
  if (window.BroadcastChannel) new BroadcastChannel('brooklet-link').postMessage('back');
  document.getElementById('where').textContent = 'The tab you started from carries on by itself. You can close this one.';
  document.getElementById('open').hidden = false;
  setTimeout(() => window.close(), 300);
})();
