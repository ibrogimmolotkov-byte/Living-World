import { Container, Graphics } from "pixi.js";
import type { WorldMap } from "@living-world/shared-types";
import type { IsometricGrid } from "./IsometricGrid";

const INK = 0x39493d;
export type DecorPlan={x:number;y:number;kind:"bench"|"flowerbed"|"cart"|"barrels"|"fence"|"bush"};

/**
 * Deterministically places non-blocking ambient Shiganshina city props
 * (wooden handcarts, barrels, crates, park benches, flowerbeds, leafy bushes,
 * and wooden garden fences) on valid grass/plaza border tiles so the town feels
 * richly inhabited without modifying backend collision or pathfinding.
 */
export class CityDecorBuilder {
  private readonly grid: IsometricGrid;

  constructor(grid: IsometricGrid) {
    this.grid = grid;
  }

  /** Plan deterministic decoration locations without allocating Pixi objects. */
  plan(map: WorldMap): DecorPlan[] {
    const occupied = new Set<string>();
    for (const obj of map.objects) {
      for (let dx = -1; dx <= obj.width; dx++) {
        for (let dy = -1; dy <= obj.height; dy++) {
          occupied.add(`${obj.x + dx},${obj.y + dy}`);
        }
      }
    }

    const tileMap = new Map<string, string>();
    for (const t of map.tiles) {
      tileMap.set(`${t.x},${t.y}`, t.surface);
    }

    const created: DecorPlan[] = [];

    for (const t of map.tiles) {
      if (t.x < 5 || t.x > map.width - 6 || t.y < 5 || t.y > map.height - 6) continue;
      const key = `${t.x},${t.y}`;
      if (occupied.has(key)) continue;

      const hash = Math.abs((t.x * 73856093) ^ (t.y * 19349663)) % 100;
      const adjRoad =
        tileMap.get(`${t.x + 1},${t.y}`) === "cobblestone" ||
        tileMap.get(`${t.x - 1},${t.y}`) === "cobblestone" ||
        tileMap.get(`${t.x},${t.y + 1}`) === "cobblestone" ||
        tileMap.get(`${t.x},${t.y - 1}`) === "cobblestone";
      const adjPlaza =
        tileMap.get(`${t.x + 1},${t.y}`) === "plaza" ||
        tileMap.get(`${t.x - 1},${t.y}`) === "plaza" ||
        tileMap.get(`${t.x},${t.y + 1}`) === "plaza" ||
        tileMap.get(`${t.x},${t.y - 1}`) === "plaza";

      let prop: DecorPlan["kind"] | null = null;

      if (t.surface === "grass" && adjPlaza && hash < 30) {
        prop = hash < 15 ? "bench" : "flowerbed";
      } else if (t.surface === "grass" && adjRoad && hash < 24) {
        if (hash < 6) prop = "cart";
        else if (hash < 13) prop = "barrels";
        else if (hash < 19) prop = "fence";
        else prop = "bush";
      } else if (t.surface === "grass" && !adjRoad && hash < 7) {
        prop = hash < 4 ? "bush" : "flowerbed";
      }

      if (prop) {
        created.push({x:t.x,y:t.y,kind:prop});
        occupied.add(key);
      }
    }

    return created;
  }

  build(plan:DecorPlan):Container {
    const prop=plan.kind==="bench"?this.makeBench():plan.kind==="flowerbed"?this.makeFlowerbed():
      plan.kind==="cart"?this.makeHandcart():plan.kind==="barrels"?this.makeBarrelCrateCluster():
      plan.kind==="fence"?this.makeFenceSegment():this.makeBushCluster();
    const pt=this.grid.tileToScreen(plan.x,plan.y);
    prop.position.set(pt.x,pt.y);
    prop.zIndex=this.grid.depthKey(plan.x,plan.y,12);
    prop.eventMode="none";
    return prop;
  }

  populate(map:WorldMap,objectLayer:Container):Container[]{
    return this.plan(map).map(plan=>{const prop=this.build(plan);objectLayer.addChild(prop);return prop;});
  }

  private makeHandcart(): Container {
    const c = new Container();
    const g = new Graphics();
    // Shadow
    g.ellipse(2, 3, 16, 7);
    g.fill({ color: 0x161b22, alpha: 0.25 });
    // Wooden bed
    g.poly([-14, -4, 4, -12, 14, -6, -4, 2]);
    g.fill({ color: 0x8c623b });
    g.stroke({ color: INK, width: 1.1 });
    // Cargo crate & grain sack
    g.roundRect(-6, -15, 10, 9, 1.5);
    g.fill({ color: 0xb08250 });
    g.stroke({ color: INK, width: 1.0 });
    g.ellipse(4, -10, 5, 3.8);
    g.fill({ color: 0xd9cbb2 });
    g.stroke({ color: INK, width: 0.9 });
    // Spoked wooden wheel
    g.circle(3, 1, 5.5);
    g.fill({ color: 0x694628 });
    g.stroke({ color: INK, width: 1.1 });
    g.circle(3, 1, 2.2);
    g.fill({ color: 0x9c7248 });
    // Pull handles
    g.moveTo(-12, -3).lineTo(-20, 1);
    g.stroke({ color: 0x694628, width: 1.8 });
    c.addChild(g);
    return c;
  }

