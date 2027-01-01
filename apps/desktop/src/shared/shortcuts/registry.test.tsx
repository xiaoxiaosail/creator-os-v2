import { fireEvent, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useShortcutRegistry, type ShortcutAction } from "./registry";

const attached: HTMLElement[] = [];

function mountInput(): HTMLInputElement {
  const input = document.createElement("input");
  document.body.appendChild(input);
  attached.push(input);
  input.focus();
  return input;
}

afterEach(() => {
  attached.splice(0).forEach((el) => el.remove());
});

describe("useShortcutRegistry 快捷键注册与避让（M0-F-05）", () => {
  it("全局组合键在页面焦点触发并执行 handler", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "palette", combo: { key: "k", ctrl: true }, scope: "global", handler },
    ];
    renderHook(() => useShortcutRegistry(actions));

    fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("列表域单键在页面焦点触发，输入框聚焦时不触发", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "rename", combo: { key: "f2" }, scope: "list", handler },
    ];
    renderHook(() => useShortcutRegistry(actions));

    fireEvent.keyDown(document.body, { key: "f2" });
    expect(handler).toHaveBeenCalledTimes(1);

    mountInput();
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "f2" });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("带 Ctrl 的全局快捷键在输入框内仍可触发", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "save", combo: { key: "s", ctrl: true }, scope: "global", handler },
    ];
    renderHook(() => useShortcutRegistry(actions));

    const input = mountInput();
    fireEvent.keyDown(input, { key: "s", ctrlKey: true });
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("IME 组词期间不触发任何快捷键", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "palette", combo: { key: "k", ctrl: true }, scope: "global", handler },
      { id: "rename", combo: { key: "f2" }, scope: "list", handler },
    ];
    renderHook(() => useShortcutRegistry(actions));

    fireEvent.keyDown(document.body, { key: "k", ctrlKey: true, isComposing: true });
    fireEvent.keyDown(document.body, { key: "f2", isComposing: true });
    expect(handler).not.toHaveBeenCalled();
  });

  it("浮层内不触发列表域快捷键", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "remove", combo: { key: "delete" }, scope: "list", handler },
    ];
    renderHook(() => useShortcutRegistry(actions));

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    const button = document.createElement("button");
    dialog.appendChild(button);
    document.body.appendChild(dialog);
    attached.push(dialog);

    fireEvent.keyDown(button, { key: "delete" });
    expect(handler).not.toHaveBeenCalled();
  });

  it("首个命中者优先；Ctrl+Shift+Z 只命中重做，不误触撤销", () => {
    const undo = vi.fn();
    const redo = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "undo", combo: { key: "z", ctrl: true }, scope: "editor", handler: undo },
      { id: "redo", combo: { key: "z", ctrl: true, shift: true }, scope: "editor", handler: redo },
    ];
    renderHook(() => useShortcutRegistry(actions));

    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true, shiftKey: true });
    expect(redo).toHaveBeenCalledTimes(1);
    expect(undo).not.toHaveBeenCalled();
  });

  it("enabled=false 的动作不拦截、不执行", () => {
    const handler = vi.fn();
    const actions: ShortcutAction[] = [
      { id: "stub", combo: { key: "n", ctrl: true }, scope: "global", handler, enabled: false },
    ];
    renderHook(() => useShortcutRegistry(actions));

    fireEvent.keyDown(document.body, { key: "n", ctrlKey: true });
    expect(handler).not.toHaveBeenCalled();
  });
});
