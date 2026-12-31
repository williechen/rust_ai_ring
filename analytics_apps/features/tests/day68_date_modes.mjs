import assert from "node:assert/strict";
import { spawn, execFileSync } from "node:child_process";
import { once } from "node:events";
import { createRequire } from "node:module";
import { mkdirSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
const { chromium } = createRequire(import.meta.url)("playwright");
const phase = process.env.PROBE_PHASE ?? "modes",
    out = process.env.PROBE_OUTPUT_DIR;
mkdirSync(out, { recursive: true });
const rows = [];
const base = "http://127.0.0.1:3100";
let server,
    browser,
    log = "";
const record = (name) => rows.push({ name, status: "PASS" });
try {
    server = spawn(process.env.ANALYTICS_BINARY, [], {
        cwd: process.env.DAY68_PRODUCT_ROOT,
        env: {
            ...process.env,
            ANALYTICS_DATABASE_URL: "postgres://day65_accept@127.0.0.1:55465/" + phase + "_modes68",
            ANALYTICS_CHAT_TOKEN: "fixture-chat",
            ANALYTICS_PET_TOKEN: "fixture-pet",
        },
        stdio: ["ignore", "pipe", "pipe"],
    });
    server.stdout.on("data", (b) => (log += b));
    server.stderr.on("data", (b) => (log += b));
    for (let i = 0; i < 150; i++) {
        assert.equal(server.exitCode, null, log);
        if (
            await fetch(base + "/healthz").then(
                (r) => r.ok,
                () => false,
            )
        )
            break;
        await delay(100);
    }
    browser = await chromium.launch({ headless: true, executablePath: "/home/willie/.cache/ms-playwright/chromium-1248/chrome-linux64/chrome" });
    const p = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    async function login(pass, target) {
        await p.goto(base + "/sso/sso1001/index");
        await p.locator("[name=username]").fill("admin");
        await p.locator("[name=password]").fill(pass);
        await Promise.all([p.waitForURL(base + target), p.getByRole("button", { name: "登入", exact: true }).click()]);
    }
    await login("admin", "/sso/sso1002/index");
    for (const [k, v] of Object.entries({
        current_password: "admin",
        new_password: "Synthetic-open-dates",
        confirm_password: "Synthetic-open-dates",
        email: "dates@example.test",
    }))
        await p.locator(`form[action="/sso/sso1002/rat/update-password"] [name=${k}]`).fill(v);
    await Promise.all([
        p.waitForURL(base + "/sso/sso1001/index"),
        p.locator('form[action="/sso/sso1002/rat/update-password"] button[type=submit]').click(),
    ]);
    await login("Synthetic-open-dates", "/rpt/rpt1001/index");
    for (const [source, time] of [
        ["web_chat", "2026-01-01T00:00:00Z"],
        ["web_chat", "2026-02-10T00:00:00Z"],
        ["web_chat", "2026-11-10T00:00:00Z"],
        ["web_chat", null],
        ["desktop_pet", "2025-01-01T00:00:00Z"],
    ]) {
        const data = { schema_version: 1, source_app: source, event_id: crypto.randomUUID(), event_type: "chat.message.sent" };
        if (time) data.occurred_at = time;
        assert.equal(
            (
                await fetch(base + "/evi/evi1001/rat/create-event", {
                    method: "POST",
                    headers: {
                        "Content-Type": "application/json",
                        Authorization: "Bearer " + (source === "web_chat" ? "fixture-chat" : "fixture-pet"),
                    },
                    body: JSON.stringify(data),
                })
            ).status,
            201,
        );
    }
    async function check(start, end, total, label) {
        const url = base + "/rpt/rpt1001/index?source=web_chat&event_type=MeSsAgE&page_size=25&start=" + start + "&end=" + end;
        const r = await p.goto(url);
        assert.equal(r.status(), 200);
        assert.equal(await p.locator("#report-start").inputValue(), start);
        assert.equal(await p.locator("#report-end").inputValue(), end);
        const values = await p.locator(".daily-column strong").allTextContents();
        assert.equal(
            values.reduce((a, b) => a + Number(b), 0),
            total,
        );
        const csv = await p.request.get(base + (await p.locator(".daily-export").getAttribute("href")));
        assert.equal(csv.status(), 200);
        const lines = (await csv.text()).trim().split("\n").slice(1);
        assert.equal(
            lines.reduce((a, b) => a + Number(b.split(",").at(-2)), 0),
            total,
        );
        assert.match(await p.locator(".daily-warning").innerText(), /1 筆缺少發生時間/);
        const summaryCSV = await p.request.get(base + "/rpt/rpt1001/rat/export-summary/web_chat?event_type=MeSsAgE&start=" + start + "&end=" + end);
        assert.equal(summaryCSV.status(), 200);
        const summaryLines = (await summaryCSV.text()).trim().split("\n").slice(1);
        assert.equal(
            summaryLines.reduce((a, b) => a + Number(b.split(",").at(-1)), 0),
            total + (start === "" && end === "" ? 1 : 0),
        );
        record(label);
    }
    await check("", "", 3, "日期全空跨超過31天仍顯示全部每日資料，CSV一致且來源隔離");
    await p.screenshot({ path: out + "/all-dates.png", fullPage: true });
    await check("2026-02-10", "", 2, "只填起日採大於等於，迄日保持空白且CSV一致");
    await check("", "2026-02-10", 1, "只填迄日採小於，起日保持空白且CSV一致");
    await check("2026-02-10", "2026-11-10", 1, "雙邊日期保留含起不含迄，長區間可查");

    const dburl = "postgres://day65_accept@127.0.0.1:55465/" + phase + "_modes68";
    const sql = (q) => execFileSync("/usr/lib/postgresql/18/bin/psql", [dburl, "-v", "ON_ERROR_STOP=1", "-c", q]);
    sql("ALTER TABLE product_events RENAME TO fixture_hidden_events");
    try {
        const failed = await p.goto(base + "/rpt/rpt1001/index?source=web_chat&event_type=MeSsAgE&page_size=25&range=week");
        assert.equal(failed.status(), 503);
        assert((await p.getByRole("link", { name: "重試查詢", exact: true }).getAttribute("href")).includes("range=week"));
    } finally {
        sql("ALTER TABLE fixture_hidden_events RENAME TO product_events");
    }
    await p.getByRole("link", { name: "重試查詢", exact: true }).click();
    assert.equal((Date.parse(await p.locator("#report-end").inputValue()) - Date.parse(await p.locator("#report-start").inputValue())) / 86400000, 7);
    record("資料庫故障503重試保留最近七天，恢復後不退回全部日期");
} catch (e) {
    rows.push({ name: "日期模式", status: "FAIL", error: String(e) });
    console.error(e);
    process.exitCode = 1;
} finally {
    if (browser) await browser.close();
    if (server && server.exitCode === null) {
        const end = once(server, "exit");
        server.kill("SIGTERM");
        await end;
    }
    writeFileSync(out + "/results.json", JSON.stringify(rows, null, 2));
    writeFileSync(out + "/server.log", log);
    console.log(rows);
}
