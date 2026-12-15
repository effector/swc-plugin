import { perform, perform as run, createStore, createEvent } from "effector";
const $count = createStore(0, {
    sid: "37y90n69",
    name: "$count",
    loc: {
        file: "input.js",
        line: 2,
        column: 15
    }
});
const event = createEvent({
    sid: "3g0kdzwe",
    name: "event",
    loc: {
        file: "input.js",
        line: 3,
        column: 14
    }
});
// --- named ---
const increment = perform({
    and: {
        source: $count,
        target: $count,
        action: (set, n)=>set(n + 1)
    },
    or: {
        sid: "1iq1tpjn",
        name: "increment",
        loc: {
            file: "input.js",
            line: 5,
            column: 18
        }
    }
});
// --- unnamed ---
perform({
    and: {
        target: {
            emit: event
        },
        action: (target)=>target.emit()
    },
    or: {
        sid: "cthm6l8z",
        loc: {
            file: "input.js",
            line: 11,
            column: 0
        }
    }
});
// --- config from a variable ---
const config = {
    target: {
        emit: event
    },
    action: (target)=>target.emit()
};
const emit = perform({
    and: config,
    or: {
        sid: "7rhbny7j",
        name: "emit",
        loc: {
            file: "input.js",
            line: 14,
            column: 13
        }
    }
});
// --- alias ---
const reset = run({
    and: {
        target: {
            count: $count
        },
        action: (target)=>target.count(0)
    },
    or: {
        sid: "1hm47sv0",
        name: "reset",
        loc: {
            file: "input.js",
            line: 16,
            column: 14
        }
    }
});
