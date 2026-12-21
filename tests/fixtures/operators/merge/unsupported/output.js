import { merge } from "effector";
import { event, $store } from "./model";
// --- merge: spread (error) ---
const mergedSpread = merge(...[
    event,
    $store.updates
]);
