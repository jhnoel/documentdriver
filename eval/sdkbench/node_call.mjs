// Where the time of a Node SDK call goes, and what a worker would give
// (docs/rust-sdk-native.md).
//
// usage: node eval/sdkbench/node_call.mjs BINARY SDKWORKER SCRATCH DOCX...
//
// Medians in ms. HOST_MB=1000 first fills that much memory of the host.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { rm, mkdtemp, writeFile } from "node:fs/promises";
import { createHash } from "node:crypto";
import { basename, join } from "node:path";
import { Engine } from "../../packaging/js/documentdriver/index.js";
import * as docx from "../../packaging/js/documentdriver/docx.js";

const [binary, sdkworker, scratch, ...paths] = process.argv.slice(2);
const ballast = Buffer.alloc((Number(process.env.HOST_MB) || 0) << 20, 1);
const now = () => performance.now();
const median = (a) => a.sort((x, y) => x - y)[a.length >> 1];

async function many(call, most = 200, budget = 1500) {
  const times = [], begun = now();
  while (times.length < 5 || (times.length < most && now() - begun < budget)) {
    const start = now();
    await call();
    times.push(now() - start);
  }
  return median(times).toFixed(2);
}

/** Runs the program; adds how long spawn held the event loop to held. */
function bare(args, held) {
  return new Promise((done) => {
    const start = now();
    const child = spawn(binary, args, { stdio: ["ignore", "pipe", "ignore"] });
    held.push(now() - start);
    child.stdout.resume();
    child.on("close", done);
  });
}

/** A client of sdkworker, for one call at a time. */
function worker(...flags) {
  const child = spawn(sdkworker, flags, { stdio: ["pipe", "pipe", "inherit"] });
  let got = Buffer.alloc(0), done;
  child.stdout.on("data", (b) => {
    got = got.length ? Buffer.concat([got, b]) : b;
    if (got.length < 8) return;
    const n = got.readUInt32LE(4);
    if (got.length < 12 + n || got.length < 12 + n + got.readUInt32LE(8 + n)) return;
    const out = got.subarray(8, 8 + n);
    got = Buffer.alloc(0);
    done(out);
  });
  const u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b; };
  return {
    call: (args) => new Promise((r) => {
      done = r;
      const words = [scratch, ...args].map((w) => Buffer.from(w));
      child.stdin.write(Buffer.concat([u32(words.length), ...words.flatMap((w) => [u32(w.length), w])]));
    }),
    close: () => child.stdin.end(),
  };
}

console.log(`host memory ${Math.round(process.memoryUsage.rss() / 1e6)} MB, ballast ${ballast.length >> 20} MB`);
const engine = new Engine({ binary, scratch });
for (const path of paths) {
  const data = readFileSync(path);
  const doc = await docx.open(data, { engine });
  const args = ["docx", "read", path];
  await doc.read();
  const held = [], w = worker("--same-thread"), launcher = worker("--launch", binary);
  await w.call(args);
  const out = String(await w.call(args));
  const row = {
    "sdk read": await many(() => doc.read()),
    "bare process": await many(() => bare(args, held)),
    "spawn holds the loop": median(held).toFixed(2),
    "worker": await many(() => w.call(args)),
    "launcher": await many(() => launcher.call(args)),
    "directory and file": await many(async () => {
      const dir = await mkdtemp(join(scratch, "bench-"));
      await writeFile(join(dir, "doc"), data);
      await rm(dir, { recursive: true });
    }),
    "sha256": await many(() => createHash("sha256").update(data).digest()),
    "parse JSON": await many(() => JSON.parse(out)),
  };
  w.close();
  launcher.close();
  console.log(basename(path), Object.entries(row).map(([k, v]) => `${k} ${v}`).join(", "));
}
