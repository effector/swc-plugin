import { createStore } from "effector";
// --- named ---
const $new = new Wrapper(createStore(0, {
    sid: "3ixf7s3g",
    name: "$new"
}));
const $tagged = tag`${createStore(0, {
    sid: "pdgcmxw",
    name: "$tagged"
})}`;
const $arrow = ()=>createStore(0, {
        sid: "3r4k6cax",
        name: "$arrow"
    });
// --- not named: arguments of calls ---
const $call = wrap(createStore(0, {
    sid: "2ir4n6qe"
}));
const $import = import(createStore(0, {
    sid: "5u0yuoqn"
}));
const $super = class extends Base {
    constructor(){
        super(createStore(0, {
            sid: "6yddb59t"
        }));
    }
};
