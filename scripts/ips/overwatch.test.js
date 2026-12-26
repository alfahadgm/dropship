import assert from "node:assert/strict";
import test from "node:test";
import { buildOverwatch } from "./overwatch.js";

const prefixes = [
    { scope: "southamerica-east1", ipv4Prefix: "34.39.128.0/17" },
    { scope: "europe-north1", ipv4Prefix: "34.88.0.0/16" },
    { scope: "me-central2", ipv4Prefix: "34.166.0.0/16" },
    { scope: "me-central1", ipv4Prefix: "34.18.0.0/16" },
    { scope: "asia-southeast1", ipv4Prefix: "34.1.128.0/20" },
    { scope: "asia-northeast1", ipv4Prefix: "34.84.0.0/16" },
    { scope: "asia-northeast2", ipv4Prefix: "34.97.0.0/16" },
    { scope: "asia-northeast2", ipv6Prefix: "2001:db8:2::/48" },
    { scope: "asia-northeast3", ipv4Prefix: "34.64.64.0/18" },
    { scope: "us-east4", ipv4Prefix: "8.228.64.0/18" },
];

test("Japan includes both Japanese scopes and Qatar is independent of Saudi Arabia", () => {
    const servers = buildOverwatch(prefixes);
    const blocks = Object.fromEntries(servers.map(s => [s.token, s.block]));
    assert.equal(blocks.gtk1, "34.84.0.0/16,34.97.0.0/16,2001:db8:2::/48");
    assert.equal(blocks.gmec1, "34.18.0.0/16");
    assert.equal(blocks.gmec2, "34.166.0.0/16");
    assert.equal(blocks.ams1, "64.224.26.0/23");
    assert.deepEqual(Object.fromEntries(servers.map(s => [s.token, s.bit])), {
        ams1: 1, gbr1: 2, gen1: 3, gmec2: 4, gsg1: 5, gtk1: 6, gue4: 7,
        las1: 9, ord1: 10, syd2: 11, tpe1: 12, gmec1: 13,
    });
});

test("missing or invalid prefixes stop publication", () => {
    const partial = prefixes.filter(p => p.scope !== "asia-northeast2");
    assert.throws(() => buildOverwatch(partial), /missing Google Cloud scope: asia-northeast2/);
    for (const ipv4Prefix of ["34.97.0.0/33", "0.0.0.0/0", "bad", undefined]) {
        assert.throws(() => buildOverwatch([...partial, {scope: "asia-northeast2", ipv4Prefix}]),
            /invalid prefix/);
    }
});
