import { describe, expect, it } from "vitest";
import {
  PURGE_CONFIRMATION_WORD,
  checkLimit,
  checkProjectId,
  checkReading,
  checkSurface,
  isPurgeConfirmed,
} from "./validate";

describe("checkProjectId", () => {
  it("accepts empty (derive from folder name) and valid ids", () => {
    expect(checkProjectId("")).toBeNull();
    expect(checkProjectId("demo")).toBeNull();
    expect(checkProjectId("my-app.v2_x")).toBeNull();
    expect(checkProjectId("a".repeat(64))).toBeNull();
  });

  it("rejects ids the CLI would reject", () => {
    expect(checkProjectId("Demo")).not.toBeNull();
    expect(checkProjectId("-demo")).not.toBeNull();
    expect(checkProjectId("../etc")).not.toBeNull();
    expect(checkProjectId("a..b")).not.toBeNull();
    expect(checkProjectId("a b")).not.toBeNull();
    expect(checkProjectId("a".repeat(65))).not.toBeNull();
    expect(checkProjectId("日本語")).not.toBeNull();
  });
});

describe("checkReading", () => {
  it("accepts hiragana, katakana and the long vowel mark", () => {
    expect(checkReading("ことすこーぷ")).toBeNull();
    expect(checkReading("コトスコープ")).toBeNull();
    expect(checkReading("ゔぁ")).toBeNull();
  });

  it("rejects empty, latin and kanji readings", () => {
    expect(checkReading("")).not.toBeNull();
    expect(checkReading("   ")).not.toBeNull();
    expect(checkReading("koto")).not.toBeNull();
    expect(checkReading("言葉")).not.toBeNull();
  });
});

describe("checkSurface", () => {
  it("accepts ordinary terms including ones starting with a dash", () => {
    expect(checkSurface("KotoScope")).toBeNull();
    expect(checkSurface("-foo")).toBeNull();
    expect(checkSurface("琴鏡")).toBeNull();
  });

  it("rejects empty, control characters and overlong text", () => {
    expect(checkSurface("")).not.toBeNull();
    expect(checkSurface(" ")).not.toBeNull();
    expect(checkSurface("a\tb")).not.toBeNull();
    expect(checkSurface("a\u0000b")).not.toBeNull();
    expect(checkSurface("x".repeat(257))).not.toBeNull();
    expect(checkSurface("x".repeat(256))).toBeNull();
  });
});

describe("checkLimit", () => {
  it("accepts 1..=500", () => {
    expect(checkLimit(1)).toBeNull();
    expect(checkLimit(500)).toBeNull();
  });

  it("rejects out of range and non-integers", () => {
    expect(checkLimit(0)).not.toBeNull();
    expect(checkLimit(501)).not.toBeNull();
    expect(checkLimit(1.5)).not.toBeNull();
    expect(checkLimit(Number.NaN)).not.toBeNull();
  });
});

describe("isPurgeConfirmed", () => {
  it("requires the exact confirmation word", () => {
    expect(PURGE_CONFIRMATION_WORD).toBe("削除");
    expect(isPurgeConfirmed("削除")).toBe(true);
    expect(isPurgeConfirmed(" 削除 ")).toBe(true);
    expect(isPurgeConfirmed("")).toBe(false);
    expect(isPurgeConfirmed("さくじょ")).toBe(false);
    expect(isPurgeConfirmed("削除する")).toBe(false);
  });
});
