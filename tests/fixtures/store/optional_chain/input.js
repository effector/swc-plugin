import { createStore, createEvent } from "effector";
import * as effector from "effector";

// --- units ---
const $plain = createStore(0).on?.(event, fn);
const $argument = maybe?.(createStore(0));
const $deep = maybe?.call().apply(createEvent());
const $member = maybe?.value.map(createStore(0));
const $wrapped = (maybe?.value)(createStore(0));
const $inner = maybe?.(createStore(0)).value;

// --- not units ---
const $callee = createStore?.(0);
const $calleeInner = createStore?.(0).map(fn);
const $namespace = effector?.createStore(0);
const $domain = domain?.createStore(0);
const $after = maybe?.value.createStore(0);
