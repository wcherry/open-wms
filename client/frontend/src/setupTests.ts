// jest-dom adds custom jest matchers for asserting on DOM nodes.
// allows you to do things like:
// expect(element).toHaveTextContent(/react/i)
// learn more: https://github.com/testing-library/jest-dom
import '@testing-library/jest-dom/vitest';

// jsdom has no canvas. The barcode library measures text on one: give it a quiet stand-in, so
// components that draw codes render in tests and stories instead of throwing.
HTMLCanvasElement.prototype.getContext = function getContext() {
  const noop = () => undefined;
  return new Proxy({ measureText: () => ({ width: 8 }) }, {
    get: (target, prop) => (prop in target ? (target as Record<string | symbol, unknown>)[prop] : noop),
    set: () => true,
  });
} as unknown as typeof HTMLCanvasElement.prototype.getContext;
