---
"@effector/swc-plugin": patch
---

Leave `createStore`, `createEvent`, `createEffect`, `createDomain`, `merge` and `restore` calls as they are when a spread argument stands where the config goes, instead of replacing it and losing the arguments it passes
