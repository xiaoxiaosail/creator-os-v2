/**
 * 本地持久化安全访问层（docs/05 §13.5）。
 *
 * 优先使用浏览器 / Tauri webview 的 localStorage；在不透明 origin、存储不可用
 * 或访问抛错时回退到进程内内存 Map，避免渲染层因存储不可用崩溃。
 * 注意：内存回退不跨重启，仅用于容错；跨重启持久化仍以 localStorage 为准。
 */

const memoryFallback = new Map<string, string>();

function getStorage(): Storage | null {
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      return window.localStorage;
    }
  } catch {
    // 不透明 origin 等场景：继续走内存回退。
  }
  return null;
}

/** 读取持久化值；不存在或不可用时返回 null。 */
export function readStorage(key: string): string | null {
  const storage = getStorage();
  try {
    return storage?.getItem(key) ?? memoryFallback.get(key) ?? null;
  } catch {
    return memoryFallback.get(key) ?? null;
  }
}

/** 写入持久化值；存储不可用时写入内存回退。 */
export function writeStorage(key: string, value: string): void {
  const storage = getStorage();
  try {
    if (storage) {
      storage.setItem(key, value);
    } else {
      memoryFallback.set(key, value);
    }
  } catch {
    memoryFallback.set(key, value);
  }
}
