import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const script = html.match(/<script>([\s\S]*?)<\/script>/)?.[1];
assert.ok(script, "index.html must contain the real Tauri bridge script");

function boot(search, failSelection = false, { failFirstPresent = false, failAllPresents = false } = {}) {
    const calls = [];
    const appended = [];
    const listeners = new Map();
    const dispatched = [];
    const timers = new Map();
    let timerId = 0;
    let presents = 0;
    let watch;
    let image;
    const node = () => ({
        children: [],
        disabled: false,
        attributes: {},
        setAttribute(name, value) {
            this.attributes[name] = value;
        },
        append(...children) {
            this.children.push(...children);
        },
        remove() {
            appended.splice(appended.indexOf(this), 1);
        },
        addEventListener(name, callback) {
            this[name] = callback;
        },
    });
    const location = { search };
    const window = {
        location,
        dispatchEvent: (event) => dispatched.push(event.type),
        __TAURI__: {
            core: {
                invoke: async (name, args) => {
                    calls.push([name, args]);
                    if (name === "present_pet_life_window" && ((++presents === 1 && failFirstPresent) || failAllPresents)) {
                        throw new Error("測試注入：首次顯示失敗");
                    }
                    if (name === "select_pet" && failSelection) {
                        throw new Error("selection failed");
                    }
                    return name === "active_pet" ? { id: "fallback" } : undefined;
                },
            },
            event: {
                listen: async (name, handler) => {
                    listeners.set(name, handler);
                    return () => listeners.delete(name);
                },
            },
        },
    };
    // 這組案例驗證 IPC 順序，首幀顯示由原生 GUI 回歸涵蓋。
    vm.runInNewContext(script, {
        window,
        location,
        URLSearchParams,
        Event,
        document: {
            body: { append: (n) => appended.push(n) },
            createElement: node,
            querySelector: () => image,
        },
        MutationObserver: class {
            constructor(callback) {
                watch = callback;
            }
            observe() {}
            disconnect() {}
        },
        setTimeout(callback, delay) {
            const id = ++timerId;
            timers.set(id, { callback, delay });
            return id;
        },
        clearTimeout(id) {
            timers.delete(id);
        },
        console: { error() {} },
    });
    return {
        window,
        calls,
        appended,
        dispatched,
        event(name, payload) {
            listeners.get(name)?.({ payload });
        },
        timeout(delay = 8000) {
            const timer = [...timers].find(([, value]) => value.delay === delay);
            if (!timer) return false;
            timers.delete(timer[0]);
            timer[1].callback();
            return true;
        },
        loadImage() {
            image = { src: "pet.png", decode: async () => {} };
            watch();
        },
    };
}

test("pet window button selects its own pet before opening main", async () => {
    const { window, calls } = boot("?view=pet&pet_id=pet-b");
    await window.openPetControls();
    assert.equal(calls.length, 2);
    assert.equal(calls[0][0], "select_pet");
    assert.equal(calls[0][1].id, "pet-b");
    assert.equal(calls[1][0], "open_control_window");
});

test("control window only focuses itself, never changes selection", async () => {
    const { window, calls } = boot("");
    await window.openPetControls();
    assert.deepEqual(
        calls.map(([name]) => name),
        ["open_control_window"],
    );
});

test("selection failure does not report successful opening", async () => {
    const { window, calls } = boot("?view=pet&pet_id=pet-b", true);
    await assert.rejects(window.openPetControls(), /selection failed/);
    assert.deepEqual(
        calls.map(([name]) => name),
        ["select_pet"],
    );
});

test("逾時時可以從同一生活窗開啟對應寵物的控制台", async () => {
    const app = boot("?view=pet&pet_id=pet-b");
    app.timeout();
    const notice = app.appended.find((node) => node.className === "pet-life-loading-error");
    assert.ok(notice);
    const button = notice.children.find((node) => node.textContent === "開啟控制台");
    assert.ok(button, "逾時時可操作開啟控制台");
    await button.click();
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window", "select_pet", "open_control_window"],
    );
    assert.equal(app.calls[1][1].id, "pet-b");
    assert.ok(notice.children.some((node) => node.textContent.includes("控制台已開啟")));
});

