import { useUnit, useStoreMap, useGate, useList } from "effector-react";
// --- components in calls ---
export const Memo = memo(()=>{
    const value = useUnit($a, {
        forceScope: true
    });
    return value;
});
export const Ref = forwardRef(function Ref(props, ref) {
    return useUnit($a, {
        forceScope: true
    });
});
export const Both = memo(forwardRef((props, ref)=>useStoreMap({
        store: $a,
        fn: (a)=>a,
        keys: [],
        forceScope: true
    })));
export const Observed = observer(()=>useGate(Gate, {}, {
        forceScope: true
    }));
export const Connected = connect(()=>useList($items, (item)=>item, {
        forceScope: true
    }));
// --- hooks in arguments ---
test("hook", ()=>{
    renderHook(()=>useUnit($a, {
            forceScope: true
        }));
});
outer(inner(useUnit($a, {
    forceScope: true
})));
// --- shadowed in a call: not forced ---
memo((useUnit)=>useUnit($a));
