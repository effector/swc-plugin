import { createEvent, createEffect, createDomain } from "effector";
// --- Spread ---
// --- arg (treat as no spread) ---
const spreadFirstArg = createEvent(...[
    "name"
], {
    sid: "ct2c6w4o"
});
// --- second arg (skip) ---
const spreadSecondArg = createEvent("name", ...[
    {
        name: "other"
    }
]);
const spreadEffect = createEffect(handler, ...[
    {
        name: "effect"
    }
]);
const spreadDomain = createDomain("name", ...[
    {
        domain: parent
    }
]);