test("逾時控制台開啟失敗仍可重試", async () => {
    const app = boot("?view=pet&pet_id=pet-b", true);
    app.timeout();
    const [notice] = app.appended;
    const button = notice.children.find((node) => node.textContent === "開啟控制台");
    assert.ok(button);
    await button.click();
    assert.equal(button.disabled, false);
    assert.ok(notice.children.some((node) => node.textContent.includes("無法開啟控制台")));
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window", "select_pet"],
    );
});

test("逾時後圖像就緒時移除提示且只呈現一次", async () => {
    const app = boot("?view=pet&pet_id=pet-b");
    app.timeout();
    app.loadImage();
    await Promise.resolve();
    await Promise.resolve();
    assert.equal(app.appended.length, 0);
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window"],
    );
});

test("逾時提示可直接把原寵物回籠", async () => {
    const app = boot("?view=pet&pet_id=pet-b");
    assert.equal(app.timeout(), true);
    const [notice] = app.appended;
    const button = notice.children.find((node) => node.textContent === "回籠");
    assert.ok(button, "逾時生活窗提供可操作的回籠按鈕");
    await button.click();
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window", "cage_saved_pet"],
    );
    assert.equal(app.calls[1][1].id, "pet-b");
});

test("首次顯示被拒後在同個生活窗重試一次", async () => {
    const app = boot("?view=pet&pet_id=pet-b", false, { failFirstPresent: true });
    app.loadImage();
    await new Promise(setImmediate);
    assert.equal(app.timeout(250), true, "顯示失敗應排程一次短延遲重試");
    await new Promise(setImmediate);
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window", "present_pet_life_window"],
    );
    assert.equal(app.appended.length, 0);
    assert.equal(app.timeout(250), false);
});

test("兩次呈現都失敗時回報控制台一次", async () => {
    const app = boot("?view=pet&pet_id=pet-b", false, { failAllPresents: true });
    app.loadImage();
    await new Promise(setImmediate);
    assert.equal(app.timeout(250), true);
    await new Promise(setImmediate);
    assert.deepEqual(
        app.calls.map(([name]) => name),
        ["present_pet_life_window", "present_pet_life_window", "report_pet_life_window_failure"],
    );
});

test("控制台可以從失敗提示回籠對應寵物", async () => {
    const app = boot("");
    const id = "fb247b1b-0766-4ac3-8d2f-c547244fcb34";
    app.event("pet-life-present-failed", { id, instance: "instance-a", name: "烏龜" });
    app.event("pet-life-present-failed", { id, instance: "instance-a", name: "烏龜" });
    assert.equal(app.appended.length, 1, "控制台只保留同一隻寵物的一則提示");
    const [notice] = app.appended;
    const button = notice.children.find((node) => node.textContent === "回籠失敗的寵物");
    assert.ok(button);
    await button.click();
    assert.equal(app.appended.length, 0);
    assert.equal(app.calls[0][0], "recover_pet_life_window");
    assert.equal(app.calls[0][1].instance, "instance-a");
    assert.ok(notice.children.some((node) => node.textContent.includes("烏龜")));
    assert.equal(app.calls[0][1].id, id);
    assert.deepEqual(app.dispatched, ["pet-life-recovered"]);
});

test("原回籠通知撤下同一生活窗的失敗提示", () => {
    const app = boot("");
    const id = "fb247b1b-0766-4ac3-8d2f-c547244fcb34";
    app.event("pet-life-present-failed", { id, instance: "instance-a", name: "烏龜" });
    assert.equal(app.appended.length, 1);
    app.event("pet-life-closed", { id, instance: "outdated" });
    assert.equal(app.appended.length, 1, "上一個視窗的關閉事件不撤下新提示");
    app.event("pet-life-closed", { id, instance: "instance-a" });
    assert.equal(app.appended.length, 0, "已關窗時立即撤下該寵物的失敗提示");
});
