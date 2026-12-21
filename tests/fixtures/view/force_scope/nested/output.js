import { useUnit, useStoreMap } from "effector-react";
import { reflect } from "@effector/reflect";
// --- forced ---
useUnit($a, {
    forceScope: true
});
const Component = ()=>{
    const value = useUnit($a, {
        forceScope: true
    });
    const mapped = useStoreMap({
        store: $a,
        fn: (a)=>a,
        keys: [],
        forceScope: true
    });
};
maybe?.(useUnit($a, {
    forceScope: true
}));
new Thing(useUnit($a, {
    forceScope: true
}));
const { value = useUnit($a, {
    forceScope: true
}) } = props;
wrap(reflect({
    view: Button,
    bind: {},
    useUnitConfig: {
        forceScope: true
    }
}));
// --- forced: in a call ---
memo(()=>useUnit($a, {
        forceScope: true
    }));
outer(inner(useUnit($a, {
    forceScope: true
})));
import(useUnit($a, {
    forceScope: true
}));
// --- not forced: shadowed ---
function shadowed(useUnit) {
    useUnit($a);
}
