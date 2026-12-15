import { useUnit, useStoreMap, useGate, useList } from "effector-react";

// --- components in calls ---
export const Memo = memo(() => {
  const value = useUnit($a);
  return value;
});

export const Ref = forwardRef(function Ref(props, ref) {
  return useUnit($a);
});

export const Both = memo(forwardRef((props, ref) => useStoreMap($a, (a) => a)));

export const Observed = observer(() => useGate(Gate));

export const Connected = connect(() => useList($items, (item) => item));

// --- hooks in arguments ---
test("hook", () => {
  renderHook(() => useUnit($a));
});

outer(inner(useUnit($a)));

// --- shadowed in a call: not forced ---
memo((useUnit) => useUnit($a));
