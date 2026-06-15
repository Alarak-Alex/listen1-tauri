/* global window, document */
/*
 * Tauri Bridge - Replaces Electron IPC for the Listen1 desktop app
 * Provides a clean API for invoking Tauri commands and handling events.
 * Loaded as a regular script (non-module) for maximum compatibility.
 */

const TauriBridge = (() => {
  const isTauri = () => {
    return typeof window !== 'undefined' && window.__TAURI_INTERNALS__;
  };

  // In Tauri v2, __TAURI_INTERNALS__ provides:
  //   invoke(cmd, args) - Call Rust commands
  // For events, we use dynamic import of @tauri-apps/api/event

  const invoke = async (cmd, args = {}) => {
    if (!isTauri()) {
      console.warn(`[TauriBridge] Not in Tauri, skipping: ${cmd}`);
      return null;
    }
    try {
      return await window.__TAURI_INTERNALS__.invoke(cmd, args);
    } catch (e) {
      console.error(`[TauriBridge] invoke error (${cmd}):`, e);
      throw e;
    }
  };

  const listen = async (event, handler) => {
    if (!isTauri()) {
      console.warn(`[TauriBridge] Not in Tauri, cannot listen: ${event}`);
      return () => {};
    }
    try {
      // Dynamic import of Tauri event API
      const eventModule = await import('@tauri-apps/api/event');
      return eventModule.listen(event, handler);
    } catch (e) {
      console.error(`[TauriBridge] listen error (${event}):`, e);
      return () => {};
    }
  };

  const emit = async (event, payload) => {
    if (!isTauri()) {
      console.warn(`[TauriBridge] Not in Tauri, cannot emit: ${event}`);
      return;
    }
    try {
      const eventModule = await import('@tauri-apps/api/event');
      await eventModule.emit(event, payload);
    } catch (e) {
      console.error(`[TauriBridge] emit error (${event}):`, e);
    }
  };

  // Get the proxy port for audio streaming
  const getProxyPort = async () => {
    const result = await invoke('get_proxy_port');
    return result ? result.port : null;
  };

  // Build a proxy URL for audio playback
  const buildProxyUrl = (originalUrl, headers = {}) => {
    const port = TauriBridge._proxyPort;
    if (!port) return originalUrl;

    let proxyUrl = `http://127.0.0.1:${port}/proxy?url=${encodeURIComponent(originalUrl)}`;
    if (headers.referer) proxyUrl += `&referer=${encodeURIComponent(headers.referer)}`;
    if (headers.origin) proxyUrl += `&origin=${encodeURIComponent(headers.origin)}`;
    if (headers['user-agent']) proxyUrl += `&ua=${encodeURIComponent(headers['user-agent'])}`;
    return proxyUrl;
  };

  let _proxyPort = null;
  let _initialized = false;

  const init = async () => {
    if (_initialized) return;
    _initialized = true;
    if (isTauri()) {
      try {
        _proxyPort = await getProxyPort();
      } catch (e) {
        console.warn('[TauriBridge] Could not get proxy port:', e);
      }
    }
  };

  return {
    isTauri,
    invoke,
    listen,
    emit,
    getProxyPort,
    buildProxyUrl,
    get _proxyPort() { return _proxyPort; },
    init,
  };
})();

// Auto-initialize on load
if (document.readyState !== 'loading') {
  TauriBridge.init();
} else {
  document.addEventListener('DOMContentLoaded', () => TauriBridge.init());
}

// Expose globally
window.TauriBridge = TauriBridge;
