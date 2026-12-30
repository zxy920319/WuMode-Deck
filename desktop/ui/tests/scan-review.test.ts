import { expect,it } from "vitest";
import { coverage,largestCategory } from "../src/scanReview";
import type { Scan } from "../src/inventory";
it("compares separate footprints, excluding nested duplicates and sibling scopes",()=>{
  const items=[{path:"D:/a/one/two",kind:"models",bytes:80},{path:"d:/A/One",kind:"models",bytes:90},
    {path:"d:/a/three",kind:"cache",bytes:55},{path:"d:/a/four",kind:"cache",bytes:50},
    {path:"D:/aa/extra",kind:"projects",bytes:99}];
  expect(largestCategory(items,"d:/a")).toEqual(["cache",105]);
  expect(largestCategory(items,"D:/a/One")).toEqual(["models",90]);
  expect(largestCategory([],"")).toBeUndefined();
});
it("never labels an initial or incomplete scan as growth",()=>{
  expect(coverage({status:"complete"} as Scan,false)).toBe("暂无可比变化");
  expect(coverage({status:"partial",errors:3,offline:1} as Scan,false)).toContain("离线 4 项");
});
