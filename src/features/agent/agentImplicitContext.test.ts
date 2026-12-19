import { describe, expect, it } from "vitest";
import { messageImpliesOpenDocumentContext } from "./agentImplicitContext";

describe("messageImpliesOpenDocumentContext", () => {
  it("matches deixis and edit requests", () => {
    expect(messageImpliesOpenDocumentContext("帮我润色这段")).toBe(true);
    expect(messageImpliesOpenDocumentContext("继续写这一章")).toBe(true);
    expect(messageImpliesOpenDocumentContext("补充一下这条设定")).toBe(true);
    expect(messageImpliesOpenDocumentContext("rewrite this chapter")).toBe(true);
    expect(messageImpliesOpenDocumentContext("polish this")).toBe(true);
  });

  it("does not match unrelated prompts", () => {
    expect(messageImpliesOpenDocumentContext("创建一个新项目叫星海")).toBe(
      false,
    );
    expect(messageImpliesOpenDocumentContext("列出所有标签")).toBe(false);
    expect(messageImpliesOpenDocumentContext("hello")).toBe(false);
    expect(messageImpliesOpenDocumentContext("")).toBe(false);
  });
});
