import { createStore } from "effector";

// --- named ---
const $new = new Wrapper(createStore(0));
const $tagged = tag`${createStore(0)}`;
const $arrow = () => createStore(0);

// --- not named: arguments of calls ---
const $call = wrap(createStore(0));
const $import = import(createStore(0));
const $super = class extends Base {
  constructor() {
    super(createStore(0));
  }
};
