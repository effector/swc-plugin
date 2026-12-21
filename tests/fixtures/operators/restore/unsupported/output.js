import { restore } from "effector";
import { fx } from "./model";
// --- error: spread config ---
const $restoredSpread = restore(fx, 0, ...[
    {
        name: "old"
    }
]);
