const {test}=require("node:test");
const assert=require("node:assert/strict");
const ts=require("typescript");
const fs=require("node:fs");
test("bandeau : attente, dernière synchronisation, perte réseau et changement de compte",()=>{
  const source=fs.readFileSync(require.resolve("../src/connectivite.ts"),"utf8");
  const js=ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
  const zone={classList:{toggle(){}}}, stockage=new Map(), api={};
  const nav={onLine:true};
  let tick,id="a";
  new Function("exports","require","window","document","navigator","localStorage",js)(api,
    ()=>({sessionActive:()=>({mode:"central",identifiant:id})}),
    {addEventListener(){},setInterval:f=>tick=f},{createElement:()=>zone,body:{prepend(){}}},nav,
    {getItem:k=>stockage.get(k),setItem:(k,v)=>stockage.set(k,v)});
  api.bandeauSync(()=>2);
  const reponse=api.suivi("central");
  reponse(true,false);
  tick();
  assert.match(zone.textContent,/En ligne · 2 en attente · Synchro jamais/);
  reponse(true,true);
  reponse(false);
  tick();
  assert.match(zone.textContent,/Hors ligne/);
  assert.doesNotMatch(zone.textContent,/jamais/);
  id="b";
  reponse(true,true);
  tick();
  assert.match(zone.textContent,/jamais/);
  nav.onLine=false;
  tick();
  assert.match(zone.textContent,/Hors ligne/);
});
