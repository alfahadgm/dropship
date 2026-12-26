import { writeFile } from "node:fs/promises";

import { notices } from "./assets/notices.js";

import { buildOverwatch } from "./ips/overwatch.js";

const response = await fetch("https://www.gstatic.com/ipranges/cloud.json");
if (!response.ok) throw new Error(`Google Cloud IP ranges: HTTP ${response.status}`);
const { prefixes } = await response.json();
const overwatch = buildOverwatch(prefixes);

const data = {
    notices,
    servers: {
        overwatch,
    },
};

console.dir(data, { depth: 99 });
await writeFile(new URL("./output/ips.json", import.meta.url), JSON.stringify(data, null, 2));
