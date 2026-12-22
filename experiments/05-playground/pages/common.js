// Runs inside the untrusted page. Only this one message channel to the application is allowed.
const tell = (text) => (window.webkit?.messageHandlers?.playground ?? { postMessage: (t) => parent.postMessage(t, "*") }).postMessage(text);
const HIT = (name) => `http://127.0.0.1:PORT/hit/${name}`;
