import { describe, expect, it } from "vitest";
import { comboMatches, describeCombo, readKeyEvent } from "./keys";

function makeEvent(init: {
  key: string;
  ctrlKey?: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  metaKey?: boolean;
  isComposing?: boolean;
}): KeyboardEvent {
  return new KeyboardEvent("keydown", {
    key: init.key,
    ctrlKey: init.ctrlKey,
    shiftKey: init.shiftKey,
    altKey: init.altKey,
    metaKey: init.metaKey,
    isComposing: init.isComposing,
    bubbles: true,
  });
}

describe("readKeyEvent / comboMatches 组合键匹配", () => {
  it("按键小写归一化，修饰键全等匹配", () => {
    const state = readKeyEvent(makeEvent({ key: "K", ctrlKey: true }));
    expect(comboMatches(state, { key: "k", ctrl: true })).toBe(true);
  });

  it("Ctrl+K 不匹配 Ctrl+Shift+K", () => {
    const state = readKeyEvent(makeEvent({ key: "k", ctrlKey: true, shiftKey: true }));
    expect(comboMatches(state, { key: "k", ctrl: true })).toBe(false);
    expect(comboMatches(state, { key: "k", ctrl: true, shift: true })).toBe(true);
  });

  it("撤销 / 重做区分 Shift", () => {
    const undo = readKeyEvent(makeEvent({ key: "z", ctrlKey: true }));
    const redo = readKeyEvent(makeEvent({ key: "z", ctrlKey: true, shiftKey: true }));
    expect(comboMatches(undo, { key: "z", ctrl: true })).toBe(true);
    expect(comboMatches(redo, { key: "z", ctrl: true, shift: true })).toBe(true);
    expect(comboMatches(redo, { key: "z", ctrl: true })).toBe(false);
  });

  it("读取 IME 组词状态", () => {
    const state = readKeyEvent(makeEvent({ key: "a", isComposing: true }));
    expect(state.isComposing).toBe(true);
  });
});

describe("describeCombo 可读描述", () => {
  it("拼接修饰键与按键", () => {
    expect(describeCombo({ key: "k", ctrl: true })).toBe("Ctrl+K");
    expect(describeCombo({ key: "z", ctrl: true, shift: true })).toBe("Ctrl+Shift+Z");
    expect(describeCombo({ key: " " })).toBe("Space");
  });
});
