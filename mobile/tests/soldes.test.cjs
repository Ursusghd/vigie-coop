const {test} = require("node:test");
const assert = require("node:assert/strict");
const ts = require("typescript");
const fs = require("node:fs");
const fichier = require.resolve("../../shared/soldes.ts");
const source = fs.readFileSync(fichier, "utf8");
const js = ts.transpileModule(source, {compilerOptions:{target:ts.ScriptTarget.ES2020,module:ts.ModuleKind.CommonJS}}).outputText;
const api = {};
new Function("exports", js)(api);
const compte = (numero, solde, devise="XOF", statut="active") => ({numero,solde,devise,statut});
test("soldes distincts, débit, comptes clos et doublons",()=>{
  const a=compte("A",900);
  const lignes=[a,a,compte("B",-50),compte("C",60,"XOF","closed"),compte("D",4,"EUR","blocked")];
  assert.deepEqual(api.soldesParDevise(lignes),["4 EUR","850 FCFA"]);
});
test("centimes et découvert",()=>{
  assert.deepEqual(api.soldesParDevise([compte("a",0.1,"EUR"),compte("b",-0.3,"EUR")]),["−0,20 EUR"]);
});
test("pas de faux total en cas de solde absent ou de conflit",()=>{
  for (const lignes of [[compte("a",null)], [compte("a",1),compte("a",2)]])
    assert.match(api.soldesParDevise(lignes)[0],/impossible/);
  assert.deepEqual(api.soldesParDevise([]),[]);
});
