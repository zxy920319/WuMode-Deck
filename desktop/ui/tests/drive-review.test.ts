import {it,expect} from "vitest";
import {driveReview} from "../src/driveReview";
it("splits by drive and keeps protected and occupied items out of candidates",()=>{
 const a={path:"c:/data",protected:false,held:false,active:false};
 const b={...a,protected:true};
 const c={...a,path:"D:/cache",active:true};
 const d={...a,path:"D:/build"};
 expect(driveReview([a,b,c,d],[b,c,d],()=>true)).toEqual([
  ["C:",{review:0,cache:0,busy:0,unknown:1,protected:1}],
  ["D:",{review:0,cache:1,busy:1,unknown:0,protected:0}],
 ]);
});
