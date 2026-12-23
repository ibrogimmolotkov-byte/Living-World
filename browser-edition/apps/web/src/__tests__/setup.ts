import "@testing-library/jest-dom/vitest";
import { vi } from "vitest";

vi.mock("pixi.js", () => {
  class MockContainer {
    children: unknown[] = [];
    label = "";
    sortableChildren = false;
    zIndex = 0;
    x = 0;
    y = 0;
    alpha = 1;
    visible = true;
    rotation = 0;
    eventMode = 'auto';
    position = {
      set: (x: number, y: number) => {
        this.x = x;
        this.y = y;
      },
    };
    scale = { x: 1, y: 1, set: (x: number, y?: number) => { this.scale.x = x; this.scale.y = y ?? x; } };
    addChild(...items: unknown[]) {
      this.children.push(...items);
    }
    removeChild(item: unknown) {
      this.children = this.children.filter((c) => c !== item);
    }
    removeChildren() {
      const old = this.children;
      this.children = [];
      return old;
    }
    destroy() {
      this.children = [];
    }
  }
  class MockGraphics extends MockContainer {
    clearCount = 0;
    clear() {
      this.clearCount += 1;
      return this;
    }
    poly() { return this; }
    fill() { return this; }
    stroke() { return this; }
    moveTo() { return this; }
    lineTo() { return this; }
    rect() { return this; }
    roundRect() { return this; }
    circle() { return this; }
    ellipse() { return this; }
    arc() { return this; }
    quadraticCurveTo() { return this; }
  }
  class MockTexture {
    width = 128;
    height = 256;
    static get WHITE(){return new MockTexture();}
    static from() { return new MockTexture(); }
    destroy() {}
  }
  class MockSprite extends MockContainer {
    anchor = { set: () => {} };
    constructor(public texture?: unknown) { super(); }
  }
  class MockText extends MockContainer {
    anchor = { set: () => {} };
    constructor(public opts?: unknown) {
      super();
    }
  }
  class MockTextStyle {
    constructor(public opts?: unknown) {}
  }
  class MockApplication {
    canvas = document.createElement("canvas");
    stage = new MockContainer();
    screen = { width: 390, height: 844 };
    ticker = { add: () => {}, stop: () => {}, start: () => {} };
    init = async () => undefined;
    destroy = () => {};
  }
  return {
    Application: MockApplication,
    Assets: { load: async () => new MockTexture() },
    Container: MockContainer,
    Graphics: MockGraphics,
    Sprite: MockSprite,
    Texture: MockTexture,
    Text: MockText,
    Filter: class MockFilter { constructor() {} },
    GlProgram: { from: () => ({}) },
    UniformGroup: class MockUniformGroup { uniforms: Record<string, unknown>; constructor(u: Record<string, { value?: unknown }> = {}) { this.uniforms = Object.fromEntries(Object.entries(u).map(([k, v]) => [k, v?.value])); } },
    TextStyle: MockTextStyle,
  };
});
