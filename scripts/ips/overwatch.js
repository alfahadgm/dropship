import assert from "node:assert/strict";
import { isIP } from "node:net";
import extraScopes from "./extra-scopes.json" with { type: "json" };

// these ids should *never* change (these are bitflags in a u64)
const competitive_bits = {
    ams1: 1,
    gbr1: 2,
    gen1: 3,
    gmec2: 4,
    gsg1: 5,
    gtk1: 6,
    gue4: 7,
    icn1: 8,
    las1: 9,
    ord1: 10,
    syd2: 11,
    tpe1: 12,
};


const blizzard_dacom_kr = "110.45.208.0/24,117.52.6.0/24,117.52.26.0/23,117.52.28.0/23,117.52.33.0/24,117.52.34.0/23,117.52.36.0/23,121.254.137.0/24,121.254.206.0/23,121.254.218.0/24,182.162.31.0/24";

const groups = {
    "blizzard/ord1": "64.224.0.0/21,24.105.40.0/21",
    "blizzard/las1": "64.224.24.0/23",
    "blizzard/icn1": blizzard_dacom_kr,
    "blizzard/syd2": "158.115.196.0/23",
    "blizzard/tpe1": "5.42.160.0/22,5.42.164.0/22",
    "blizzard/ams1": "64.224.26.0/23",
};

const servers = [
    // ams1
    {
        title: 'netherlands',
        token: 'ams1',
        block: groups["blizzard/ams1"],
        bit: competitive_bits.ams1,
        ping: "137.221.78.60",
    },
    // gbr1
    {
        title: 'brazil 2',
        token: 'gbr1',
        scope: "southamerica-east1",
        bit: competitive_bits.gbr1,
        ping: "34.39.128.0",
    },
    // gen1
    {
        title: 'finland 2',
        token: 'gen1',
        scope: "europe-north1",
        bit: competitive_bits.gen1,
        ping: "34.88.0.1",
    },
    // gmec2
    {
        title: 'saudi arabia',
        token: 'gmec2',
        scope: "me-central2",
        bit: competitive_bits.gmec2,
        ping: "34.166.0.84",
    },
    // gsg1
    {
        title: 'singapore 2',
        token: 'gsg1',
        scope: "asia-southeast1",
        bit: competitive_bits.gsg1,
        ping: "34.1.128.4",
    },
    // gtk1
    {
        title: 'japan 2',
        token: 'gtk1',
        scope: "asia-northeast1",
        bit: competitive_bits.gtk1,
        ping: "34.84.0.0",
    },
    // gue4
    {
        title: 'usa - east 2',
        token: 'gue4',
        scope: "us-east4",
        bit: competitive_bits.gue4,
        ping: "8.228.65.52",
    },
    // icn1
    // NOTE deleted 08/11/2026, kr has different client now
    // {
    //     title: 'south korea',
    //     token: 'icn1',
    //     block: groups["blizzard/icn1"],
    //     bit: competitive_bits.icn1,
    //     ping: "34.64.64.15",
    // },
    // las1
    {
        title: 'usa - southwest',
        token: 'las1',
        block: groups["blizzard/las1"],
        bit: competitive_bits.las1,
        ping: "34.16.128.42",
    },
    // ord1 
    {
        title: 'usa - central',
        token: 'ord1',
        block: groups["blizzard/ord1"],
        bit: competitive_bits.ord1,
        ping: "8.34.210.23",
    },
    // syd2
    {
        title: 'australia 3',
        token: 'syd2',
        block: groups["blizzard/syd2"],
        bit: competitive_bits.syd2,
        ping: "34.40.128.34",
    },
    // tpe1
    {
        title: 'taiwan',
        token: 'tpe1',
        block: groups["blizzard/tpe1"],
        bit: competitive_bits.tpe1,
        ping: "34.80.0.0",
    },
];

export function buildOverwatch(prefixes) {
    const byScope = Map.groupBy(prefixes, prefix => prefix.scope);
    function ranges(scope) {
        const entries = byScope.get(scope);
        assert.ok(entries?.length, `missing Google Cloud scope: ${scope}`);
        return entries.map(({ ipv4Prefix, ipv6Prefix }) => {
            const cidr = ipv4Prefix ?? ipv6Prefix;
            const [ip, length, extra] = cidr?.split("/") ?? [];
            const family = isIP(ip);
            assert.ok(
                family && extra === undefined && /^[1-9]\d*$/.test(length) &&
                    length <= (family === 4 ? 32 : 128),
                `invalid prefix for ${scope}: ${cidr}`
            );
            return cidr;
        });
    }

    const overwatch = servers.map(({ scope, ...server }) => {
        if (scope) server.block = ranges(scope).join(",");
        return server;
    });

    // Keep the desktop client and the published list in sync during rollout.
    for (const { scope, token, server: metadata } of extraScopes) {
        const server = overwatch.find(s => s.token === token);
        if (server) {
            server.block = [...new Set([...server.block.split(","), ...ranges(scope)])].join(",");
        } else {
            assert.ok(metadata, `unknown server: ${token}`);
            overwatch.push({ token, ...metadata, block: ranges(scope).join(",") });
        }
    }

    const bits = new Set([competitive_bits.icn1]); // retired, never reuse
    for (const { token, bit, block } of overwatch) {
        assert.ok(block, `missing ranges for ${token}`);
        assert.ok(Number.isInteger(bit) && bit >= 0 && bit < 64, `invalid bit for ${token}`);
        assert.ok(!bits.has(bit), `duplicate bit for ${token}`);
        bits.add(bit);
    }
    return overwatch;
}
