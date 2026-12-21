import { createStore, createEvent } from "effector";

// --- wrapped ---
maybe?.(createStore(0));

{
  const $inner = createStore(0);
}

if (condition) createEvent();

const $mapped = $store.map((value) => value);

// --- not wrapped ---
import(createStore(0));
$store?.map((value) => value);
$store["map"]((value) => value);

for (const createStore of []) createStore(0);

function shadowed(createEvent) {
  createEvent();
}
