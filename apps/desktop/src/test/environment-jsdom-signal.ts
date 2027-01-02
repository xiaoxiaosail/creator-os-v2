import { builtinEnvironments, type Environment } from "vitest/environments";

/**
 * 测试环境垫片（仅测试进程生效，不进入生产构建）。
 *
 * 背景：vitest 3.x 的 jsdom 环境会用 jsdom 自带的 `AbortController` / `AbortSignal`
 * 覆盖全局；Node 26 内置 undici 在加载时固定持有 Node 原生 `AbortSignal` 引用，
 * 收到 jsdom 版 signal 会抛 `RequestInit: Expected signal to be an instance of AbortSignal`
 * （上游 vitest #8374 / #8390，修复未回灌 3.x）。本垫片在 `jsdom.setup` 前快照 Node
 * 原生实现，setup 完成后恢复，数据路由（react-router 数据路由导航构造 client-side
 * Request）在 jsdom 下可正常工作。不改动生产代码、不新增第三方依赖。
 */
const jsdom = builtinEnvironments.jsdom;

export default {
  ...jsdom,
  name: "jsdom-stable-signal",
  async setup(global, options) {
    const nativeAbortSignal = global.AbortSignal;
    const nativeAbortController = global.AbortController;
    const env = await jsdom.setup(global, options);
    global.AbortSignal = nativeAbortSignal;
    global.AbortController = nativeAbortController;
    return env;
  },
} satisfies Environment;
