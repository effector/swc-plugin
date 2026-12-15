---
"@effector/swc-plugin": patch
---

Fix `forceScope` for hooks inside other calls, such as in components wrapped in `memo` or `forwardRef`
