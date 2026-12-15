import { perform, perform as run, createStore, createEvent } from "effector";
const $count = createStore(0);
const event = createEvent();
// --- named ---
const increment = perform({
  source: $count,
  target: $count,
  action: (set, n) => set(n + 1),
});
// --- unnamed ---
perform({ target: { emit: event }, action: (target) => target.emit() });
// --- config from a variable ---
const config = { target: { emit: event }, action: (target) => target.emit() };
const emit = perform(config);
// --- alias ---
const reset = run({ target: { count: $count }, action: (target) => target.count(0) });
