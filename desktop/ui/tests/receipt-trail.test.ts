import {it,expect} from "vitest";
import {receiptTrail} from "../src/receiptTrail";
it("orders events within one request and separates local acceptance, delivery and Hub proof",()=>{
  const trail=receiptTrail({events:[["result",30,true],["launch",20,true],["intent",10,true],["acceptance",40,true]],pending:0});
  expect(trail.events.map(e=>e[0])).toEqual(["intent","launch","result","acceptance"]);
  expect(trail).toMatchObject({received:true,started:true,finished:true,delivered:true,hubConfirmed:false});
  expect(receiptTrail({events:[],pending:0}).delivered).toBe(false);
  expect(receiptTrail({events:[["result",1,false]],pending:0}).delivered).toBe(false);
  expect(receiptTrail({events:[["hub_confirmed",1,true]],pending:1}).delivered).toBe(false);
});
