import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const script = html.match(/<script>([\s\S]*?)<\/script>/)?.[1];
assert.ok(script, "index.html must contain the real Tauri bridge script");

function boot(search, failSelection = false) {
    const calls = [];
    const appended = [];
    let timer;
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
        __TAURI__: {
            core: {
                invoke: async (name, args) => {
                    calls.push([name, args]);
                    if (name === "select_pet" && failSelection) {
                        throw new Error("selection failed");
                    }
                    return name === "active_pet" ? { id: "fallback" } : undefined;
                },
            },
            event: { listen: async () => () => {} },
        },
    };
    // 這組案例驗證 IPC 順序，首幀顯示由原生 GUI 回歸涵蓋。
    vm.runInNewContext(script, {
        window,
        location,
        URLSearchParams,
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
        setTimeout: (callback) => {
            timer = callback;
        },
        clearTimeout() {},
    });
    return {
        window,
        calls,
        appended,
        timeout() {
            timer();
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
