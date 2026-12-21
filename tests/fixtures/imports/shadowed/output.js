import { createStore, createEvent, sample } from "effector";
import * as effector from "effector";
// --- shadowed ---
function parameters(createStore, { createEvent }, [sample]) {
    createStore(0);
    createEvent();
    sample({
        clock: createEvent
    });
}
function defaults(createEvent, event = createEvent()) {}
function rest(...createStore) {
    createStore(0);
}
const arrow = (createStore)=>createStore(0);
function vars() {
    if (true) {
        var createStore = ()=>{};
    }
    createStore(0);
}
function hoisted() {
    createEvent();
    function createEvent() {}
}
function namespace(effector) {
    effector.createStore(0, {
        sid: "anpqckq9"
    });
}
try {} catch (createStore) {
    createStore(0);
}
for (const createStore of [])createStore(0);
for(const createEvent in {})createEvent();
for(let createStore = 0; createStore;)createStore(0);
switch(0){
    case 0:
        const createStore1 = ()=>{};
        createStore1(0);
}
const expression = function createStore() {
    createStore(0);
};
const klass = class createEvent {
    method() {
        createEvent();
    }
};
class Static {
    static{
        const createStore = ()=>{};
        createStore(0);
    }
}
// --- not shadowed ---
function blocks() {
    {
        const createStore = ()=>{};
        createStore(0);
    }
    createStore(0, {
        sid: "8ardfp3k"
    });
}
switch(createStore(0, {
    sid: "djzzw355"
})){
}
const named = function name() {
    createStore(0, {
        sid: "8zljio0t",
        name: "named"
    });
};
for (const item of createStore([], {
    sid: "6gd4k2ee"
}))item;
