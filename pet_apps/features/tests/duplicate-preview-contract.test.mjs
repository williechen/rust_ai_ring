// 重複檔案預覽只能使用後端已授權的根目錄。
import assert from "node:assert/strict";
import { URLSearchParams } from "node:url";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const location = {
    search: "",
};

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const script = html.match(/<script>([\s\S]*?)<\/script>/)?.[1];
assert.ok(script, "缺少 Tauri bridge script");

test("重複檔案 IPC 只接受後端授權 root，不傳入任意路徑", async () => {
    const calls = [];
    const window = {
        __TAURI__: {
            core: {
                invoke: async (...args) => {
                    calls.push(args);
                    return {
                        groups: [
                            {
                                digestSha256: "abc",
                                sizeBytes: 4,
                                itemIds: ["item-000000", "item-000001"],
                            },
                        ],
                        warnings: [],
                    };
                },
            },
            event: { listen: async () => () => {} },
            location: location,
        },
    };
    vm.runInNewContext(script, { window, location, URLSearchParams });
    assert.equal(typeof window.runCancellableDuplicateScan, "function");
    const result = await window.runCancellableDuplicateScan("7");
    assert.equal(result.groups.length, 1);
    assert.equal(calls.length, 1);
    assert.equal(calls[0][0], "run_cancellable_duplicate_scan");
    assert.deepEqual(JSON.parse(JSON.stringify(calls[0][1])), { requestId: "7" }, "不可把任意 path 傳給後端");
});