  private makeBarrelCrateCluster(): Container {
    const c = new Container();
    const g = new Graphics();
    g.ellipse(1, 3, 13, 6);
    g.fill({ color: 0x161b22, alpha: 0.24 });
    // Wooden crate
    g.rect(-10, -11, 11, 10);
    g.fill({ color: 0xa6794b });
    g.stroke({ color: INK, width: 1.1 });
    g.moveTo(-10, -11).lineTo(1, -1);
    g.stroke({ color: 0x6e4b2b, width: 1.0 });
    // Oak barrel next to it
    g.roundRect(1, -10, 9, 10, 3);
    g.fill({ color: 0x875834 });
    g.stroke({ color: INK, width: 1.0 });
    g.ellipse(5.5, -10, 4.5, 2);
    g.fill({ color: 0xa87449 });
    g.stroke({ color: INK, width: 0.9 });
    g.moveTo(1, -7).lineTo(10, -7);
    g.moveTo(1, -3).lineTo(10, -3);
    g.stroke({ color: 0x33302e, width: 1.0 });
    c.addChild(g);
    return c;
  }

  private makeBench(): Container {
    const c = new Container();
    const g = new Graphics();
    g.ellipse(1, 3, 13, 5.5);
    g.fill({ color: 0x161b22, alpha: 0.22 });
    // Iron legs
    g.moveTo(-8, 1).lineTo(-8, -5);
    g.moveTo(8, -4).lineTo(8, -10);
    g.stroke({ color: 0x323438, width: 2.0 });
    // Seat & backrest planks
    g.poly([-11, -3, 9, -11, 12, -8, -8, 0]);
    g.fill({ color: 0x8f623c });
    g.stroke({ color: INK, width: 1.0 });
    g.poly([-11, -9, 9, -17, 10, -13, -10, -5]);
    g.fill({ color: 0x785030 });
    g.stroke({ color: INK, width: 1.0 });
    c.addChild(g);
    return c;
  }

  private makeFlowerbed(): Container {
    const c = new Container();
    const g = new Graphics();
    g.ellipse(0, 0, 13, 6.5);
    g.fill({ color: 0xa5a997 });
    g.stroke({ color: INK, width: 1.0 });
    g.ellipse(0, -2, 11, 5.2);
    g.fill({ color: 0x63885b });
    const blooms = [
      [-5, -4, 0xe85a4f],
      [0, -6, 0xf5cf5b],
      [5, -4, 0xf28c99],
      [-2, -2, 0xf7efe0],
      [4, -1, 0xf5cf5b],
    ];
    for (const [bx, by, col] of blooms) {
      g.circle(bx, by, 2.0);
      g.fill({ color: col });
    }
    c.addChild(g);
    return c;
  }

  private makeBushCluster(): Container {
    const c = new Container();
    const g = new Graphics();
    g.ellipse(1, 2, 12, 5.5);
    g.fill({ color: 0x18211b, alpha: 0.24 });
    for(const [x,y,r,c] of [[-6,-4,6,0x426b4d],[4,-4,7,0x385945],[0,-8,7,0x688e58],[-4,-8,4,0x8fab64],[4,-9,3.5,0x90ad69],[-1,-12,3,0xb7c77c]] as const){
      g.ellipse(x,y,r,r*.84).fill({color:c});
    }
    for(const [x,y] of [[-7,-7],[-2,-10],[2,-7],[6,-6],[-3,-5]] as const){
      g.ellipse(x,y,1.5,.95).fill({color:0xc3ce85,alpha:.85});
    }
    c.addChild(g);
    return c;
  }

  private makeFenceSegment(): Container {
    const c = new Container();
    const g = new Graphics();
    for (let i = 0; i < 4; i++) {
      const px = -10 + i * 6.5;
      const py = 3 - i * 3.2;
      g.rect(px - 1.4, py - 11, 2.8, 11);
      g.fill({ color: 0x8a613d });
      g.stroke({ color: INK, width: 0.9 });
    }
    g.moveTo(-11, -2).lineTo(11, -13);
    g.moveTo(-11, -7).lineTo(11, -18);
    g.stroke({ color: 0x6b492c, width: 1.8 });
    c.addChild(g);
    return c;
  }
}
