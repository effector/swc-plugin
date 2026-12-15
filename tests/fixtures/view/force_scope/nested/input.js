import { useUnit, useStoreMap } from "effector-react";
import { reflect } from "@effector/reflect";

// --- forced ---
useUnit($a);

const Component = () => {
  const value = useUnit($a);
  const mapped = useStoreMap($a, (a) => a);
};

maybe?.(useUnit($a));
new Thing(useUnit($a));

const { value = useUnit($a) } = props;

wrap(reflect({ view: Button, bind: {} }));

// --- forced: in a call ---
memo(() => useUnit($a));
outer(inner(useUnit($a)));
import(useUnit($a));

// --- not forced: shadowed ---
function shadowed(useUnit) {
  useUnit($a);
}
