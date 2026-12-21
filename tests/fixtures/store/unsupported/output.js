import { createStore } from "effector";
// --- Spread ---
// --- arg (error) ---
const $spreadFirstArg = createStore(...[
    0
]);
// --- two args (error) ---
const $spreadFirstArgs = createStore(...[
    0,
    {
        name: "name"
    }
]);
// --- second arg (error) ---
const $spreadSecondArg = createStore(0, ...[
    {
        name: "name"
    }
]);
// --- second two args (error) ---
const $spreadSecondArgs = createStore(0, ...[
    {
        name: "name"
    },
    {
        other: true
    }
]);
