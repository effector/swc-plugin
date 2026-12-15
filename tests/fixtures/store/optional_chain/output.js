import { createStore, createEvent } from "effector";
import * as effector from "effector";
// --- units ---
const $plain = createStore(0, {
    sid: "rwh8fx0",
    name: "$plain"
}).on?.(event, fn);
const $argument = maybe?.(createStore(0, {
    sid: "bv8ylzt5",
    name: "$argument"
}));
const $deep = maybe?.call().apply(createEvent({
    sid: "4blrolwc",
    name: "$deep"
}));
const $member = maybe?.value.map(createStore(0, {
    sid: "o5zjj4u",
    name: "$member"
}));
const $wrapped = (maybe?.value)(createStore(0, {
    sid: "bq0m6d4a"
}));
const $inner = maybe?.(createStore(0, {
    sid: "58kxw8jm",
    name: "$inner"
})).value;
// --- not units ---
const $callee = createStore?.(0);
const $calleeInner = createStore?.(0).map(fn);
const $namespace = effector?.createStore(0);
const $domain = domain?.createStore(0);
const $after = maybe?.value.createStore(0);
