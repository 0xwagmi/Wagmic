// node --experimental-strip-types --test scripts/pads.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { setImmediate as flush } from "node:timers/promises";
import { restore, save, readPads, conflict, chord, padForAccelerator } from "../src/lib/pads.ts";

test("legacy slots migrate by position, never by stale registration", () => {
  const list = restore([null, { id:88, soundPath:"/a", hotkey:"Ctrl+1", canonical:"stale" },
    { hotkey:"Ctrl+2" }, { soundPath:42 }, ...Array(40).fill(null)]);
  assert.equal(list.length,16);
  assert.equal(list[1].id,1);
  assert.equal(list[1].hotkey,"Ctrl+1");
  assert.equal(padForAccelerator(list,"stale"),-1);
  assert.equal(list[2].hotkey,"");
  assert.equal(list[3].soundPath,null);
  assert.match(conflict("Ctrl+Digit1",0,list),/pad 2/);
  assert.match(conflict("Shift+A",0,list),/Add Ctrl/);
  assert.match(conflict("Alt+F4",0,list),/Reserved/);
  assert.equal(conflict("F8",0,list),"");
  assert.equal(chord({code:"NumpadEnter",ctrlKey:true}),"Ctrl+NumpadEnter");
});

test("serialize native writes, preserve edits, move failures and release cleared keys", async () => {
  const calls = [];
  globalThis.window = { __TAURI_INTERNALS__: {
    invoke: (command,{accelerators}) => new Promise(resolve => calls.push({command,accelerators,resolve}))
  }};
  let stored;
  globalThis.localStorage = { setItem: (_,value) => stored = JSON.parse(value) };
  save(restore([{soundPath:"/a",hotkey:"Ctrl+1"}]));
  save(restore([{soundPath:"/b",hotkey:"Ctrl+2"}]));
  assert.equal(calls.length,1);
  assert.equal(calls[0].command,"set_hotkeys");
  calls[0].resolve(["control+Digit1"]);
  await flush();
  assert.equal(padForAccelerator(readPads(),"control+Digit1"),-1);
  assert.deepEqual(calls[1].accelerators,["Ctrl+2"]);
  save(restore([{soundPath:"/c",name:"New",hotkey:"Ctrl+2"}]));
  calls[1].resolve(["!occupied"]);
  await flush();
  assert.equal(readPads()[0].name,"New");
  assert.equal(stored[0].soundPath,"/c");
  const list = [...readPads()];
  [list[0],list[3]] = [list[3],list[0]];
  save(list);
  assert.match(readPads()[3].error,/in use/);
  assert.equal(calls.length,2);
  save(restore([]));
  assert.deepEqual(calls[2].accelerators,[]);
  calls[2].resolve([]);
  await flush();
  assert.equal(stored[3].hotkey,"");
});
