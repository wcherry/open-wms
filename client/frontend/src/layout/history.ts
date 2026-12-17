import React from 'react';

/** Undo and redo for the editor. A drag updates the value live (`commit` false) and is one step once it ends. */
export function useHistory<T>(initial: T) {
  const [state, setState] = React.useState<{ past: T[]; present: T; future: T[]; dragStart: T | null }>({
    past: [], present: initial, future: [], dragStart: null,
  });

  const set = React.useCallback((next: T | ((current: T) => T), commit = true) => {
    setState((s) => {
      const value = typeof next === 'function' ? (next as (c: T) => T)(s.present) : next;
      if (!commit) return { ...s, present: value, dragStart: s.dragStart ?? s.present };
      const before = s.dragStart ?? s.present;
      if (before === value) return { ...s, dragStart: null };
      return { past: [...s.past.slice(-99), before], present: value, future: [], dragStart: null };
    });
  }, []);

  const undo = React.useCallback(() => setState((s) => (s.past.length === 0 ? s : {
    past: s.past.slice(0, -1), present: s.past[s.past.length - 1], future: [s.present, ...s.future], dragStart: null,
  })), []);

  const redo = React.useCallback(() => setState((s) => (s.future.length === 0 ? s : {
    past: [...s.past, s.present], present: s.future[0], future: s.future.slice(1), dragStart: null,
  })), []);

  /** Starts over from a value (a freshly loaded draft): no undo past it. */
  const reset = React.useCallback((value: T) => setState({ past: [], present: value, future: [], dragStart: null }), []);

  return { value: state.present, set, undo, redo, reset, canUndo: state.past.length > 0, canRedo: state.future.length > 0 };
}
