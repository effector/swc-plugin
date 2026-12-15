import { perform, createStore } from "effector";

const $count = createStore(0);

const increment = perform({
  source: $count,
  target: $count,
  action: (set, n) => set(n + 1),
});
