import { withRegion as _effector$withRegion, clearNode as _effector$clearNode, createNode as _effector$createNode } from 'effector';
const _effector$region = _effector$createNode({
    regional: true
});
import { perform, createStore } from "effector";
const $count = _effector$withRegion(_effector$region, ()=>createStore(0, {
        sid: "8iyytmbq"
    }));
const increment = _effector$withRegion(_effector$region, ()=>perform({
        and: {
            source: $count,
            target: $count,
            action: (set, n)=>set(n + 1)
        },
        or: {
            sid: "1iq1tpjn"
        }
    }));
if (import.meta.hot || import.meta.webpackHot) (import.meta.hot || import.meta.webpackHot).dispose(()=>_effector$clearNode(_effector$region));
